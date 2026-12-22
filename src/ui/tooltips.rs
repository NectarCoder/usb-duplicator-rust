//! Tooltips. WinSafe has no wrapper for them, so this talks to the control directly.

use std::{ffi::c_void, mem, ptr};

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
pub fn add(owner: &HWND, tips: &[(&HWND, &str)]) -> SysResult<()> {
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
    // Line breaks only work when a maximum width is set.
    send(&tooltip, TTM_SETMAXTIPWIDTH, 0x7fff);

    for (control, text) in tips {
        let text = WString::from_str(*text);
        let info = ToolInfo {
            size: u32::try_from(mem::size_of::<ToolInfo>()).expect("the struct is small"),
            flags: TTF_IDISHWND | TTF_SUBCLASS,
            window: owner.ptr(),
            id: control.ptr() as usize,
            rect: [0; 4],
            instance: ptr::null_mut(),
            text: text.as_ptr(),
            param: 0,
            reserved: ptr::null_mut(),
        };
        // `info` and `text` outlive the call, and the control copies both.
        send(&tooltip, TTM_ADDTOOLW, &raw const info as isize);
    }
    Ok(())
}

fn send(tooltip: &HWND, message: u32, lparam: isize) {
    // SAFETY: `add` only passes messages whose parameters match the tooltip documentation.
    unsafe {
        tooltip.SendMessage(msg::Wm {
            msg_id: co::WM::from_raw(message),
            wparam: 0,
            lparam,
        });
    }
}
