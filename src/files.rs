//! Writing script files and running them in Command Prompt.

use std::{
    env, fs, io,
    os::windows::process::CommandExt,
    path::{Component, Path, PathBuf, Prefix},
    process::{self, Command, Stdio},
};

/// Name of the app's folder in the temporary folder.
const TEMP_DIR: &str = "USB Duplicator";

/// Folder and name of the script used by "Run Instantly in Command Prompt".
const RUN_DIR: &str = "batch-runs";
const RUN_FILE: &str = "latestrun.bat";

/// Hides the console window of a new process, but not the windows that it opens itself.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Returns the folder for the app's own files: the folder of the app, or a folder in the user's
/// temporary folder if that one cannot be used for a script that copies to `destinations`.
pub fn data_dir(destinations: &[char]) -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_owned))
        .filter(|dir| is_usable(dir, destinations))
        .unwrap_or_else(|| env::temp_dir().join(TEMP_DIR))
}

/// Tells whether a script that copies to `destinations` can be saved in `dir` and run from there.
fn is_usable(dir: &Path, destinations: &[char]) -> bool {
    // Command Prompt cannot use a network path as its current folder.
    let Some(Component::Prefix(prefix)) = dir.components().next() else {
        return false;
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return false;
    };
    // Clearing the drive would delete the script while it is running.
    let is_destination = destinations
        .iter()
        .any(|drive| drive.eq_ignore_ascii_case(&char::from(letter)));
    !is_destination && is_writable(dir)
}

/// Creates a file to find out, because permissions and read-only drives are hard to predict.
fn is_writable(dir: &Path) -> bool {
    let probe = dir.join(format!("usb-duplicator-{}.tmp", process::id()));
    let created = fs::File::create_new(&probe).is_ok();
    if created {
        // An empty file that stays behind does no harm.
        let _ = fs::remove_file(&probe);
    }
    created
}

/// Writes `script` as UTF-8, replacing any existing file.
pub fn export(path: &Path, script: &str) -> io::Result<()> {
    fs::write(path, script)
}

/// Saves `script` to `batch-runs\latestrun.bat` under `base` and runs it in a new Command Prompt.
///
/// The window must never close by itself, so that the results stay readable. It is independent of
/// this process, so it also stays open when the app is closed.
pub fn run(base: &Path, script: &str) -> io::Result<()> {
    let dir = base.join(RUN_DIR);
    fs::create_dir_all(&dir)?;
    export(&dir.join(RUN_FILE), script)?;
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
        assert_eq!(
            launch_arguments(),
            r#"/c start "Running USB Duplication..." cmd /k "batch-runs\latestrun.bat""#
        );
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
