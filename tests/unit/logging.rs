//! Tests of `logging.rs`.

use std::{fs, io};

use rstest::rstest;
use usb_duplicator::logging::{
    LOG_DIR, MAX_LOGS, create_log, delete_old_logs, file_name, format_time, is_log_name, subscriber,
};
use winsafe::SYSTEMTIME;

#[test]
fn times_are_easy_to_read() {
    let mut time = SYSTEMTIME::default();
    (time.wYear, time.wMonth, time.wDay) = (2026, 1, 2);
    (time.wHour, time.wMinute, time.wSecond) = (18, 4, 5);
    assert_eq!(format_time(&time, ':'), "2026-01-02 18:04:05");
    let name = file_name(&time);
    assert_eq!(name, "2026-01-02 18-04-05.log");
    assert!(is_log_name(&name));
}

#[rstest]
#[case::other_name("notes.log")]
#[case::without_a_time("2026-01-02.log")]
#[case::other_extension("2026-01-02 18-04-05.txt")]
#[case::letter_instead_of_a_digit("2026-01-02 18-04-0x.log")]
fn other_files_are_not_logs(#[case] name: &str) {
    assert!(!is_log_name(name));
}

#[test]
fn entries_have_a_time_and_level() {
    let dir = tempfile::tempdir().unwrap();
    let (path, file) = create_log(&dir.path().join(LOG_DIR), "x.log").unwrap();
    tracing::subscriber::with_default(subscriber(file), || {
        tracing::info!(drives = "EF", "script generated");
        tracing::error!(error = %io::Error::other("boom"), "script not started");
    });
    let log = fs::read_to_string(path).unwrap();
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 2, "{log}");
    assert!(lines[0].contains("  INFO ") && lines[0].contains("script generated drives=\"EF\""));
    assert!(lines[1].contains(" ERROR ") && lines[1].contains("error=boom"));
}

#[test]
fn only_old_logs_are_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let mut time = SYSTEMTIME::default();
    (time.wYear, time.wMonth, time.wDay) = (2026, 1, 2);
    let names: Vec<String> = (0..=MAX_LOGS)
        .map(|minute| {
            time.wHour = u16::try_from(9 + minute / 60).unwrap();
            time.wMinute = u16::try_from(minute % 60).unwrap();
            file_name(&time)
        })
        .collect();
    for name in &names {
        fs::write(dir.path().join(name), "").unwrap();
    }
    fs::write(dir.path().join("0000.log"), "").unwrap();
    delete_old_logs(dir.path()).unwrap();
    let exists = |name: &str| dir.path().join(name).exists();
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), MAX_LOGS + 1);
    assert!(exists("0000.log"));
    assert!(!exists(&names[0]));
    assert!(names[1..].iter().all(|name| exists(name)));
}
