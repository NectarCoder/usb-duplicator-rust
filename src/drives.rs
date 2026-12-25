//! Drive letter parsing and safety checks.

/// Shown when the manually entered letters include the system drive.
pub const C_DRIVE_ENTERED: &str = "WARNING: Drive letter verifier has detected that you have entered the 'C:' letter. By default, the 'C:' drive is the system disk on Windows - continuing can potentially erase your system drive!";

/// Parses comma-separated drive letters, e.g. `x, y,z`.
///
/// Anything that is not a single letter is dropped. The result is sorted and has no duplicates.
pub fn parse_manual_input(input: &str) -> Vec<char> {
    let mut drives: Vec<char> = input.split(',').filter_map(parse_letter).collect();
    drives.sort_unstable();
    drives.dedup();
    drives
}

fn parse_letter(entry: &str) -> Option<char> {
    // Upper-casing can produce several characters (ß becomes SS), which makes the entry invalid.
    let mut chars = entry
        .chars()
        .filter(|c| *c != ' ')
        .flat_map(char::to_uppercase);
    match (chars.next(), chars.next()) {
        (Some(letter), None) if letter.is_ascii_uppercase() => Some(letter),
        _ => None,
    }
}

/// Formats drives one per line, e.g. `E:\r\nF:\r\n`.
pub fn format_list(drives: &[char]) -> String {
    drives.iter().map(|drive| format!("{drive}:\r\n")).collect()
}

/// Returns the drive letters of labels such as `E:`.
pub fn from_labels<S: AsRef<str>>(labels: &[S]) -> Vec<char> {
    labels
        .iter()
        .filter_map(|label| label.as_ref().chars().next())
        .collect()
}

/// Tells whether the system drive is among the destinations.
pub fn contains_c_drive(drives: &[char]) -> bool {
    drives.contains(&'C')
}

/// Returns the warning for manually entered letters, or an empty string if `C:` is not used.
pub fn manual_c_drive_warning(drives: &[char]) -> &'static str {
    if contains_c_drive(drives) {
        C_DRIVE_ENTERED
    } else {
        ""
    }
}

#[cfg(test)]
mod tests;
