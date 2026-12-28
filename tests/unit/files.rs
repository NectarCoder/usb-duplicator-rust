//! Tests of `files.rs`.

use std::{
    env, fs,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use usb_duplicator::files::{
    CREATE_NO_WINDOW, NO_CURRENT_DIR_IN_PATH, TEMP_DIR, data_dir, export, is_usable,
    launch_arguments, run, run_name, save_run, system_cmd,
};
use winsafe::SYSTEMTIME;

#[test]
fn export_writes_utf8_without_bom() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.bat");
    export(&path, "ECHO Übung\n").unwrap();
    assert_eq!(fs::read(&path).unwrap(), "ECHO Übung\n".as_bytes());
    export(&path, "X").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"X");
}

#[test]
fn data_dir_is_next_to_the_app() {
    let exe = env::current_exe().unwrap();
    assert_eq!(data_dir(&[]), exe.parent().unwrap());
}

#[test]
fn data_dir_is_temporary_if_the_app_is_on_a_destination() {
    let all: Vec<char> = ('A'..='Z').collect();
    assert_eq!(data_dir(&all), env::temp_dir().join(TEMP_DIR));
}

#[test]
fn unusable_folders_are_detected() {
    let dir = tempfile::tempdir().unwrap();
    assert!(is_usable(dir.path(), &[]));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    assert!(!is_usable(&dir.path().join("missing"), &[]));
    assert!(!is_usable(Path::new("\\\\server\\share"), &[]));
}

#[test]
fn write_protected_folders_are_detected() {
    let dir = tempfile::tempdir().unwrap();
    let icacls = |arguments: &[&str]| {
        let status = Command::new("icacls")
            .arg(dir.path())
            .args(arguments)
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .status();
        assert!(status.unwrap().success());
    };
    icacls(&["/deny", "*S-1-1-0:(WD)"]); // everyone: create files
    let usable = is_usable(dir.path(), &[]);
    icacls(&["/remove:d", "*S-1-1-0"]);
    assert!(!usable);
}

#[test]
fn visible_window_is_kept_open() {
    let cmd = system_cmd();
    assert!(cmd.is_absolute(), "{cmd:?}");
    assert!(cmd.is_file(), "{cmd:?}");
    assert_eq!(
        launch_arguments(Path::new(r"C:\Windows\System32\cmd.exe"), "run.bat"),
        r#"/d /c start "Running USB Duplication..." "C:\Windows\System32\cmd.exe" /d /k "batch-runs\run.bat""#
    );
}

#[test]
fn runs_are_named_after_their_start() {
    let mut time = SYSTEMTIME::default();
    (time.wYear, time.wMonth, time.wDay) = (2026, 1, 2);
    (time.wHour, time.wMinute, time.wSecond) = (18, 4, 5);
    assert_eq!(run_name(&time), "2026-01-02_18-04-05");
}

#[test]
fn runs_never_replace_each_other() {
    let dir = tempfile::tempdir().unwrap();
    let names = ["one", "two", "three"].map(|script| save_run(dir.path(), "x", script).unwrap());
    assert_eq!(names, ["x.bat", "x-2.bat", "x-3.bat"]);
    let scripts = names.map(|name| fs::read_to_string(dir.path().join(name)).unwrap());
    assert_eq!(scripts, ["one", "two", "three"]);
}

fn wait_until(what: &str, condition: impl Fn() -> bool) {
    let start = Instant::now();
    while !condition() {
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "timed out: {what}"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

/// The scripts end with `EXIT`, which closes their windows.
#[test]
#[ignore = "opens windows on the screen"]
fn second_run_does_not_change_the_first() {
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str| dir.path().join(name);
    let first = run(
        dir.path(),
        "ECHO x> started\r\n\
         :wait\r\n\
         IF NOT EXIST continue (PING -n 2 127.0.0.1 > NUL & GOTO wait)\r\n\
         ECHO x> first\r\n\
         EXIT\r\n",
    )
    .unwrap();
    wait_until("the first script starts", || file("started").exists());

    let second = run(dir.path(), "ECHO x> second\r\nEXIT\r\n").unwrap();
    assert_ne!(first, second);
    wait_until("the second script ends", || file("second").exists());
    fs::write(file("continue"), "").unwrap();
    wait_until("the first script ends", || file("first").exists());
    // Windows does not delete the current folder of a running Command Prompt.
    wait_until("both windows close", || {
        fs::remove_dir_all(dir.path()).is_ok()
    });
}

#[test]
fn planted_robocopy_in_app_folder_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let run_dir = dir.path().join("batch-runs");
    fs::create_dir_all(&run_dir).unwrap();
    fs::write(dir.path().join("robocopy.bat"), "@ECHO FAKE_ROBOCOPY\r\n").unwrap();
    fs::write(dir.path().join("cmd.bat"), "@ECHO FAKE_CMD\r\n").unwrap();
    fs::write(
        run_dir.join("run.bat"),
        "@ECHO OFF\r\nROBOCOPY\r\nSTART /B /WAIT CMD /C ROBOCOPY\r\n",
    )
    .unwrap();

    let cmd = system_cmd();
    let output = Command::new(&cmd)
        .raw_arg(r#"/d /c "batch-runs\run.bat""#)
        .current_dir(dir.path())
        .env(NO_CURRENT_DIR_IN_PATH, "1")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("FAKE_ROBOCOPY"), "{stdout}");
    assert!(!stdout.contains("FAKE_CMD"), "{stdout}");
    assert!(stdout.contains("Robust File Copy"), "{stdout}");
}

/// Opens three real windows, so it only runs on request:
/// `cargo test -- --ignored command_windows`. The commands are harmless.
#[test]
#[ignore = "opens Command Prompt windows that must be closed by hand"]
fn command_windows_stay_open() {
    let dir = std::env::temp_dir().join("usb-duplicator-window-test");
    fs::create_dir_all(&dir).unwrap();
    run(
        &dir,
        "START CMD /K ECHO test one\r\nSTART CMD /K ECHO test two\r\n",
    )
    .unwrap();
}
