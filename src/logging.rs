//! The log file of the app.
//!
//! Every start of the app gets its own file in `logs`. Errors go to the same file as everything
//! else, so that it also shows what led to them.

use std::{
    fmt,
    fs::{self, File, OpenOptions},
    io, panic,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

use tracing::{Level, Subscriber};
use tracing_subscriber::fmt::{format::Writer, time::FormatTime};
use winsafe::{GetLocalTime, SYSTEMTIME};

use crate::files;

const LOG_DIR: &str = "logs";

/// How many log files to keep, including the current one.
const MAX_LOGS: usize = 150;

static LOG_FILE: OnceLock<PathBuf> = OnceLock::new();

/// Starts logging to a new file. The app also works without a log, so the error can be ignored.
pub fn start() -> io::Result<()> {
    let dir = files::data_dir(&[]).join(LOG_DIR);
    let (path, file) = create_log(&dir, &file_name(&GetLocalTime()))?;
    tracing::subscriber::set_global_default(subscriber(file)).map_err(io::Error::other)?;
    let _ = LOG_FILE.set(path); // only fails if logging was already started
    log_panics();
    if let Err(error) = delete_old_logs(&dir) {
        tracing::warn!(%error, "could not delete old logs");
    }
    Ok(())
}

/// The current log file, or `None` if there is none.
pub fn path() -> Option<&'static Path> {
    LOG_FILE.get().map(PathBuf::as_path)
}

/// Writes every entry immediately, so that nothing is lost if the app crashes.
fn subscriber(file: File) -> impl Subscriber + Send + Sync {
    tracing_subscriber::fmt()
        .with_max_level(Level::DEBUG)
        .with_ansi(false)
        .with_timer(LocalTimer)
        .with_writer(Mutex::new(file))
        .finish()
}

/// The app has no console, so the message of a panic would be lost otherwise.
fn log_panics() {
    let default = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        tracing::error!("{info}");
        default(info);
    }));
}

/// Starts every entry with the local time.
struct LocalTimer;

impl FormatTime for LocalTimer {
    fn format_time(&self, w: &mut Writer<'_>) -> fmt::Result {
        w.write_str(&format_time(&GetLocalTime(), ':'))
    }
}

/// Formats a time such as `2026-12-23 18:05:09`.
fn format_time(time: &SYSTEMTIME, separator: char) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}{separator}{:02}{separator}{:02}",
        time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond
    )
}

/// A name such as `2026-12-23 18-05-09.log`, so that sorting by name also sorts by time. File names
/// cannot contain colons.
fn file_name(time: &SYSTEMTIME) -> String {
    format!("{}.log", format_time(time, '-'))
}

/// Tells whether `name` has the format of [`file_name`].
fn is_log_name(name: &str) -> bool {
    const FORMAT: &str = "0000-00-00 00-00-00.log";
    name.len() == FORMAT.len()
        && name.bytes().zip(FORMAT.bytes()).all(|(c, expected)| {
            if expected == b'0' {
                c.is_ascii_digit()
            } else {
                c == expected
            }
        })
}

fn create_log(dir: &Path, name: &str) -> io::Result<(PathBuf, File)> {
    fs::create_dir_all(dir)?;
    let path = dir.join(name);
    // Appends, in case that the app is started twice in the same second.
    let file = OpenOptions::new().create(true).append(true).open(&path)?;
    Ok((path, file))
}

/// Keeps the newest logs. Files that are not logs of this app are left alone.
fn delete_old_logs(dir: &Path) -> io::Result<()> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        if let Ok(name) = entry?.file_name().into_string()
            && is_log_name(&name)
        {
            names.push(name);
        }
    }
    names.sort_unstable(); // by time, because of the format
    let old = names.len().saturating_sub(MAX_LOGS);
    for name in &names[..old] {
        fs::remove_file(dir.join(name))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_easy_to_read() {
        let mut time = SYSTEMTIME::default();
        (time.wYear, time.wMonth, time.wDay) = (2026, 1, 2);
        (time.wHour, time.wMinute, time.wSecond) = (18, 4, 5);
        assert_eq!(format_time(&time, ':'), "2026-01-02 18:04:05");
        let name = file_name(&time);
        assert_eq!(name, "2026-01-02 18-04-05.log");
        assert!(is_log_name(&name));
        for other in ["notes.log", "2026-01-02.log", "2026-01-02 18-04-05.txt"] {
            assert!(!is_log_name(other), "{other}");
        }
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
        assert!(
            lines[0].contains("  INFO ") && lines[0].contains("script generated drives=\"EF\"")
        );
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
}
