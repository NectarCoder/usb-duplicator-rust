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
    pub source: Source,
    pub drives: Vec<char>,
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
            && !is_source // it would be overwritten
    }

    /// Generates the script. `batch_name` is the name of the batch number file, if one is wanted.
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
            Some(file) => [Some(file), batch_name.map(escape)]
                .into_iter()
                .flatten()
                .map(|name| format!(" \"{name}\""))
                .collect(),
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

#[cfg(test)]
mod tests {
    use std::{
        fs,
        os::windows::process::CommandExt,
        path::Path,
        process::{Command, Stdio},
        sync::{Mutex, PoisonError},
    };

    use winsafe::{GetLogicalDrives, WString};

    use super::*;
    use crate::files::CREATE_NO_WINDOW;

    fn job(source: Source, drives: &[char], parallel: bool, clear: Option<ClearMode>) -> Job {
        Job {
            source,
            drives: drives.to_vec(),
            options: Options { parallel, clear },
        }
    }

    /// The lines after the header.
    fn commands(job: &Job, batch_name: Option<&str>) -> Vec<String> {
        let script = job.script(batch_name);
        let (_, commands) = script.split_once(")\r\n\r\n").unwrap();
        commands.lines().map(str::to_owned).collect()
    }

    #[test]
    fn complete_script() {
        let job = job(
            Source::test_folder("D:\\My Media"),
            &['E'],
            false,
            Some(ClearMode::AllFirst),
        );
        assert_eq!(
            job.script(Some("BATCHNO.GVA")),
            [
                "CHCP 65001 > NUL",
                "IF NOT EXIST \"D:\\My Media\\\" (",
                "    ECHO ERROR: \"D:\\My Media\" was not found. Nothing was deleted or copied.",
                "    PAUSE",
                "    EXIT /B 1",
                ")",
                "",
                "ECHO %date% %time% > \"D:\\My Media\\BATCHNO.GVA\"",
                "ECHO \"Batch number generated successfully.\"",
                "",
                "RMDIR /S /Q E:\\",
                "ECHO E DRIVE DELETED",
                "ROBOCOPY \"D:\\My Media\" E:\\ /MIR",
                "",
            ]
            .join("\r\n")
        );
    }

    #[test]
    fn order_of_clearing_and_copying() {
        let source = Source::test_folder("D:\\x");
        let clear_e = ["RMDIR /S /Q E:\\", "ECHO E DRIVE DELETED"];
        let clear_f = ["RMDIR /S /Q F:\\", "ECHO F DRIVE DELETED"];
        let copy_e = ["ROBOCOPY \"D:\\x\" E:\\ /MIR"];
        let copy_f = ["ROBOCOPY \"D:\\x\" F:\\ /MIR"];

        let all_first = job(
            source.clone(),
            &['E', 'F'],
            false,
            Some(ClearMode::AllFirst),
        );
        assert_eq!(
            commands(&all_first, None),
            [&clear_e[..], &clear_f, &copy_e, &copy_f].concat()
        );
        let one_by_one = job(source, &['E', 'F'], false, Some(ClearMode::OneByOne));
        assert_eq!(
            commands(&one_by_one, None),
            [&clear_e[..], &copy_e, &clear_f, &copy_f].concat()
        );
    }

    #[test]
    fn existing_data_is_only_deleted_on_request() {
        for source in [Source::test_folder("D:\\x"), Source::test_file("D:\\x")] {
            for parallel in [false, true] {
                let script = job(source.clone(), &['E'], parallel, None).script(None);
                for deletes in ["RMDIR", "/MIR", "/PURGE"] {
                    assert!(!script.contains(deletes), "{script}");
                }
            }
        }
    }

    #[test]
    fn parallel_copies_open_their_own_windows() {
        let job = job(Source::test_folder("D:\\x"), &['E', 'F'], true, None);
        for command in commands(&job, None) {
            assert!(command.starts_with("START CMD /K ROBOCOPY "), "{command}");
        }
    }

    #[test]
    fn whole_drive_does_not_break_the_quotes() {
        let job = job(Source::test_folder("D:\\"), &['E'], false, None);
        assert!(job.script(None).contains("IF NOT EXIST \"D:\\\" ("));
        assert_eq!(
            commands(&job, Some("B.GVA")),
            [
                "ECHO %date% %time% > \"D:\\B.GVA\"",
                "ECHO \"Batch number generated successfully.\"",
                "",
                "ROBOCOPY \"D:\\\\\" E:\\ /E",
            ]
        );
    }

    #[test]
    fn single_file_is_copied_from_its_folder() {
        let job = job(Source::test_file("D:\\x\\song.mp3"), &['E'], false, None);
        assert!(
            job.script(None)
                .contains("IF NOT EXIST \"D:\\x\\song.mp3\" (")
        );
        assert_eq!(
            commands(&job, None),
            ["ROBOCOPY \"D:\\x\" E:\\ \"song.mp3\""]
        );
        assert_eq!(
            commands(&job, Some("B.GVA")).last().unwrap(),
            "ROBOCOPY \"D:\\x\" E:\\ \"song.mp3\" \"B.GVA\""
        );
    }

    #[test]
    fn percent_signs_are_escaped() {
        let mut job = job(Source::test_folder("D:\\%TEMP%"), &['E'], false, None);
        assert_eq!(commands(&job, None), ["ROBOCOPY \"D:\\%%TEMP%%\" E:\\ /E"]);
        job.options.parallel = true;
        job.source = Source::test_folder("D:\\100% real");
        assert_eq!(
            commands(&job, None),
            ["START CMD /K ROBOCOPY \"D:\\100%% real\" E:\\ /E"]
        );
    }

    #[test]
    fn parallel_copies_get_ambiguous_paths_in_variables() {
        let folder = job(Source::test_folder("D:\\%TEMP%"), &['E'], true, None);
        assert_eq!(
            commands(&folder, None),
            [
                "SET \"USB_DUPLICATOR_FOLDER=D:\\%%TEMP%%\"",
                "",
                "START CMD /K ROBOCOPY \"%%USB_DUPLICATOR_FOLDER%%\" E:\\ /E",
            ]
        );
        let file = job(Source::test_file("D:\\%a%.mp3"), &['E'], true, None);
        assert_eq!(
            commands(&file, None),
            [
                "SET \"USB_DUPLICATOR_FOLDER=D:\\\\\"",
                "SET \"USB_DUPLICATOR_FILE=%%a%%.mp3\"",
                "",
                "START CMD /K ROBOCOPY \"%%USB_DUPLICATOR_FOLDER%%\" E:\\ \"%%USB_DUPLICATOR_FILE%%\"",
            ]
        );
    }

    #[test]
    fn batch_names() {
        let job = job(Source::test_file("D:\\song.mp3"), &['E'], false, None);
        assert!(job.accepts_batch_name("BATCHNO.GVA"));
        for name in ["", " ", "..\\x", "a/b", "a:b", "a\"b", "%x%", "SONG.mp3"] {
            assert!(!job.accepts_batch_name(name), "{name}");
        }
    }

    // The next tests run real scripts on temporary drive letters that point to temporary
    // folders. They only run on request: `cargo test -- --ignored script_runs`. `RMDIR` is replaced,
    // so that a mistake can never clear a real drive.

    const NAMES: [&str; 3] = ["plain", "Übung 音楽", "100% & (real) %TEMP%"];

    /// Runs `test` for all names at the same time, because each script takes a while.
    fn for_each_name(test: impl Fn(&str) + Sync) {
        std::thread::scope(|scope| {
            for name in NAMES {
                let test = &test;
                scope.spawn(move || test(name));
            }
        });
    }

    /// Creates the folder `name` with some files in `parent` and returns its path.
    fn source_folder(parent: &Path, name: &str) -> String {
        let folder = parent.join(name);
        fs::create_dir_all(folder.join("sub")).unwrap();
        fs::write(folder.join("song ü.mp3"), "new").unwrap();
        fs::write(folder.join("sub").join("b.txt"), "b").unwrap();
        folder.to_str().unwrap().to_owned()
    }

    #[test]
    #[ignore = "creates temporary drive letters"]
    fn script_runs_for_folder() {
        for_each_name(|name| {
            let parent = tempfile::tempdir().unwrap();
            let folder = source_folder(parent.path(), name);
            let usb = TestDrive::with_old_files();
            run(&folder, &usb, None);
            assert_eq!(usb.read("song ü.mp3").as_deref(), Some("new"), "{name}");
            assert_eq!(usb.read("sub\\b.txt").as_deref(), Some("b"), "{name}");
            assert!(usb.read("N.GVA").is_some(), "{name}");
            assert_eq!(usb.read("old\\old.txt").as_deref(), Some("old"), "{name}");
        });
    }

    #[test]
    #[ignore = "creates temporary drive letters"]
    fn script_runs_for_single_file() {
        for_each_name(|name| {
            let parent = tempfile::tempdir().unwrap();
            let folder = source_folder(parent.path(), name);
            let usb = TestDrive::with_old_files();
            run(&format!("{folder}\\song ü.mp3"), &usb, None);
            assert_eq!(usb.read("song ü.mp3").as_deref(), Some("new"), "{name}");
            assert!(usb.read("N.GVA").is_some(), "{name}");
            assert_eq!(usb.read("sub\\b.txt"), None, "{name}");
            assert_eq!(usb.read("old\\old.txt").as_deref(), Some("old"), "{name}");
        });
    }

    #[test]
    #[ignore = "creates temporary drive letters"]
    fn script_runs_in_parallel() {
        for_each_name(|name| {
            let parent = tempfile::tempdir().unwrap();
            let folder = source_folder(parent.path(), name);
            let file_name = format!("{name} %PATH%.txt");
            fs::write(Path::new(&folder).join(&file_name), "file").unwrap();

            let usb = TestDrive::with_old_files();
            run_with(&format!("{folder}\\{file_name}"), &usb, true, None);
            assert_eq!(usb.read(&file_name).as_deref(), Some("file"), "{name}");
            assert_eq!(usb.read("sub\\b.txt"), None, "{name}");
            run_with(&folder, &usb, true, None);
            assert_eq!(usb.read("sub\\b.txt").as_deref(), Some("b"), "{name}");
            assert!(usb.read("N.GVA").is_some(), "{name}");
            assert_eq!(usb.read("old\\old.txt").as_deref(), Some("old"), "{name}");
        });
    }

    #[test]
    #[ignore = "creates temporary drive letters"]
    fn script_runs_for_whole_drive() {
        let source = TestDrive::new();
        source_folder(source.path(), "x");
        let usb = TestDrive::with_old_files();
        let root = format!("{}:\\", source.letter);
        let output = run(&root, &usb, Some(ClearMode::OneByOne));
        assert!(output.contains(&format!("WOULD CLEAR {}:\\", usb.letter)));
        assert_eq!(usb.read("x\\sub\\b.txt").as_deref(), Some("b"));
        assert_eq!(usb.read("old\\old.txt"), None);
    }

    #[test]
    #[ignore = "creates temporary drive letters"]
    fn script_runs_nothing_without_source() {
        for_each_name(|name| {
            let parent = tempfile::tempdir().unwrap();
            let folder = source_folder(parent.path(), name);
            let usb = TestDrive::with_old_files();
            let output = run(&format!("{folder} x"), &usb, Some(ClearMode::AllFirst));
            assert!(output.contains("Nothing was deleted or copied"), "{name}");
            assert!(!output.contains("WOULD CLEAR"), "{name}");
            assert_eq!(usb.read("old\\old.txt").as_deref(), Some("old"), "{name}");
        });
    }

    /// A temporary folder with its own drive letter.
    struct TestDrive {
        folder: tempfile::TempDir,
        letter: char,
    }

    impl TestDrive {
        fn new() -> Self {
            let folder = tempfile::tempdir().unwrap();
            fs::write(folder.path().join("marker"), "").unwrap();
            let letter = map_free_letter(folder.path());
            let drive = Self { folder, letter };
            // The scripts delete everything, so make sure that this is not a real drive.
            assert!(fs::exists(format!("{letter}:\\marker")).unwrap());
            fs::remove_file(drive.path().join("marker")).unwrap();
            assert!(!fs::exists(format!("{letter}:\\marker")).unwrap());
            drive
        }

        fn with_old_files() -> Self {
            let drive = Self::new();
            fs::create_dir(drive.path().join("old")).unwrap();
            fs::write(drive.path().join("old").join("old.txt"), "old").unwrap();
            drive
        }

        fn path(&self) -> &Path {
            self.folder.path()
        }

        fn read(&self, name: &str) -> Option<String> {
            fs::read_to_string(self.path().join(name)).ok()
        }
    }

    impl Drop for TestDrive {
        fn drop(&mut self) {
            define_dos_device(
                DDD_REMOVE_DEFINITION | DDD_EXACT_MATCH_ON_REMOVE,
                self.letter,
                self.path(),
            );
        }
    }

    const DDD_REMOVE_DEFINITION: u32 = 0x2;
    const DDD_EXACT_MATCH_ON_REMOVE: u32 = 0x4;
    const DDD_NO_BROADCAST_SYSTEM: u32 = 0x8;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn DefineDosDeviceW(flags: u32, device: *const u16, target: *const u16) -> i32;
    }

    fn map_free_letter(folder: &Path) -> char {
        // Keeps two tests from choosing the same letter.
        static LOCK: Mutex<()> = Mutex::new(());
        let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let used = GetLogicalDrives();
        let (_, letter) = (0..26)
            .zip('A'..='Z')
            .skip(6)
            .filter(|(bit, _)| used & (1 << bit) == 0)
            .last()
            .expect("there is a free drive letter");
        assert!(define_dos_device(0, letter, folder));
        letter
    }

    /// Does the same as `SUBST`, which can hang because it waits until all windows know about it.
    fn define_dos_device(flags: u32, letter: char, folder: &Path) -> bool {
        let device = WString::from_str(format!("{letter}:"));
        let target = WString::from_str(folder.to_str().unwrap());
        // SAFETY: both strings are null-terminated and outlive the call.
        let result = unsafe {
            DefineDosDeviceW(
                flags | DDD_NO_BROADCAST_SYSTEM,
                device.as_ptr(),
                target.as_ptr(),
            )
        };
        result != 0
    }

    fn run(source: &str, usb: &TestDrive, clear: Option<ClearMode>) -> String {
        run_with(source, usb, false, clear)
    }

    /// Runs the script and returns what it printed.
    fn run_with(source: &str, usb: &TestDrive, parallel: bool, clear: Option<ClearMode>) -> String {
        let source = Source::from_input(source).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let script = job(source, &[usb.letter], parallel, clear)
            .script(Some("N.GVA"))
            .replace("RMDIR /S /Q", "ECHO WOULD CLEAR")
            .replace("ROBOCOPY ", "ROBOCOPY /R:0 ") // by default it retries for months
            // Still a second Command Prompt, but without a window that stays open.
            .replace(PARALLEL_PREFIX, "START /B /WAIT CMD /C ");
        assert!(!script.contains("RMDIR"));
        fs::write(dir.path().join("test.bat"), script).unwrap();
        // Starts with the character set of a typical Command Prompt.
        let output = Command::new("cmd")
            .args(["/d", "/c", "chcp 437 > nul & .\\test.bat"])
            .current_dir(dir.path())
            .creation_flags(CREATE_NO_WINDOW) // otherwise each script opens a window
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        // Shown if the test fails.
        println!("{} {text}", output.status);
        println!("{}", String::from_utf8_lossy(&output.stderr));
        text
    }
}
