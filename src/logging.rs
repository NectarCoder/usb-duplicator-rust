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

/// Name of the folder for the log files.
pub const LOG_DIR: &str = "logs";

/// How many log files to keep, including the current one.
pub const MAX_LOGS: usize = 150;

static LOG_FILE: OnceLock<PathBuf> = OnceLock::new();

/// Starts logging to a new file.
///
/// # Errors
///
/// Returns an error if the file cannot be created or logging was already started. The app also works
/// without a log, so the error can be ignored.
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
pub fn subscriber(file: File) -> impl Subscriber + Send + Sync {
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
pub fn format_time(time: &SYSTEMTIME, separator: char) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}{separator}{:02}{separator}{:02}",
        time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond
    )
}

/// A name such as `2026-12-23 18-05-09.log`, so that sorting by name also sorts by time. File names
/// cannot contain colons.
pub fn file_name(time: &SYSTEMTIME) -> String {
    format!("{}.log", format_time(time, '-'))
}

/// Tells whether `name` has the format of [`file_name`].
pub fn is_log_name(name: &str) -> bool {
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

/// Creates the log file `name` in `dir`, and returns its path and the open file.
///
/// # Errors
///
/// Returns an error if the folder or the file cannot be created.
pub fn create_log(dir: &Path, name: &str) -> io::Result<(PathBuf, File)> {
    fs::create_dir_all(dir)?;
    let path = dir.join(name);
    // Appends, in case the app is started twice in the same second.
    let file = OpenOptions::new().create(true).append(true).open(&path)?;
    Ok((path, file))
}

/// Deletes all but the newest [`MAX_LOGS`] logs. Files that are not logs of this app are left alone.
///
/// # Errors
///
/// Returns an error if the folder cannot be read or a file cannot be deleted.
pub fn delete_old_logs(dir: &Path) -> io::Result<()> {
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
