//! The folder or file to copy.

use std::path::{Component, Path, Prefix};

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

    fn new(input: &str, is_file: impl Fn(&Path) -> bool) -> Result<Self, SourceError> {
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

#[cfg(test)]
impl Source {
    pub fn test_folder(path: &str) -> Self {
        Self::new(path, |_| false).unwrap()
    }

    pub fn test_file(path: &str) -> Self {
        Self::new(path, |_| true).unwrap()
    }
}

#[cfg(test)]
mod tests {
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
}
