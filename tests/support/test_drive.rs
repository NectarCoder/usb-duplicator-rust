//! Temporary drive letters, so that tests can run real scripts without touching a real drive.

use std::{env, fs, path::Path};

use winsafe::{GetLogicalDrives, WString};

/// A temporary folder with its own drive letter.
pub struct TestDrive {
    folder: tempfile::TempDir,
    pub letter: char,
}

impl TestDrive {
    pub fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("marker"), "").unwrap();
        let letter = map_free_letter(folder.path());
        let drive = Self { folder, letter };
        // The scripts delete everything, so make sure that this is not a real drive.
        assert!(fs::exists(format!("{letter}:\\marker")).unwrap());
        fs::remove_file(drive.path().join("marker")).unwrap();
        assert!(!fs::exists(format!("{letter}:\\marker")).unwrap());
        drive
    }

    pub fn with_old_files() -> Self {
        let drive = Self::new();
        fs::create_dir(drive.path().join("old")).unwrap();
        fs::write(drive.path().join("old").join("old.txt"), "old").unwrap();
        drive
    }

    pub fn path(&self) -> &Path {
        self.folder.path()
    }

    pub fn read(&self, name: &str) -> Option<String> {
        fs::read_to_string(self.path().join(name)).ok()
    }
}

impl Drop for TestDrive {
    fn drop(&mut self) {
        define_dos_device(
            DDD_REMOVE_DEFINITION | DDD_EXACT_MATCH_ON_REMOVE,
            self.letter,
            self.path(),
        );
    }
}

const DDD_REMOVE_DEFINITION: u32 = 0x2;
const DDD_EXACT_MATCH_ON_REMOVE: u32 = 0x4;
const DDD_NO_BROADCAST_SYSTEM: u32 = 0x8;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn DefineDosDeviceW(flags: u32, device: *const u16, target: *const u16) -> i32;
}

fn map_free_letter(folder: &Path) -> char {
    // Keeps two tests from choosing the same letter, even if they run in different processes. The
    // lock ends when the file is closed.
    let lock = fs::File::create(env::temp_dir().join("usb-duplicator-test-drives.lock")).unwrap();
    lock.lock().unwrap();
    let used = GetLogicalDrives();
    let (_, letter) = (0..26)
        .zip('A'..='Z')
        .skip(6)
        .filter(|(bit, _)| used & (1 << bit) == 0)
        .last()
        .expect("there is a free drive letter");
    assert!(define_dos_device(0, letter, folder));
    letter
}

/// Does the same as `SUBST`, which can hang because it waits until all windows know about it.
fn define_dos_device(flags: u32, letter: char, folder: &Path) -> bool {
    let device = WString::from_str(format!("{letter}:"));
    let target = WString::from_str(folder.to_str().unwrap());
    // SAFETY: both strings are null-terminated and outlive the call.
    let result = unsafe {
        DefineDosDeviceW(
            flags | DDD_NO_BROADCAST_SYSTEM,
            device.as_ptr(),
            target.as_ptr(),
        )
    };
    result != 0
}
