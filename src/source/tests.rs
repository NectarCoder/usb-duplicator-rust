//! Tests of `source.rs`.

use super::*;

#[test]
fn folders_are_normalised() {
    for (input, folder, drive) in [
        ("D:\\My Media", "D:\\My Media", Some('D')),
        ("D:\\My Media\\", "D:\\My Media", Some('D')),
        ("  \"d:\\My Media\"  ", "d:\\My Media", Some('D')),
        ("D:/My Media/x", "D:\\My Media\\x", Some('D')),
        ("D:\\", "D:\\", Some('D')),
        ("D:", "D:\\", Some('D')),
        ("\\\\server\\share\\", "\\\\server\\share", None),
        ("\\\\server\\share\\a", "\\\\server\\share\\a", None),
    ] {
        let source = Source::test_folder(input);
        assert_eq!(source.folder(), folder, "{input}");
        assert_eq!(source.path(), folder, "{input}");
        assert_eq!(source.file(), None, "{input}");
        assert_eq!(source.drive(), drive, "{input}");
    }
}

#[test]
fn files_are_split_from_their_folder() {
    for (input, folder, file) in [
        ("D:\\song.mp3", "D:\\", "song.mp3"),
        ("D:\\My Media\\song.mp3", "D:\\My Media", "song.mp3"),
        ("\\\\server\\share\\a.mp3", "\\\\server\\share", "a.mp3"),
    ] {
        let source = Source::test_file(input);
        assert_eq!(source.folder(), folder, "{input}");
        assert_eq!(source.file(), Some(file), "{input}");
        assert_eq!(source.path(), input);
    }
}

#[test]
fn unusable_paths_are_rejected() {
    for input in ["", "  ", "\"\""] {
        assert_eq!(Source::from_input(input), Err(SourceError::Empty));
    }
    for input in [
        "Media",
        "D:Media",
        "\\Media",
        "\\\\server",
        "\\\\?\\D:\\Media",
        "\\\\.\\D:\\Media",
        "D:\\a\" & del b",
        "D:\\*",
        "D:\\a\nb",
    ] {
        assert_eq!(
            Source::from_input(input),
            Err(SourceError::Invalid),
            "{input}"
        );
    }
}
