//! The folder or file to copy.

use std::{
    fs, io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6, UdpSocket},
    path::{Component, Path, Prefix},
    ptr,
};

use winsafe::WString;

/// Why a source path cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceError {
    /// Nothing was entered.
    Empty,
    /// Not a full path such as `D:\Media`, or it has characters that paths cannot contain.
    Invalid,
}

/// A checked and normalised source path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    /// Without a trailing backslash, except for a whole drive such as `D:\`.
    folder: String,
    /// The name of the file in `folder` if only that file is copied.
    file: Option<String>,
    /// Upper-case drive letter, or `None` for a network path.
    drive: Option<char>,
}

impl Source {
    /// Checks what the user entered and looks up whether it is a file.
    pub fn from_input(input: &str) -> Result<Self, SourceError> {
        Self::new(input, Path::is_file)
    }

    /// Checks what the user entered, using `is_file` to tell files from folders.
    pub fn new(input: &str, is_file: impl Fn(&Path) -> bool) -> Result<Self, SourceError> {
        // "Copy as path" in Explorer puts quotes around the path.
        let input = input.trim();
        let input = input
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
            .unwrap_or(input)
            .trim();
        if input.is_empty() {
            return Err(SourceError::Empty);
        }
        if input.chars().any(is_forbidden) {
            return Err(SourceError::Invalid);
        }

        let path = without_trailing_backslash(&input.replace('/', "\\"));
        let drive = drive_of(&path)?;
        if is_file(Path::new(&path))
            && let Some((folder, file)) = path.rsplit_once('\\')
        {
            return Ok(Self {
                folder: without_trailing_backslash(folder),
                file: Some(file.to_owned()),
                drive,
            });
        }
        Ok(Self {
            folder: path,
            file: None,
            drive,
        })
    }

    pub fn folder(&self) -> &str {
        &self.folder
    }

    pub fn file(&self) -> Option<&str> {
        self.file.as_deref()
    }

    pub const fn drive(&self) -> Option<char> {
        self.drive
    }

    /// The path of the file, or of the folder if all of it is copied.
    pub fn path(&self) -> String {
        match &self.file {
            Some(file) => self.path_of(file),
            None => self.folder.clone(),
        }
    }

    /// The path of `name` in the source folder.
    pub fn path_of(&self, name: &str) -> String {
        let separator = if self.folder.ends_with('\\') {
            ""
        } else {
            "\\"
        };
        format!("{}{separator}{name}", self.folder)
    }

    /// Tells whether any of `drives` points to the same drive or an overlapping folder as this
    /// source, including through `SUBST` drives, network mappings, junctions and local shares.
    pub fn conflicts_with_drives(&self, drives: &[char]) -> bool {
        self.conflicts_with_drives_using(drives, &WindowsLookup)
    }

    /// Same as [`Self::conflicts_with_drives`], with custom system lookups for testing.
    pub fn conflicts_with_drives_using(&self, drives: &[char], lookup: &dyn DriveLookup) -> bool {
        if drives.is_empty() {
            return false;
        }
        if let Some(source_drive) = self.drive
            && drives
                .iter()
                .any(|drive| drive.eq_ignore_ascii_case(&source_drive))
        {
            return true;
        }
        let source = resolve_path(&self.path(), lookup);
        drives.iter().any(|drive| {
            let dest = resolve_path(&format!("{}:\\", drive.to_ascii_uppercase()), lookup);
            paths_overlap(&source, &dest)
        })
    }
}

/// System lookups used to resolve drive and share aliases.
pub trait DriveLookup {
    /// Returns the DOS device target of `drive`, such as `\??\D:\Media` or
    /// `\Device\HarddiskVolume3`.
    fn dos_device(&self, drive: char) -> Option<String>;

    /// Returns the UNC path that a network drive such as `N:` is mapped to.
    fn network_target(&self, drive: char) -> Option<String>;

    /// Tells whether a UNC host name refers to this computer.
    fn is_local_host(&self, host: &str) -> bool;

    /// Returns the local folder of a non-administrative share on this computer.
    fn local_share_path(&self, share: &str) -> Option<String>;

    /// Resolves symlinks, junctions and short names for an existing local path.
    fn canonicalize(&self, path: &Path) -> Option<String>;
}

struct WindowsLookup;

impl DriveLookup for WindowsLookup {
    fn dos_device(&self, drive: char) -> Option<String> {
        query_dos_device(drive)
    }

    fn network_target(&self, drive: char) -> Option<String> {
        network_connection(drive)
    }

    fn is_local_host(&self, host: &str) -> bool {
        is_this_computer(host)
    }

    fn local_share_path(&self, share: &str) -> Option<String> {
        registry_share_path(share)
    }

    fn canonicalize(&self, path: &Path) -> Option<String> {
        let canonical = fs::canonicalize(path).ok()?;
        Some(strip_verbatim_prefix(canonical.to_str()?))
    }
}

/// Limits alias expansion so cyclic `SUBST` mappings cannot loop forever.
const MAX_ALIAS_HOPS: usize = 8;

/// Resolves aliases on `path` and returns its case-folded path segments for overlap checks.
fn resolve_path(path: &str, lookup: &dyn DriveLookup) -> Vec<String> {
    let mut current = path.to_owned();
    for _ in 0..MAX_ALIAS_HOPS {
        if let Some((host, share, rest)) = parse_unc(&current) {
            if lookup.is_local_host(host) {
                if let Some(drive) = admin_share_drive(share) {
                    current = join_path(&format!("{drive}:\\"), rest);
                    continue;
                }
                if let Some(local_root) = lookup.local_share_path(share) {
                    current = join_path(&local_root, rest);
                    continue;
                }
            }
            break;
        }

        let Some((drive, rest)) = parse_drive_path(&current) else {
            break;
        };
        if let Some(unc) = lookup.network_target(drive) {
            current = join_path(&unc, rest);
            continue;
        }
        let dos_device = lookup.dos_device(drive);
        if let Some(target) = dos_device.as_deref() {
            if let Some(unc) = target.strip_prefix(r"\??\UNC\") {
                current = join_path(&format!(r"\\{unc}"), rest);
                continue;
            }
            if let Some(dos_path) = target.strip_prefix(r"\??\") {
                current = join_path(dos_path, rest);
                continue;
            }
        }

        let full = join_path(&format!("{drive}:\\"), rest);
        let canonical = canonicalize_existing_prefix(&full, lookup);
        if !canonical.eq_ignore_ascii_case(&full) {
            current = canonical;
            continue;
        }
        if let Some(device) = dos_device {
            current = join_path(&device, rest);
        } else {
            current = full;
        }
        break;
    }
    to_segments(&current)
}

/// Canonicalises the deepest existing ancestor of a local path and re-appends the remaining tail.
fn canonicalize_existing_prefix(path: &str, lookup: &dyn DriveLookup) -> String {
    let mut current = Path::new(path);
    let mut tail = Vec::new();
    loop {
        if let Some(resolved) = lookup.canonicalize(current) {
            let mut result = resolved;
            for part in tail.into_iter().rev() {
                result = join_path(&result, part);
            }
            return result;
        }
        let Some(parent) = current.parent() else {
            return path.to_owned();
        };
        if let Some(name) = current.file_name().and_then(|name| name.to_str()) {
            tail.push(name);
        }
        current = parent;
    }
}

/// Tells whether `a` and `b` are the same path or one contains the other.
fn paths_overlap(a: &[String], b: &[String]) -> bool {
    !a.is_empty() && !b.is_empty() && (a.starts_with(b) || b.starts_with(a))
}

fn parse_unc(path: &str) -> Option<(&str, &str, &str)> {
    let rest = path.strip_prefix(r"\\")?;
    let (host, after_host) = rest.split_once('\\')?;
    if host.is_empty() {
        return None;
    }
    match after_host.split_once('\\') {
        Some((share, tail)) if !share.is_empty() => Some((host, share, tail)),
        None if !after_host.is_empty() => Some((host, after_host, "")),
        _ => None,
    }
}

/// Returns the drive letter of an administrative share such as `E$`.
fn admin_share_drive(share: &str) -> Option<char> {
    let bytes = share.as_bytes();
    if bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b'$' {
        Some(char::from(bytes[0]).to_ascii_uppercase())
    } else {
        None
    }
}

fn parse_drive_path(path: &str) -> Option<(char, &str)> {
    let bytes = path.as_bytes();
    if bytes.len() < 2 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' {
        return None;
    }
    let rest = &path[2..];
    if !rest.is_empty() && !rest.starts_with('\\') {
        return None;
    }
    Some((
        char::from(bytes[0]).to_ascii_uppercase(),
        rest.trim_start_matches('\\'),
    ))
}

fn join_path(base: &str, rest: &str) -> String {
    let rest = rest.trim_start_matches('\\');
    if rest.is_empty() {
        base.to_owned()
    } else if base.ends_with('\\') {
        format!("{base}{rest}")
    } else {
        format!("{base}\\{rest}")
    }
}

fn strip_verbatim_prefix(path: &str) -> String {
    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = path.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        path.to_owned()
    }
}

fn to_segments(path: &str) -> Vec<String> {
    let (mut segments, rest, min_len) = if let Some((host, share, tail)) = parse_unc(path) {
        (
            vec![
                "unc".to_owned(),
                host.trim_end_matches('.').to_lowercase(),
                share.to_lowercase(),
            ],
            tail,
            3,
        )
    } else if let Some(rest) = path.strip_prefix('\\') {
        // NT device paths such as `\Device\HarddiskVolume3\Folder`.
        let mut parts = rest.split('\\').filter(|part| !part.is_empty());
        let mut root = vec!["nt".to_owned()];
        for _ in 0..2 {
            if let Some(part) = parts.next() {
                root.push(part.to_lowercase());
            }
        }
        let min_len = root.len();
        for part in parts {
            push_segment(&mut root, part, min_len);
        }
        return root;
    } else if let Some((drive, tail)) = parse_drive_path(path) {
        (
            vec![format!("disk:{}", drive.to_ascii_lowercase())],
            tail,
            1,
        )
    } else {
        (vec!["other".to_owned()], path, 1)
    };

    for part in rest.split('\\') {
        push_segment(&mut segments, part, min_len);
    }
    segments
}

fn push_segment(segments: &mut Vec<String>, part: &str, min_len: usize) {
    match part {
        "" | "." => {}
        ".." => {
            if segments.len() > min_len {
                segments.pop();
            }
        }
        _ => segments.push(part.to_lowercase()),
    }
}

/// Extracts the `Path=...` entry from a Windows `LanmanServer\Shares` multi-string.
pub fn parse_share_registry_path(raw: &[u16]) -> Option<String> {
    for entry in raw.split(|&c| c == 0) {
        if entry.is_empty() {
            continue;
        }
        let text = String::from_utf16_lossy(entry);
        if text.len() >= 5 && text[..5].eq_ignore_ascii_case("path=") {
            return Some(text[5..].to_owned());
        }
    }
    None
}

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

fn query_dos_device(drive: char) -> Option<String> {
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
    let len = written as usize;
    let end = buffer[..len].iter().position(|&c| c == 0).unwrap_or(len);
    String::from_utf16(&buffer[..end]).ok()
}

fn network_connection(drive: char) -> Option<String> {
    const NO_ERROR: u32 = 0;

    let local = WString::from_str(format!("{}:", drive.to_ascii_uppercase()));
    let mut buffer = vec![0_u16; 1024];
    let mut len = u32::try_from(buffer.len()).ok()?;
    // SAFETY: `local` is null-terminated and `buffer` is valid for `len` u16 writes.
    let status = unsafe { WNetGetConnectionW(local.as_ptr(), buffer.as_mut_ptr(), &mut len) };
    if status != NO_ERROR {
        return None;
    }
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16(&buffer[..end]).ok()
}

fn is_this_computer(host: &str) -> bool {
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

fn computer_name(kind: u32) -> Option<String> {
    let mut size = 0_u32;
    // SAFETY: Passing a null buffer queries the required length including the terminating NUL.
    unsafe { GetComputerNameExW(kind, ptr::null_mut(), &mut size) };
    if size == 0 {
        return None;
    }
    let mut buffer = vec![0_u16; size as usize];
    // SAFETY: `buffer` has space for `size` u16 values, as requested by the first call.
    let ok = unsafe { GetComputerNameExW(kind, buffer.as_mut_ptr(), &mut size) };
    if ok == 0 {
        return None;
    }
    String::from_utf16(&buffer[..size as usize]).ok()
}

fn registry_share_path(share: &str) -> Option<String> {
    const HKEY_LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
    const RRF_RT_REG_MULTI_SZ: u32 = 0x0000_0020;

    let sub_key = WString::from_str(r"SYSTEM\CurrentControlSet\Services\LanmanServer\Shares");
    let value = WString::from_str(share);
    let mut bytes = 0_u32;
    // SAFETY: Both strings are null-terminated; null data queries the required byte size.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            sub_key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_MULTI_SZ,
            ptr::null_mut(),
            ptr::null_mut(),
            &mut bytes,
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
            &mut bytes,
        )
    };
    if status != 0 {
        return None;
    }
    parse_share_registry_path(&buffer)
}

/// Characters that Windows does not allow in names, and that could change the meaning of a script.
pub fn is_forbidden(c: char) -> bool {
    c.is_control() || matches!(c, '"' | '<' | '>' | '|' | '*' | '?')
}

fn without_trailing_backslash(path: &str) -> String {
    let path = path.trim_end_matches('\\');
    if path.len() == 2 && path.ends_with(':') {
        format!("{path}\\")
    } else {
        path.to_owned()
    }
}

/// Returns the drive letter, `None` for a network path, or an error if the path is not absolute.
fn drive_of(path: &str) -> Result<Option<char>, SourceError> {
    let path = Path::new(path);
    match path.components().next() {
        Some(Component::Prefix(prefix)) if path.is_absolute() => match prefix.kind() {
            Prefix::Disk(letter) => Ok(Some(char::from(letter).to_ascii_uppercase())),
            Prefix::UNC(_, share) if !share.is_empty() => Ok(None),
            _ => Err(SourceError::Invalid),
        },
        _ => Err(SourceError::Invalid),
    }
}
