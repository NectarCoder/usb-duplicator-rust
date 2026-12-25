//! Tests of `source.rs`.

use std::path::Path;

use proptest::prelude::*;
use rstest::rstest;
use usb_duplicator::source::{Source, SourceError, is_forbidden};

use crate::{test_file, test_folder};

#[rstest]
#[case::folder("D:\\My Media", "D:\\My Media", Some('D'))]
#[case::trailing_backslash("D:\\My Media\\", "D:\\My Media", Some('D'))]
#[case::quotes_and_spaces("  \"d:\\My Media\"  ", "d:\\My Media", Some('D'))]
#[case::forward_slashes("D:/My Media/x", "D:\\My Media\\x", Some('D'))]
#[case::whole_drive("D:\\", "D:\\", Some('D'))]
#[case::only_a_letter("D:", "D:\\", Some('D'))]
#[case::network_share("\\\\server\\share\\", "\\\\server\\share", None)]
#[case::network_folder("\\\\server\\share\\a", "\\\\server\\share\\a", None)]
fn folders_are_normalised(#[case] input: &str, #[case] folder: &str, #[case] drive: Option<char>) {
    let source = test_folder(input);
    assert_eq!(source.folder(), folder);
    assert_eq!(source.path(), folder);
    assert_eq!(source.file(), None);
    assert_eq!(source.drive(), drive);
}

#[rstest]
#[case::on_a_whole_drive("D:\\song.mp3", "D:\\", "song.mp3")]
#[case::in_a_folder("D:\\My Media\\song.mp3", "D:\\My Media", "song.mp3")]
#[case::on_a_network_share("\\\\server\\share\\a.mp3", "\\\\server\\share", "a.mp3")]
fn files_are_split_from_their_folder(
    #[case] input: &str,
    #[case] folder: &str,
    #[case] file: &str,
) {
    let source = test_file(input);
    assert_eq!(source.folder(), folder);
    assert_eq!(source.file(), Some(file));
    assert_eq!(source.path(), input);
}

#[rstest]
#[case::nothing("")]
#[case::spaces("  ")]
#[case::quotes("\"\"")]
fn empty_paths_are_rejected(#[case] input: &str) {
    assert_eq!(Source::from_input(input), Err(SourceError::Empty));
}

#[rstest]
#[case::relative("Media")]
#[case::relative_to_a_drive("D:Media")]
#[case::no_drive("\\Media")]
#[case::server_without_share("\\\\server")]
#[case::verbatim("\\\\?\\D:\\Media")]
#[case::device("\\\\.\\D:\\Media")]
#[case::another_command("D:\\a\" & del b")]
#[case::wildcard("D:\\*")]
#[case::line_break("D:\\a\nb")]
fn unusable_paths_are_rejected(#[case] input: &str) {
    assert_eq!(Source::from_input(input), Err(SourceError::Invalid));
}

/// Random text, and text that starts like a real path.
fn any_input() -> impl Strategy<Value = String> {
    prop_oneof![
        any::<String>(),
        "[a-zA-Z]:[\\\\/].{0,20}",
        "\\\\\\\\[a-z]{1,4}\\\\[a-z]{1,4}.{0,20}",
    ]
}

proptest! {
    #[test]
    fn accepted_paths_are_safe_and_normalised(input in any_input(), is_file in any::<bool>()) {
        // Does not look for the file, because random network paths would take forever.
        if let Ok(source) = Source::new(&input, |_| is_file) {
            let path = source.path();
            prop_assert!(Path::new(&path).is_absolute(), "{}", path);
            prop_assert!(!path.chars().any(is_forbidden), "{}", path);
            prop_assert!(!path.contains('/'), "{}", path);
            prop_assert!(!path.ends_with('\\') || path.len() == 3, "{}", path);
            let first = path.chars().next().unwrap().to_ascii_uppercase();
            prop_assert_eq!(source.drive(), Some(first).filter(|c| *c != '\\'));
        }
    }
}
