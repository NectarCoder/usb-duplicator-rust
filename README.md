# USB Media Auto Duplicator

A native Windows application, written in Rust. It is a port of the original Java version and does not need Java.

The purpose of this application is to easily create batch scripts that copy data to many USB devices for distribution. In general, it is tedious to go in each time and edit a batch script to change the path and destination drives without any error checking. All of the formatting, error checking, and safety measures are taken care of - the user simply has to provide details in an easy to use GUI. No learning curve needed.

> **Warning:** The generated scripts use `ROBOCOPY /MIR`, which deletes everything on the destination drive that is not in the source folder. Always check the drive letters in the preview before running a script.

## System Requirements

Windows 10 or 11 (64-bit)

## Usage

1. Select the source folder.
2. Choose the destination drive letters with the checkboxes, the list, or by typing them.
3. Choose whether to clear the USB drives first, and whether to copy to them one by one (sequential) or all at once (parallel).
4. Click **Apply** and check the script in the preview.
5. Save the script to a file, or run it right away in Command Prompt.

Command Prompt windows stay open when the copying is done, so that you can read the results. With parallel duplication, each drive gets its own window in addition to the main one.

**Run Instantly** saves the script as `batchRuns\latestrun.bat` in the folder that the application was started from. If the script cannot be started, details are saved in `error_logs` in the same folder.

## Build

1. Install Rust with [rustup](https://rustup.rs/).
2. Install the [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with the MSVC x64/x86 build tools and a Windows SDK. The Visual Studio IDE is not needed.
3. Build the application:
   ```sh
   cargo build --release
   ```
   This creates `target\release\usb-duplicator.exe`, which runs on its own without any other files.

## Development

These checks must pass before every commit:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The files in `tests\fixtures` contain output recorded from the Java version. The tests use them to make sure that the generated scripts stay the same.

One test opens real Command Prompt windows to check that they stay open. It only runs harmless `ECHO` commands. Run it on request, then close the windows by hand:

```sh
cargo test -- --ignored command_windows
```

| Path | Contents |
| --- | --- |
| `src\drives.rs` | Drive letter parsing and safety checks |
| `src\script.rs` | Script generation |
| `src\files.rs` | Saving and running scripts |
| `src\messages.rs` | Message box texts |
| `src\ui` | Windows, controls and dialogs |
| `build.rs` | Icon, version information and manifest |

## Changes from the Java version

- **Same drive check:** in Manual mode, no script is generated if the source drive is also a destination.
- **Clear All:** also resets the duplication method to sequential.
- **Saving:** asks before overwriting an existing file.
- **Display scaling:** text is no longer cut off at scaling levels such as 125%.

## Known limitations

- **Special characters in the source path:** scripts are saved as UTF-8, but Command Prompt usually reads batch files with an older character set. If the source path contains characters such as `Ü`, the script may not find the folder. Use a path with plain English letters, especially if you clear the USB drives first: they would be erased, but nothing would be copied.

## FAQs

***Q: Why native Windows controls?***
This application is not going to be cross-platform, and having a native look and feel is nice. It uses the Win32 controls through [WinSafe](https://github.com/rodrigocfd/winsafe).

***Q: Will this be available on macOS and Linux?***
No. The way UNIX-like operating systems handle drives is different than how Windows does it. Windows assigns drive letters, which is a lot more convenient. So this is a Windows only solution.

***Q: Why can't the app automatically detect what drives I connected?***
That's something that's currently under investigation. The problem right now is that all disks like SSDs and HDDs are included and USBs only can't be filtered out (or with great difficulty), which is obviously unwanted.
