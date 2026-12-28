//! Tooltips. WinSafe has no wrapper for them, so this talks to the control directly.

use std::{ffi::c_void, ptr};

use winsafe::{AtomStr, HWND, IdMenu, POINT, SIZE, SysResult, WString, co, msg};

const TTS_ALWAYSTIP: u32 = 0x01;
const TTS_NOPREFIX: u32 = 0x02;
const TTF_IDISHWND: u32 = 0x01;
const TTF_SUBCLASS: u32 = 0x10;
const TTM_SETMAXTIPWIDTH: u32 = 0x0418;
const TTM_ADDTOOLW: u32 = 0x0432;

/// `TTTOOLINFOW`
#[repr(C)]
struct ToolInfo {
    size: u32,
    flags: u32,
    window: *mut c_void,
    id: usize,
    rect: [i32; 4],
    instance: *mut c_void,
    text: *const u16,
    param: isize,
    reserved: *mut c_void,
}

/// Shows a tooltip when the mouse rests on a control of `owner`.
pub(super) fn add(owner: &HWND, tips: &[(&HWND, &str)]) -> SysResult<()> {
    // SAFETY: a plain tooltip window without creation data. Windows destroys it with its owner.
    let tooltip = unsafe {
        HWND::CreateWindowEx(
            co::WS_EX::TOPMOST,
            AtomStr::from_str("tooltips_class32"),
            None,
            co::WS::POPUP | co::WS::from_raw(TTS_ALWAYSTIP | TTS_NOPREFIX),
            POINT::default(),
            SIZE::default(),
            Some(owner),
            IdMenu::None,
            &owner.hinstance(),
            None,
        )?
    };
    // SAFETY: the message has no pointers.
    unsafe {
        // Line breaks only work when a maximum width is set.
        tooltip.SendMessage(msg::Wm {
            msg_id: co::WM::from_raw(TTM_SETMAXTIPWIDTH),
            wparam: 0,
            lparam: 0x7fff,
        });
    }

    for (control, text) in tips {
        let text = WString::from_str(*text);
        let info = ToolInfo {
            size: u32::try_from(size_of::<ToolInfo>()).expect("the struct is small"),
            flags: TTF_IDISHWND | TTF_SUBCLASS,
            window: owner.ptr(),
            id: control.ptr() as usize,
            rect: [0; 4],
            instance: ptr::null_mut(),
            text: text.as_ptr(),
            param: 0,
            reserved: ptr::null_mut(),
        };
        // SAFETY: `info` is a valid `TTTOOLINFOW`. It and `text` outlive the call, and the control
        // copies both.
        unsafe {
            tooltip.SendMessage(msg::Wm {
                msg_id: co::WM::from_raw(TTM_ADDTOOLW),
                wparam: 0,
                lparam: &raw const info as isize,
            });
        }
    }
    Ok(())
}
