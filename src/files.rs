//! Writing script files and running them in Command Prompt.

use std::{
    env, fs, io,
    os::windows::process::CommandExt,
    path::{Component, Path, PathBuf, Prefix},
    process::{self, Command, Stdio},
};

use winsafe::GetSystemDirectory;

/// Name of the app's folder in the temporary folder.
pub const TEMP_DIR: &str = "USB Duplicator";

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
pub fn is_usable(dir: &Path, destinations: &[char]) -> bool {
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

/// Prevents Command Prompt from searching the current folder before `PATH`.
pub const NO_CURRENT_DIR_IN_PATH: &str = "NoDefaultCurrentDirectoryInExePath";

/// Saves `script` to `batch-runs\latestrun.bat` under `base` and runs it in a new Command Prompt.
///
/// The window must never close by itself, so that the results stay readable. It is independent of
/// this process, so it also stays open when the app is closed.
pub fn run(base: &Path, script: &str) -> io::Result<()> {
    let dir = base.join(RUN_DIR);
    fs::create_dir_all(&dir)?;
    export(&dir.join(RUN_FILE), script)?;
    let cmd = system_cmd();
    let launcher = Command::new(&cmd)
        .raw_arg(launch_arguments(&cmd))
        .current_dir(base)
        // Keeps Command Prompt from running a planted `robocopy` or `cmd` in `base`.
        .env(NO_CURRENT_DIR_IN_PATH, "1")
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

/// Full path to Windows' `cmd.exe`, so a file named `cmd.exe` next to the app is never run.
pub fn system_cmd() -> PathBuf {
    let system_dir = GetSystemDirectory()
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(r"C:\Windows\System32"));
    system_dir.join("cmd.exe")
}

/// `/c` ends the hidden launcher. `/k` keeps the visible window open. `/d` skips AutoRun hooks.
pub fn launch_arguments(cmd: &Path) -> String {
    format!(
        "/d /c start \"Running USB Duplication...\" \"{}\" /d /k \"{RUN_DIR}\\{RUN_FILE}\"",
        cmd.display()
    )
}
