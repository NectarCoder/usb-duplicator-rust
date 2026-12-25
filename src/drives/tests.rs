//! Tests of `drives.rs`.

use super::*;
use crate::test_support::rows;

#[test]
fn manual_input_matches_java() {
    let rows = rows(include_str!("../../tests/fixtures/manual_input.tsv"));
    assert_eq!(rows.len(), 18);
    for row in rows {
        let drives = parse_manual_input(&row[0]);
        // The Java version left it to the text box to use Windows line endings.
        let expected = row[1].replace('\n', "\r\n");
        assert_eq!(format_list(&drives), expected, "input {:?}", row[0]);
        assert_eq!(
            manual_c_drive_warning(&drives),
            row[2],
            "input {:?}",
            row[0]
        );
    }
}

#[test]
fn labels_keep_their_order() {
    assert_eq!(from_labels(&["G:", "C:", "E:"]), ['G', 'C', 'E']);
    assert!(from_labels::<&str>(&[]).is_empty());
}
