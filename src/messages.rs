//! Message box texts, copied unchanged from the Java version.

/// Source and destination are on the same drive.
pub const SAME_DRIVE_ERROR: &str = "ERROR: Drive letter verifier has detected that the source and destination letters are the same. \n\nEnsure that the source drive is not listed as a destination drive. \n\nPlease try again.";

/// Help for "Clear Existing USB Data".
pub const CLEAR_USB_INFO: &str = "Enabling clear USB data adds some extra statements to delete (NOT format) existing data, if any, on the destination drives. The dropbox includes options to either clear all the USBs and then start copying, or clear and copy to each USB one after another.";

/// Help for "Duplication Method".
pub const DUPLICATION_METHOD_INFO: &str = "Enabling parallel duplication lets your source media be copied to each USB simultaneously, resulting in faster duplication. Sequential duplication is slower as the source media is copied to each USB one-by-one. However, sequential duplication is recommended for increased reliability.";

/// Asked before saving when a `C:` warning is showing.
pub const C_DRIVE_EXPORT_WARNING: &str = "WARNING!: Drive letter verifier has detected that you have entered the 'C:' letter. By default, the 'C:' drive is the system disk on Windows - continuing can potentially erase your system drive! \n\nAre you ABSOLUTELY sure you want to proceed? \nClick [Cancel] to cancel or [OK] to proceed anyway:";

/// Asked before running when a `C:` warning is showing.
pub const C_DRIVE_RUN_WARNING: &str = "WARNING!: Drive letter verifier has detected that you have entered the 'C:' letter. By default, the 'C:' drive is the system disk on Windows - continuing can potentially ERASE YOUR SYSTEM DRIVE! \n\nAre you ABSOLUTELY sure you want to proceed? \nClick [Cancel] to cancel or [OK] to proceed anyway [DANGEROUS]:";

/// Asked before every run.
pub const RUN_WARNING: &str = "WARNING: You are about to run the commands from the the Preview Output pane directly in Command Prompt. It is recommended that you use the [Save to Output File] option and run seperately. Verify all your commands before running.\n\nIf the commands generated contain anything dangerous you will be warned if you continue. Click [OK] to continue or [Cancel] to cancel:";

/// The script could not be started.
pub const RUN_ERROR: &str = "ERROR: An unknown exception occured when attempting to run batch process in command prompt. Please check the error log in the error_logs folder.";

/// No source path was entered.
pub const SOURCE_EMPTY_ERROR: &str =
    "ERROR: Please enter a source file or folder path to be copied.";

/// Shown next to the checkboxes and lists when `C:` is selected.
pub const C_DRIVE_SELECTED: &str = "WARNING: You have selected the 'C:' letter. By default, the 'C:' drive is the system disk on Windows - continuing can potentially erase your system drive!";
