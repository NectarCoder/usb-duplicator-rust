//! Fonts, colours and window placement.

use winsafe::{
    COLORREF, HBRUSH, HDC, HFONT, HWND, HwndPlace, POINT, RECT, SIZE, SysResult, co,
    guard::DeleteObjectGuard, msg,
};

use super::scale;

/// Icon resource IDs, assigned in `build.rs`.
pub(super) const APP_ICON_ID: u16 = 1;
pub(super) const INFO_ICON_ID: u16 = 2;

pub(super) const RED: COLORREF = COLORREF::from_rgb(255, 0, 0);
pub(super) const GREEN: COLORREF = COLORREF::from_rgb(0, 255, 0);
pub(super) const BLUE: COLORREF = COLORREF::from_rgb(0, 0, 255);
pub(super) const BLACK: COLORREF = COLORREF::from_rgb(0, 0, 0);
pub(super) const WHITE: COLORREF = COLORREF::from_rgb(255, 255, 255);

/// Creates a font. The size is in points.
pub(super) fn font(face: &str, points: i32, weight: co::FW) -> SysResult<DeleteObjectGuard<HFONT>> {
    HFONT::CreateFont(
        SIZE::with(0, -(points * scale::dpi() / 72)),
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

/// Font for ordinary controls if the default one is too large, see [`scale`].
pub(super) fn reduced_font() -> SysResult<Option<DeleteObjectGuard<HFONT>>> {
    scale::is_reduced()
        .then(|| font("Segoe UI", 9, co::FW::NORMAL))
        .transpose()
}

/// Applies `font` to all controls in `window`. It must live at least as long as the window.
pub(super) fn set_all_fonts(window: &HWND, font: &HFONT) {
    window.EnumChildWindows(|control| {
        set_font(&control, font);
        true
    });
}

/// Applies `font`, which must live at least as long as the control.
pub(super) fn set_font(control: &HWND, font: &HFONT) {
    // SAFETY: the callers keep the font alive for the lifetime of the window.
    unsafe {
        control.SendMessage(msg::WmSetFont {
            hfont: font.raw_copy(),
            redraw: true,
        });
    }
}

/// Sets the text and background colours of a control that is about to be painted.
pub(super) fn paint_with(hdc: &HDC, text: COLORREF, background: COLORREF) -> SysResult<HBRUSH> {
    hdc.SetTextColor(text)?;
    hdc.SetBkColor(background)?;
    HBRUSH::GetStockObject(if background == BLACK {
        co::STOCK_BRUSH::BLACK
    } else {
        co::STOCK_BRUSH::WHITE
    })
}

/// Resizes a window so that its contents have the size `client`, and centres it on `area`.
pub(super) fn place_centered(window: &HWND, client: (i32, i32), area: RECT) -> SysResult<()> {
    let outer = window.GetWindowRect()?;
    let inner = window.GetClientRect()?;
    let (width, height) = scale::size(client.0, client.1);
    let width = width + (outer.right - outer.left) - inner.right;
    let height = height + (outer.bottom - outer.top) - inner.bottom;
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
