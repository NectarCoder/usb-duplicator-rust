//! Writing script files and running them in Command Prompt.

use std::{
    env,
    error::Error,
    fs, io,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use winsafe::GetLocalTime;

/// Name of the app's folder in `%LOCALAPPDATA%`.
const DATA_DIR: &str = "USB Media Auto Duplicator";

/// Folder and name of the script used by "Run Instantly in Command Prompt".
const RUN_DIR: &str = "batchRuns";
const RUN_FILE: &str = "latestrun.bat";

const ERROR_LOG_DIR: &str = "error_logs";

/// Hides the console window of a new process, but not the windows that it opens itself.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Returns the folder for the app's own files. Unlike the folder of the app or the current folder,
/// it is always writable.
pub fn data_dir() -> io::Result<PathBuf> {
    let local = env::var_os("LOCALAPPDATA")
        .ok_or_else(|| io::Error::other("the variable LOCALAPPDATA is not set"))?;
    Ok(Path::new(&local).join(DATA_DIR))
}

/// Writes `script` as UTF-8, replacing any existing file.
pub fn export(path: &Path, script: &str) -> io::Result<()> {
    fs::write(path, script)
}

/// Saves `script` to `batchRuns\latestrun.bat` under `base` and runs it in a new Command Prompt.
///
/// The window must never close by itself, so that the results stay readable. It is independent of
/// this process, so it also stays open when the app is closed.
pub fn run(base: &Path, script: &str) -> io::Result<()> {
    write_in(&base.join(RUN_DIR), RUN_FILE, script)?;
    let launcher = Command::new("cmd")
        .raw_arg(launch_arguments())
        .current_dir(base)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if launcher.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("cmd returned {launcher}")))
    }
}

/// `/c` ends the hidden launcher. `/k` keeps the visible window open.
fn launch_arguments() -> String {
    format!("/c start \"Running USB Duplication...\" cmd /k \"{RUN_DIR}\\{RUN_FILE}\"")
}

/// Saves the details of `error` to a new file in `error_logs` under `base`.
pub fn log_error(base: &Path, error: &dyn Error) -> io::Result<PathBuf> {
    let now = GetLocalTime();
    let name = format!(
        "error_log_{:02}_{:02}_{:04}_{:02}_{:02}_{:02}.log",
        now.wDay, now.wMonth, now.wYear, now.wHour, now.wMinute, now.wSecond
    );
    write_in(
        &base.join(ERROR_LOG_DIR),
        &name,
        &format!("{error}\n{error:?}\n"),
    )
}

fn write_in(dir: &Path, name: &str, contents: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = dir.join(name);
    fs::write(&path, contents)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn data_dir_is_a_full_path() {
        let dir = data_dir().unwrap();
        assert!(dir.is_absolute() && dir.ends_with(DATA_DIR));
    }

    #[test]
    fn visible_window_is_kept_open() {
        assert_eq!(
            launch_arguments(),
            r#"/c start "Running USB Duplication..." cmd /k "batchRuns\latestrun.bat""#
        );
    }

    #[test]
    fn errors_are_logged_to_a_dated_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = log_error(dir.path(), &io::Error::other("boom")).unwrap();
        assert!(path.starts_with(dir.path().join("error_logs")));
        let name = path.file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with("error_log_") && name.ends_with(".log"));
        assert_eq!(name.len(), "error_log_21_12_2026_23_05_09.log".len());
        assert!(fs::read_to_string(path).unwrap().contains("boom"));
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
}
