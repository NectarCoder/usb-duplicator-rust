//! The folder or file to copy.

mod aliases;
mod windows;

use std::path::{Component, Path, Prefix};

pub use aliases::DriveLookup;
pub use windows::{parse_host_address, parse_share_registry_path};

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
    ///
    /// # Errors
    ///
    /// Returns an error if nothing was entered, or if it is not a full path that Windows allows. A path
    /// that does not exist is not an error, because the script checks that when it runs.
    pub fn from_input(input: &str) -> Result<Self, SourceError> {
        Self::new(input, Path::is_file)
    }

    /// Checks what the user entered, using `is_file` to tell files from folders.
    ///
    /// # Errors
    ///
    /// Same as [`Self::from_input`].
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

    /// The folder to copy, or the one that contains the file.
    pub fn folder(&self) -> &str {
        &self.folder
    }

    /// The name of the file, or `None` if the whole folder is copied.
    pub fn file(&self) -> Option<&str> {
        self.file.as_deref()
    }

    /// The upper-case drive letter, or `None` for a network path.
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
        self.conflicts_with_drives_using(drives, &windows::WindowsLookup)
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
        let source = aliases::resolve(&self.path(), lookup);
        drives.iter().any(|drive| {
            let destination = format!("{}:\\", drive.to_ascii_uppercase());
            aliases::overlap(&source, &aliases::resolve(&destination, lookup))
        })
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
