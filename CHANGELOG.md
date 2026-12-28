# Changelog

Notable changes to USB Duplicator, newest version first. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## Unreleased

### Changed

- **Run Instantly** saves every script as a new file in `batch-runs`, such as `2026-12-23_18-05-09.bat`, instead of replacing `latestrun.bat`.
- Saving or running a script checks once more that the source is not on a destination drive, in case drive letters changed after **Apply**.

### Fixed

- Spelling mistakes in messages and labels.
- A destination drive is also rejected if the source is a share on it that is addressed by the computer's own network address, such as `\\192.168.1.20\E$\Media`. Before, clearing the drive could have erased the source.
- Using **Run Instantly** while an earlier script is still running no longer changes that script. Before, it could skip drives that it had already cleared, and continue with commands of the new script.
- The application starts on computers without the Microsoft Visual C++ Redistributable, such as a fresh installation of Windows. Before, it could fail with an error that `VCRUNTIME140.dll` was not found.
- **Run Instantly** now launches Windows' own `cmd.exe` by full path and prevents Command Prompt from running a planted `robocopy` or `cmd` file in the application folder.
- Destination drives that alias the source through local network shares (such as `\\localhost\E$\Media`), `SUBST` drives, mapped network drives, or NTFS junctions are now rejected so the source cannot be erased.
- The source file can no longer be overwritten by a batch number file with the same name and a dot at the end, such as `song.mp3.`.

## 2.0.0-beta.1 - 2026-12-24

First beta of the complete rewrite in Rust. The changes are compared to the Java version.

### Added

- The source can be a whole drive or a single file, not only a folder.
- Each start of the application creates a log file in `logs`.
- The About window and the log show the commit that the application was built from.

### Changed

- **Existing data is kept:** unless you choose to clear the USB drives, scripts no longer delete files that are not in the source. Files with the same name are still overwritten.
- Java is no longer needed. The application is a single `.exe` for Windows 10 and 11 (64-bit).
- The application is now called USB Duplicator instead of USB Media Auto Duplicator.
- Scripts only change when you click **Apply**. What the preview shows is exactly what is saved or run.
- **Run Instantly** saves its script in `batch-runs` instead of `batchRuns`, next to the application. It uses `%TEMP%\USB Duplicator` if that folder cannot be used.
- Saving a script asks before overwriting an existing file.

### Fixed

- Scripts stop before deleting anything if the source does not exist.
- No script is generated in Manual mode if the source drive is also a destination. With clearing enabled, running it would have deleted the source files.
- Clearing a USB drive clears the whole drive, not only its current folder.
- Source paths can contain percent signs and characters such as `Ü`.
- **Clear All** also resets the duplication method to sequential.
- Text is no longer cut off at display scaling levels such as 125%, and the window fits on small screens.

## 1.1.0

Last release of the Java version.
