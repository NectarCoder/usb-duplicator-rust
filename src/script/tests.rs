//! Tests of `script.rs`.

use std::{
    fs,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
};

use rstest::rstest;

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

#[rstest]
fn existing_data_is_only_deleted_on_request(
    #[values(Source::test_folder("D:\\x"), Source::test_file("D:\\x"))] source: Source,
    #[values(false, true)] parallel: bool,
    #[values("RMDIR", "/MIR", "/PURGE")] deletes: &str,
) {
    let script = job(source, &['E'], parallel, None).script(None);
    assert!(!script.contains(deletes), "{script}");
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

#[rstest]
#[case::usual("BATCHNO.GVA", true)]
#[case::empty("", false)]
#[case::space(" ", false)]
#[case::other_folder("..\\x", false)]
#[case::slash("a/b", false)]
#[case::colon("a:b", false)]
#[case::quote("a\"b", false)]
#[case::variable("%x%", false)]
#[case::source_file("SONG.mp3", false)]
fn batch_names(#[case] name: &str, #[case] accepted: bool) {
    let job = job(Source::test_file("D:\\song.mp3"), &['E'], false, None);
    assert_eq!(job.accepts_batch_name(name), accepted);
}

// The next tests run real scripts on temporary drive letters that point to temporary
// folders. They only run on request: `cargo test -- --ignored script_runs`. `RMDIR` is replaced,
// so that a mistake can never clear a real drive.

/// Creates the folder `name` with some files in `parent` and returns its path.
fn source_folder(parent: &Path, name: &str) -> String {
    let folder = parent.join(name);
    fs::create_dir_all(folder.join("sub")).unwrap();
    fs::write(folder.join("song ü.mp3"), "new").unwrap();
    fs::write(folder.join("sub").join("b.txt"), "b").unwrap();
    folder.to_str().unwrap().to_owned()
}

#[rstest]
#[case::plain("plain")]
#[case::other_characters("Übung 音楽")]
#[case::special_characters("100% & (real) %TEMP%")]
#[ignore = "creates temporary drive letters"]
fn script_runs_for_folder(#[case] name: &str) {
    let parent = tempfile::tempdir().unwrap();
    let folder = source_folder(parent.path(), name);
    let usb = TestDrive::with_old_files();
    run(&folder, &usb, None);
    assert_eq!(usb.read("song ü.mp3").as_deref(), Some("new"));
    assert_eq!(usb.read("sub\\b.txt").as_deref(), Some("b"));
    assert!(usb.read("N.GVA").is_some());
    assert_eq!(usb.read("old\\old.txt").as_deref(), Some("old"));
}

#[rstest]
#[case::plain("plain")]
#[case::other_characters("Übung 音楽")]
#[case::special_characters("100% & (real) %TEMP%")]
#[ignore = "creates temporary drive letters"]
fn script_runs_for_single_file(#[case] name: &str) {
    let parent = tempfile::tempdir().unwrap();
    let folder = source_folder(parent.path(), name);
    let usb = TestDrive::with_old_files();
    run(&format!("{folder}\\song ü.mp3"), &usb, None);
    assert_eq!(usb.read("song ü.mp3").as_deref(), Some("new"));
    assert!(usb.read("N.GVA").is_some());
    assert_eq!(usb.read("sub\\b.txt"), None);
    assert_eq!(usb.read("old\\old.txt").as_deref(), Some("old"));
}

#[rstest]
#[case::plain("plain")]
#[case::other_characters("Übung 音楽")]
#[case::special_characters("100% & (real) %TEMP%")]
#[ignore = "creates temporary drive letters"]
fn script_runs_in_parallel(#[case] name: &str) {
    let parent = tempfile::tempdir().unwrap();
    let folder = source_folder(parent.path(), name);
    let file_name = format!("{name} %PATH%.txt");
    fs::write(Path::new(&folder).join(&file_name), "file").unwrap();

    let usb = TestDrive::with_old_files();
    run_with(&format!("{folder}\\{file_name}"), &usb, true, None);
    assert_eq!(usb.read(&file_name).as_deref(), Some("file"));
    assert_eq!(usb.read("sub\\b.txt"), None);
    run_with(&folder, &usb, true, None);
    assert_eq!(usb.read("sub\\b.txt").as_deref(), Some("b"));
    assert!(usb.read("N.GVA").is_some());
    assert_eq!(usb.read("old\\old.txt").as_deref(), Some("old"));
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

#[rstest]
#[case::plain("plain")]
#[case::other_characters("Übung 音楽")]
#[case::special_characters("100% & (real) %TEMP%")]
#[ignore = "creates temporary drive letters"]
fn script_runs_nothing_without_source(#[case] name: &str) {
    let parent = tempfile::tempdir().unwrap();
    let folder = source_folder(parent.path(), name);
    let usb = TestDrive::with_old_files();
    let output = run(&format!("{folder} x"), &usb, Some(ClearMode::AllFirst));
    assert!(output.contains("Nothing was deleted or copied"));
    assert!(!output.contains("WOULD CLEAR"));
    assert_eq!(usb.read("old\\old.txt").as_deref(), Some("old"));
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
