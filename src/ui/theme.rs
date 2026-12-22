//! Fonts, colours and window placement.

use winsafe::{
    COLORREF, HBRUSH, HDC, HFONT, HWND, HwndPlace, POINT, RECT, SIZE, SysResult, co,
    guard::DeleteObjectGuard, gui, msg,
};

/// Icon resource IDs, assigned in `build.rs`.
pub const APP_ICON_ID: u16 = 1;
pub const INFO_ICON_ID: u16 = 2;

pub const RED: COLORREF = COLORREF::from_rgb(255, 0, 0);
pub const GREEN: COLORREF = COLORREF::from_rgb(0, 255, 0);
pub const BLUE: COLORREF = COLORREF::from_rgb(0, 0, 255);
pub const BLACK: COLORREF = COLORREF::from_rgb(0, 0, 0);
pub const WHITE: COLORREF = COLORREF::from_rgb(255, 255, 255);

/// Creates a font. The size is in points.
pub fn font(face: &str, points: i32, weight: co::FW) -> SysResult<DeleteObjectGuard<HFONT>> {
    let pixels_per_inch = gui::dpi_y(96);
    HFONT::CreateFont(
        SIZE::with(0, -(points * pixels_per_inch / 72)),
        0,
        0,
        weight,
        false,
        false,
        false,
        co::CHARSET::DEFAULT,
        co::OUT_PRECIS::DEFAULT,
        co::CLIP::DEFAULT_PRECIS,
        co::QUALITY::CLEARTYPE,
        co::PITCH::DEFAULT,
        face,
    )
}

/// Applies `font`, which must live at least as long as the control.
pub fn set_font(control: &HWND, font: &HFONT) {
    // SAFETY: the callers keep the font alive for the lifetime of the window.
    unsafe {
        control.SendMessage(msg::WmSetFont {
            hfont: font.raw_copy(),
            redraw: true,
        });
    }
}

/// Sets the text and background colours of a control that is about to be painted.
pub fn paint_with(hdc: &HDC, text: COLORREF, background: COLORREF) -> SysResult<HBRUSH> {
    hdc.SetTextColor(text)?;
    hdc.SetBkColor(background)?;
    HBRUSH::GetStockObject(if background == BLACK {
        co::STOCK_BRUSH::BLACK
    } else {
        co::STOCK_BRUSH::WHITE
    })
}

/// Gives a window its outer size, including title bar and borders, and centres it on `area`.
pub fn place_centered(window: &HWND, (width, height): (i32, i32), area: RECT) -> SysResult<()> {
    let (width, height) = gui::dpi(width, height);
    window.SetWindowPos(
        HwndPlace::None,
        POINT::with(
            area.left + (area.right - area.left - width) / 2,
            area.top + (area.bottom - area.top - height) / 2,
        ),
        SIZE::with(width, height),
        co::SWP::NOZORDER | co::SWP::NOACTIVATE,
    )
}
