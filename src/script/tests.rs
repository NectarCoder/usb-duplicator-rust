//! Tests of `script.rs`.

use std::{
    fs,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
};

use super::*;
use crate::{files::CREATE_NO_WINDOW, test_drive::TestDrive};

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
