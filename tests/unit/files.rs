//! Tests of `files.rs`.

use std::{
    env, fs,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
};

use usb_duplicator::files::{
    CREATE_NO_WINDOW, NO_CURRENT_DIR_IN_PATH, TEMP_DIR, data_dir, export, is_usable,
    launch_arguments, run, system_cmd,
};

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
        launch_arguments(Path::new(r"C:\Windows\System32\cmd.exe")),
        r#"/d /c start "Running USB Duplication..." "C:\Windows\System32\cmd.exe" /d /k "batch-runs\latestrun.bat""#
    );
}

#[test]
fn planted_robocopy_in_app_folder_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let run_dir = dir.path().join("batch-runs");
    fs::create_dir_all(&run_dir).unwrap();
    fs::write(dir.path().join("robocopy.bat"), "@ECHO FAKE_ROBOCOPY\r\n").unwrap();
    fs::write(dir.path().join("cmd.bat"), "@ECHO FAKE_CMD\r\n").unwrap();
    fs::write(
        run_dir.join("latestrun.bat"),
        "@ECHO OFF\r\nROBOCOPY\r\nSTART /B /WAIT CMD /C ROBOCOPY\r\n",
    )
    .unwrap();

    let cmd = system_cmd();
    let output = Command::new(&cmd)
        .raw_arg(r#"/d /c "batch-runs\latestrun.bat""#)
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
