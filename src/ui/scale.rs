//! Converts the layout, which is designed for 100% scaling, to pixels.
//!
//! Uses the scaling level of Windows, or a lower one if the main window would not fit on the
//! screen.

use std::sync::OnceLock;

use winsafe::{AdjustWindowRectEx, MulDiv, RECT, SysResult, co, gui};

/// Dots per inch at 100% scaling.
const BASE_DPI: i32 = 96;

static DPI: OnceLock<i32> = OnceLock::new();

/// Chooses the scaling level. `client` is the size of the main window's contents at 100%, and
/// `work_area` is the part of the screen that is not covered by the taskbar.
///
/// Call this before creating any controls.
///
/// # Errors
///
/// Returns an error if Windows cannot calculate the size of the window frame.
pub fn fit(client: (i32, i32), style: co::WS, work_area: RECT) -> SysResult<()> {
    // The title bar and menu always use the scaling level of Windows.
    let frame = AdjustWindowRectEx(RECT::default(), style, true, co::WS_EX::LEFT)?;
    let available = (
        work_area.right - work_area.left - (frame.right - frame.left),
        work_area.bottom - work_area.top - (frame.bottom - frame.top),
    );
    let _ = DPI.set(fitting_dpi(windows_dpi(), client, available));
    Ok(())
}

/// Returns `dpi`, or the highest lower value at which `client` fits into `available`.
pub fn fitting_dpi(dpi: i32, client: (i32, i32), available: (i32, i32)) -> i32 {
    // Integer division rounds down, so the contents never get too large.
    dpi.min(available.0 * BASE_DPI / client.0)
        .min(available.1 * BASE_DPI / client.1)
}

/// The scaling level of Windows. The app is only system DPI aware, so it never changes.
fn windows_dpi() -> i32 {
    gui::dpi_y(BASE_DPI)
}

/// The scaling level of the app.
pub fn dpi() -> i32 {
    *DPI.get_or_init(windows_dpi)
}

/// Tells whether the scaling level is lower than the one of Windows.
pub fn is_reduced() -> bool {
    dpi() < windows_dpi()
}

/// Converts a length at 100% scaling to pixels.
pub fn px(value: i32) -> i32 {
    MulDiv(value, dpi(), BASE_DPI)
}

/// Converts a width and height at 100% scaling to pixels.
pub fn size(width: i32, height: i32) -> (i32, i32) {
    (px(width), px(height))
}
