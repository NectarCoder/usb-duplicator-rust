//! Reading the text of a control.

use winsafe::{HWND, SetLastError, SysResult, co};

/// Returns the text of a control.
///
/// Use this instead of WinSafe's `text()` and `GetWindowText()`. For an empty control, those return
/// whatever error an earlier, unrelated Windows call left behind.
pub fn read(control: &HWND) -> SysResult<String> {
    SetLastError(co::ERROR::SUCCESS);
    control.GetWindowText()
}

#[cfg(test)]
mod tests {
    use winsafe::{AtomStr, HINSTANCE, IdMenu, POINT, SIZE};

    use super::*;

    #[test]
    fn empty_text_is_not_an_error_after_an_unrelated_failure() {
        // SAFETY: "EDIT" is a system class, and no creation data is passed.
        let control = unsafe {
            HWND::CreateWindowEx(
                co::WS_EX::default(),
                AtomStr::from_str("EDIT"),
                None,
                co::WS::default(),
                POINT::with(0, 0),
                SIZE::with(10, 10),
                None,
                IdMenu::None,
                &HINSTANCE::GetModuleHandle(None).unwrap(),
                None,
            )
        }
        .unwrap();
        SetLastError(co::ERROR::INVALID_WINDOW_HANDLE);
        assert_eq!(read(&control).unwrap(), "");
        control.SetWindowText("D:\\My Media").unwrap();
        assert_eq!(read(&control).unwrap(), "D:\\My Media");
        control.DestroyWindow().unwrap();
    }
}
