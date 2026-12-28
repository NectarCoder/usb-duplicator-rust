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

Each time you use **Run Instantly**, it saves the script as a new file in `batch-runs` in the folder that contains the application, named after the local time, such as `2026-12-23_18-05-09.bat`. `%TEMP%\USB Duplicator` is used instead if that folder is write-protected, on a network path, or on one of the destination drives. These files are kept. You can delete them once their windows are closed.

### Logs

Each time the application starts, it creates a log in `logs` in the folder that contains the application, or in `%TEMP%\USB Duplicator` if that folder is write-protected or on a network path. The newest 150 logs are kept.

- **File names** are the local start time, such as `2026-12-23 18-05-09.log`.
- **Normal entries and errors** are in the same file, marked `DEBUG`, `INFO`, `WARN` or `ERROR`. To find problems, search for `ERROR`.
- **Copying** is _not_ logged. Its results are shown in the Command Prompt windows.

## Development

See the [Development Guide](DEVELOPMENT.md) for build instructions, running tests and coverage, debugging, security scans, and the project layout. For versioning and releases, see [RELEASING.md](RELEASING.md).

## FAQs

***Q: Why native Windows controls?***
This application is not going to be cross-platform, and having a native look and feel is nice. It uses the Win32 controls through [WinSafe](https://github.com/rodrigocfd/winsafe).

***Q: Will this be available on macOS and Linux?***
No. The way UNIX-like operating systems handle drives is different than how Windows does it. Windows assigns drive letters, which is a lot more convenient. So this is a Windows only solution.

***Q: Why can't the app automatically detect what drives I connected?***
That's something that's currently under investigation. The problem right now is that all disks like SSDs and HDDs are included and USBs only can't be filtered out (or with great difficulty), which is obviously unwanted.
