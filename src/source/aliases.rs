//! Finds out whether two paths lead to the same place under different names.
//!
//! A drive letter can be an alias for a folder (`SUBST`), a network share or another drive letter of
//! the same volume. A share can be on this computer, and a folder can be a junction. Clearing a
//! destination drive would delete the source if both are the same place, whatever they are called.

use std::path::Path;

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

/// Tells whether two resolved paths are the same folder or one contains the other.
pub(super) fn overlap(a: &[String], b: &[String]) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

/// Limits how many aliases are followed, because `SUBST` drives can point to each other.
const MAX_ALIAS_HOPS: usize = 8;

/// Follows all aliases in `path` and returns what is left as segments that can be compared.
pub(super) fn resolve(path: &str, lookup: &dyn DriveLookup) -> Vec<String> {
    let mut current = path.to_owned();
    for _ in 0..MAX_ALIAS_HOPS {
        match follow_alias(&current, lookup) {
            Some(target) => current = target,
            None => return to_segments(&on_device(&current, lookup).unwrap_or(current)),
        }
    }
    to_segments(&current)
}

/// Replaces the first alias in `path` with its target. Returns `None` if there is no alias.
fn follow_alias(path: &str, lookup: &dyn DriveLookup) -> Option<String> {
    if let Some((host, share, rest)) = parse_unc(path) {
        if !lookup.is_local_host(host) {
            return None;
        }
        let root = match admin_share_drive(share) {
            Some(drive) => format!("{drive}:\\"),
            None => lookup.local_share_path(share)?,
        };
        return Some(join_path(&root, rest));
    }

    let (drive, rest) = parse_drive_path(path)?;
    if let Some(share) = lookup.network_target(drive) {
        return Some(join_path(&share, rest));
    }
    if let Some(target) = lookup.dos_device(drive).as_deref().and_then(subst_target) {
        return Some(join_path(&target, rest));
    }
    let full = join_path(&format!("{drive}:\\"), rest);
    let canonical = canonicalize_existing_prefix(&full, lookup);
    (!canonical.eq_ignore_ascii_case(&full)).then_some(canonical)
}

/// Returns the folder or share behind a `SUBST` drive, or `None` if `device` is a real one.
fn subst_target(device: &str) -> Option<String> {
    if let Some(share) = device.strip_prefix(r"\??\UNC\") {
        Some(format!(r"\\{share}"))
    } else {
        device.strip_prefix(r"\??\").map(str::to_owned)
    }
}

/// Replaces the drive letter with its volume, because a volume can have several letters.
fn on_device(path: &str, lookup: &dyn DriveLookup) -> Option<String> {
    let (drive, rest) = parse_drive_path(path)?;
    Some(join_path(&lookup.dos_device(drive)?, rest))
}

/// Resolves junctions in the part of a local path that exists, and keeps the rest as it is.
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

/// Splits `\\host\share\rest` into its parts.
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

/// Splits `D:\rest` into the upper-case drive letter and the rest.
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

/// Splits a path into lower-case segments and applies `.` and `..`.
///
/// The first segments are the kind of path and its root, which `..` cannot leave.
fn to_segments(path: &str) -> Vec<String> {
    let (mut segments, rest): (Vec<String>, Vec<&str>) =
        if let Some((host, share, rest)) = parse_unc(path) {
            let host = host.trim_end_matches('.').to_lowercase();
            (
                vec!["unc".to_owned(), host, share.to_lowercase()],
                rest.split('\\').collect(),
            )
        } else if let Some(device) = path.strip_prefix('\\') {
            // The root of `\Device\HarddiskVolume3\Folder` is `\Device\HarddiskVolume3`.
            let mut parts = device.split('\\').filter(|part| !part.is_empty());
            let mut root = vec!["nt".to_owned()];
            root.extend(parts.by_ref().take(2).map(str::to_lowercase));
            (root, parts.collect())
        } else if let Some((drive, rest)) = parse_drive_path(path) {
            let root = format!("disk:{}", drive.to_ascii_lowercase());
            (vec![root], rest.split('\\').collect())
        } else {
            (vec!["other".to_owned()], path.split('\\').collect())
        };

    let root_len = segments.len();
    for part in rest {
        match part {
            "" | "." => {}
            ".." => {
                if segments.len() > root_len {
                    segments.pop();
                }
            }
            _ => segments.push(part.to_lowercase()),
        }
    }
    segments
}
