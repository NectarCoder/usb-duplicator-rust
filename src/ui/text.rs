//! Reading the text of a control.

use winsafe::{HWND, SetLastError, SysResult, co};

/// Returns the text of a control.
///
/// Use this instead of WinSafe's `text()` and `GetWindowText()`. For an empty control, those return
/// whatever error an earlier, unrelated Windows call left behind.
///
/// # Errors
///
/// Returns an error if the text cannot be read, for example because the control no longer exists.
pub fn read(control: &HWND) -> SysResult<String> {
    SetLastError(co::ERROR::SUCCESS);
    control.GetWindowText()
}
