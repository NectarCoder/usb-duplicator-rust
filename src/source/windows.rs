//! Asks Windows what drive letters, shares and host names stand for.

use std::{
    fs, io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6, UdpSocket},
    path::Path,
    ptr,
};

use winsafe::WString;

use super::DriveLookup;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryDosDeviceW(device: *const u16, target: *mut u16, max: u32) -> u32;
    fn GetComputerNameExW(name_type: u32, buffer: *mut u16, size: *mut u32) -> i32;
}

#[link(name = "mpr")]
unsafe extern "system" {
    fn WNetGetConnectionW(local_name: *const u16, remote_name: *mut u16, length: *mut u32) -> u32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegGetValueW(
        hkey: isize,
        sub_key: *const u16,
        value: *const u16,
        flags: u32,
        value_type: *mut u32,
        data: *mut u8,
        data_bytes: *mut u32,
    ) -> i32;
}

/// Looks everything up on this computer. If a lookup fails, the name counts as not being an alias.
pub(super) struct WindowsLookup;

impl DriveLookup for WindowsLookup {
    fn dos_device(&self, drive: char) -> Option<String> {
        let device = WString::from_str(format!("{}:", drive.to_ascii_uppercase()));
        let mut buffer = vec![0_u16; 4096];
        // SAFETY: `device` is null-terminated and `buffer` is valid for `buffer.len()` u16 writes.
        let written = unsafe {
            QueryDosDeviceW(
                device.as_ptr(),
                buffer.as_mut_ptr(),
                u32::try_from(buffer.len()).ok()?,
            )
        };
        if written == 0 {
            return None;
        }
        // Older mappings of the same letter follow after the current one.
        first_string(&buffer)
    }

    fn network_target(&self, drive: char) -> Option<String> {
        const NO_ERROR: u32 = 0;

        let local = WString::from_str(format!("{}:", drive.to_ascii_uppercase()));
        let mut buffer = vec![0_u16; 1024];
        let mut len = u32::try_from(buffer.len()).ok()?;
        // SAFETY: `local` is null-terminated and `buffer` is valid for `len` u16 writes.
        let status =
            unsafe { WNetGetConnectionW(local.as_ptr(), buffer.as_mut_ptr(), &raw mut len) };
        if status != NO_ERROR {
            return None;
        }
        first_string(&buffer)
    }

    fn is_local_host(&self, host: &str) -> bool {
        let host = host.trim_end_matches('.');
        if host.eq_ignore_ascii_case("localhost") {
            return true;
        }
        if let Some(address) = parse_host_address(host) {
            // Without a route to the address, it cannot belong to this computer.
            return address.ip().is_loopback() || is_own_address(address).unwrap_or(false);
        }
        // ComputerNameNetBIOS (0), ComputerNameDnsHostname (1), ComputerNameDnsFullyQualified (3).
        [0, 1, 3].into_iter().any(|kind| {
            computer_name(kind)
                .is_some_and(|name| name.trim_end_matches('.').eq_ignore_ascii_case(host))
        })
    }

    fn local_share_path(&self, share: &str) -> Option<String> {
        const HKEY_LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
        const RRF_RT_REG_MULTI_SZ: u32 = 0x0000_0020;

        let sub_key = WString::from_str(r"SYSTEM\CurrentControlSet\Services\LanmanServer\Shares");
        let value = WString::from_str(share);
        let mut bytes = 0_u32;
        // SAFETY: both strings are null-terminated. Without a buffer, this only returns the size.
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                sub_key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_MULTI_SZ,
                ptr::null_mut(),
                ptr::null_mut(),
                &raw mut bytes,
            )
        };
        if status != 0 || bytes == 0 {
            return None;
        }
        let mut buffer = vec![0_u16; (bytes as usize).div_ceil(2)];
        // SAFETY: `buffer` is aligned and large enough for `bytes` bytes of UTF-16 data.
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                sub_key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_MULTI_SZ,
                ptr::null_mut(),
                buffer.as_mut_ptr().cast::<u8>(),
                &raw mut bytes,
            )
        };
        if status != 0 {
            return None;
        }
        parse_share_registry_path(&buffer)
    }

    fn canonicalize(&self, path: &Path) -> Option<String> {
        let canonical = fs::canonicalize(path).ok()?;
        Some(strip_verbatim_prefix(canonical.to_str()?))
    }
}

/// Reads the text before the first null character.
fn first_string(buffer: &[u16]) -> Option<String> {
    let end = buffer.iter().position(|&unit| unit == 0)?;
    String::from_utf16(&buffer[..end]).ok()
}

/// Removes the `\\?\` that [`fs::canonicalize`] puts in front of a path.
fn strip_verbatim_prefix(path: &str) -> String {
    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = path.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        path.to_owned()
    }
}

/// Reads the IP address in a UNC path. The port is always 0.
///
/// UNC paths cannot contain colons, so Windows writes the IPv6 address `fe80::1%4` as
/// `fe80--1s4.ipv6-literal.net`.
pub fn parse_host_address(host: &str) -> Option<SocketAddr> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Some(SocketAddr::new(ip, 0));
    }
    let host = host.to_ascii_lowercase();
    let literal = host.strip_suffix(".ipv6-literal.net")?;
    let (ip, scope) = match literal.split_once('s') {
        Some((ip, scope)) => (ip, scope.parse().ok()?),
        None => (literal, 0),
    };
    let ip = ip.replace('-', ":").parse().ok()?;
    Some(SocketAddrV6::new(ip, 0, 0, scope).into())
}

/// Tells whether a network adapter of this computer has the address.
///
/// Windows reaches its own addresses from the same address, and all others from a different one.
/// Connecting a UDP socket only chooses the address to send from. It does not send anything.
fn is_own_address(mut address: SocketAddr) -> io::Result<bool> {
    let any: IpAddr = match address {
        SocketAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        SocketAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    address.set_port(445); // any port works except 0; this is the one of network shares
    let socket = UdpSocket::bind((any, 0))?;
    socket.connect(address)?;
    Ok(socket.local_addr()?.ip() == address.ip())
}

/// Returns one of the names of this computer. `kind` is a `COMPUTER_NAME_FORMAT`.
fn computer_name(kind: u32) -> Option<String> {
    let mut size = 0_u32;
    // SAFETY: without a buffer, this only returns the length, including the null character.
    unsafe { GetComputerNameExW(kind, ptr::null_mut(), &raw mut size) };
    if size == 0 {
        return None;
    }
    let mut buffer = vec![0_u16; size as usize];
    // SAFETY: `buffer` has space for `size` u16 values, as requested by the first call.
    let ok = unsafe { GetComputerNameExW(kind, buffer.as_mut_ptr(), &raw mut size) };
    if ok == 0 {
        return None;
    }
    String::from_utf16(&buffer[..size as usize]).ok()
}

/// Extracts the `Path=...` entry from a Windows `LanmanServer\Shares` multi-string.
pub fn parse_share_registry_path(raw: &[u16]) -> Option<String> {
    raw.split(|&unit| unit == 0).find_map(|entry| {
        let entry = String::from_utf16_lossy(entry);
        let (name, value) = entry.split_once('=')?;
        name.eq_ignore_ascii_case("path").then(|| value.to_owned())
    })
}
