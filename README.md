# USB Duplicator

A native Windows application, written in Rust. A port of the original Java version, with many bug fixes and improvements. Java is no longer required to run this application.

The purpose of this application is to easily create batch scripts that copy data to many USB devices for distribution. In general, it is tedious to go in each time and edit a batch script to change the path and destination drives without any error checking. All of the formatting, error checking, and safety measures are taken care of - the user simply has to provide details in an easy to use GUI. No learning curve needed.

> [!CAUTION]
> If you choose to clear the USB drives, the generated script deletes everything on them. Otherwise, it still overwrites files that have the same name as a source file. Always check the drive letters in the preview before running a script.

## System Requirements

Windows 10 or 11 (64-bit)

## Usage

1. Select the source: a folder, a whole drive, or a single file.
2. Choose the destination drive letters with the checkboxes, the list, or by typing them.
3. Choose whether to clear the USB drives first, and whether to copy to them one by one (sequential) or all at once (parallel).
4. Click **Apply** and check the script in the preview. Later changes on the left only take effect when you click **Apply** again.
5. Save the script to a file, or run it right away in Command Prompt.

Command Prompt windows stay open when the copying is done, so that you can read the results. With parallel duplication, each drive gets its own window in addition to the main one.

**Run Instantly** saves the script as `batch-runs\latestrun.bat` in the folder that contains the application. `%TEMP%\USB Duplicator` is used instead if that folder is write-protected, on a network path, or on one of the destination drives.

### Logs

Each time the application starts, it creates a log in `logs` in the folder that contains the application, or in `%TEMP%\USB Duplicator` if that folder is write-protected or on a network path. The newest 150 logs are kept.

- **File names** are the local start time, such as `2026-12-23 18-05-09.log`.
- **Normal entries and errors** are in the same file, marked `DEBUG`, `INFO`, `WARN` or `ERROR`. To find problems, search for `ERROR`.
- **Copying** is not logged. Its results are shown in the Command Prompt windows.

## Build

1. Install Rust and the Visual Studio Build Tools (MSVC and the Windows SDK):
   ```sh
   winget install --id Rustlang.Rustup --source winget --exact --accept-source-agreements --accept-package-agreements
   winget install --id Microsoft.VisualStudio.BuildTools --source winget --exact --force --accept-source-agreements --accept-package-agreements --override "--passive --wait --norestart --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --add Microsoft.VisualStudio.Component.Windows11SDK.28000"
   ```
2. Open a new terminal, so that it finds `cargo`.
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

`tests\fixtures` contains output recorded from the Java version. The tests use it to make sure that manually entered drive letters are read the same way.

Some tests run generated scripts in Command Prompt, on temporary drive letters that point to temporary folders. The commands that clear drives are replaced, so no drive is ever cleared. Run them on request:

```sh
cargo test -- --ignored script_runs
```

Another test opens real Command Prompt windows to check that they stay open. It only runs harmless `ECHO` commands. Run it on request, then close the windows by hand:

```sh
cargo test -- --ignored command_windows
```

| Path | Contents |
| --- | --- |
| `src\drives.rs` | Drive letter parsing and safety checks |
| `src\source.rs` | Source path checks |
| `src\script.rs` | Script generation |
| `src\files.rs` | Saving and running scripts |
| `src\logging.rs` | Log files |
| `src\messages.rs` | Message box texts |
| `src\ui` | Windows, controls and dialogs |
| `build.rs` | Icon, version information and manifest |
| `.github\workflows` | Automatic checks and releases |

## FAQs

***Q: Why native Windows controls?***
This application is not going to be cross-platform, and having a native look and feel is nice. It uses the Win32 controls through [WinSafe](https://github.com/rodrigocfd/winsafe).

***Q: Will this be available on macOS and Linux?***
No. The way UNIX-like operating systems handle drives is different than how Windows does it. Windows assigns drive letters, which is a lot more convenient. So this is a Windows only solution.

***Q: Why can't the app automatically detect what drives I connected?***
That's something that's currently under investigation. The problem right now is that all disks like SSDs and HDDs are included and USBs only can't be filtered out (or with great difficulty), which is obviously unwanted.
