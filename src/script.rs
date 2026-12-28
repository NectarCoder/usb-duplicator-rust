//! Batch script generation.

use crate::source::{Source, is_forbidden};

/// Prefix that opens a separate Command Prompt window per drive. `/K` keeps it open afterwards.
const PARALLEL_PREFIX: &str = "START CMD /K ";

/// Variables that hold the source if its path cannot be part of a parallel command.
const FOLDER_VARIABLE: &str = "USB_DUPLICATOR_FOLDER";
const FILE_VARIABLE: &str = "USB_DUPLICATOR_FILE";

/// When to delete the existing data on the destination drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClearMode {
    /// Clear every drive first, then start copying.
    AllFirst,
    /// Clear one drive, copy to it, then go on to the next.
    OneByOne,
}

/// How to copy to the destination drives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Copy to all drives at the same time instead of one after another.
    pub parallel: bool,
    /// Delete existing data before copying, or `None` to leave it.
    pub clear: Option<ClearMode>,
}

/// Everything that a script does, apart from the batch number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    /// What to copy.
    pub source: Source,
    /// Upper-case letters of the destination drives, in the order in which they are used.
    pub drives: Vec<char>,
    /// How to copy.
    pub options: Options,
}

impl Job {
    /// Tells whether Command Prompt could mistake part of the source path for a variable.
    ///
    /// `%%` protects a `%` in the script itself, but the windows that `START CMD` opens read their
    /// command a second time, and nothing protects it there. The path is passed in variables instead,
    /// because Command Prompt does not look for more variables in the value of a variable.
    fn has_ambiguous_source(&self) -> bool {
        self.options.parallel && self.source.path().matches('%').count() > 1
    }

    /// Tells whether `name` can be used for the batch number file.
    pub fn accepts_batch_name(&self, name: &str) -> bool {
        let is_source = self
            .source
            .file()
            .is_some_and(|file| file.to_lowercase() == name.to_lowercase());
        !name.trim().is_empty()
            && !name
                .chars()
                .any(|c| is_forbidden(c) || matches!(c, '\\' | '/' | ':' | '%'))
            && !name.ends_with(['.', ' ']) // Windows drops these, so it could be the source file
            && !is_source // it would be overwritten
    }

    /// Generates the script. `batch_name` is the name of the batch number file, if one is wanted.
    ///
    /// The name must be one that [`Self::accepts_batch_name`] accepts before the script is saved or
    /// run. The preview also shows scripts with other names, while the user is still typing.
    pub fn script(&self, batch_name: Option<&str>) -> String {
        let mut lines = self.header();
        if let Some(name) = batch_name {
            lines.extend([
                format!(
                    "ECHO %date% %time% > \"{}\"",
                    escape(&self.source.path_of(name))
                ),
                "ECHO \"Batch number generated successfully.\"".to_owned(),
                String::new(),
            ]);
        }

        if self.has_ambiguous_source() {
            lines.push(format!(
                "SET \"{FOLDER_VARIABLE}={}\"",
                self.folder_argument()
            ));
            if let Some(file) = self.source.file() {
                lines.push(format!("SET \"{FILE_VARIABLE}={}\"", escape(file)));
            }
            lines.push(String::new());
        }

        let clear = |drive: &char| {
            [
                // Without the backslash, this would only clear the current folder of the drive.
                format!("RMDIR /S /Q {drive}:\\"),
                format!("ECHO {drive} DRIVE DELETED"),
            ]
        };
        let copy = |drive: &char| self.copy_command(*drive, batch_name);
        match self.options.clear {
            None => lines.extend(self.drives.iter().map(copy)),
            Some(ClearMode::AllFirst) => {
                lines.extend(self.drives.iter().flat_map(clear));
                lines.extend(self.drives.iter().map(copy));
            }
            Some(ClearMode::OneByOne) => {
                for drive in &self.drives {
                    lines.extend(clear(drive));
                    lines.push(copy(drive));
                }
            }
        }
        lines.iter().map(|line| format!("{line}\r\n")).collect()
    }

    /// Switches to UTF-8, and stops before anything is deleted if the source does not exist.
    fn header(&self) -> Vec<String> {
        let path = escape(&self.source.path());
        // With a trailing backslash, only folders count as existing.
        let must_exist = if self.source.file().is_some() || path.ends_with('\\') {
            path.clone()
        } else {
            format!("{path}\\")
        };
        vec![
            "REM Use UTF-8 so paths with special or non-English characters work properly."
                .to_owned(),
            "CHCP 65001 > NUL".to_owned(),
            format!("IF NOT EXIST \"{must_exist}\" ("),
            format!("    ECHO ERROR: \"{path}\" was not found. Nothing was deleted or copied."),
            "    PAUSE".to_owned(),
            "    EXIT /B 1".to_owned(),
            ")".to_owned(),
            String::new(),
        ]
    }

    /// The source folder as it is written between quotes in the script.
    fn folder_argument(&self) -> String {
        let mut folder = escape(self.source.folder());
        if folder.ends_with('\\') {
            // ROBOCOPY reads \" as a quote that belongs to the path.
            folder.push('\\');
        }
        folder
    }

    /// Copies the source, and the batch number file if a single file is copied. A folder already
    /// contains the batch number file.
    fn copy_command(&self, drive: char, batch_name: Option<&str>) -> String {
        let prefix = if self.options.parallel {
            PARALLEL_PREFIX
        } else {
            ""
        };
        let (folder, file) = if self.has_ambiguous_source() {
            // Only the new window replaces these with their values.
            let variable = |name| format!("%%{name}%%");
            let file = self.source.file().map(|_| variable(FILE_VARIABLE));
            (variable(FOLDER_VARIABLE), file)
        } else {
            (self.folder_argument(), self.source.file().map(escape))
        };
        let what = match file {
            Some(file) => {
                let batch_file = batch_name.map(|name| format!(" \"{}\"", escape(name)));
                format!(" \"{file}\"{}", batch_file.unwrap_or_default())
            }
            // /MIR also deletes files that are not in the source. /E only adds and overwrites.
            None if self.options.clear.is_some() => " /MIR".to_owned(),
            None => " /E".to_owned(),
        };
        format!("{prefix}ROBOCOPY \"{folder}\" {drive}:\\{what}")
    }
}

/// Keeps Command Prompt from replacing `%name%` in a path with the value of a variable.
fn escape(path: &str) -> String {
    path.replace('%', "%%")
}
