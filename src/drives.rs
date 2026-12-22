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

/// Formats drives one per line, e.g. `E:\nF:\n`.
pub fn format_list(drives: &[char]) -> String {
    drives.iter().map(|drive| format!("{drive}:\n")).collect()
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

/// Tells whether the source path is on one of the destination drives.
pub fn source_is_destination(source: &str, drives: &[char]) -> bool {
    source.chars().next().is_some_and(|first| {
        drives
            .iter()
            .any(|drive| drive.eq_ignore_ascii_case(&first))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::rows;

    #[test]
    fn manual_input_matches_java() {
        let rows = rows(include_str!("../tests/fixtures/manual_input.tsv"));
        assert_eq!(rows.len(), 18);
        for row in rows {
            let drives = parse_manual_input(&row[0]);
            assert_eq!(format_list(&drives), row[1], "input {:?}", row[0]);
            assert_eq!(
                manual_c_drive_warning(&drives),
                row[2],
                "input {:?}",
                row[0]
            );
        }
    }

    #[test]
    fn same_drive_check_matches_java() {
        let rows = rows(include_str!("../tests/fixtures/same_drive.tsv"));
        assert_eq!(rows.len(), 8);
        for row in rows {
            let drives: Vec<char> = row[1].chars().filter(|c| *c != ',').collect();
            let same = source_is_destination(&row[0], &drives);
            assert_eq!(same.to_string(), row[2], "source {:?}", row[0]);
        }
    }

    #[test]
    fn labels_keep_their_order() {
        assert_eq!(from_labels(&["G:", "C:", "E:"]), ['G', 'C', 'E']);
        assert!(from_labels::<&str>(&[]).is_empty());
    }
}
