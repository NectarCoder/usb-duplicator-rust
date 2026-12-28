//! The Win32 user interface.

mod dialogs;
mod file_dialogs;
pub mod images;
mod layout;
mod main_window;
mod menu;
mod panes;
pub mod scale;
pub mod text;
mod theme;
mod tooltips;

use winsafe::{AnyResult, CoInitializeEx, co};

/// Shows the main window and returns when it is closed.
///
/// # Errors
///
/// Returns an error if the window cannot be created. Errors of later actions are shown to the user.
pub fn run() -> AnyResult<()> {
    // The file dialogs are COM objects.
    let _com = CoInitializeEx(co::COINIT::APARTMENTTHREADED | co::COINIT::DISABLE_OLE1DDE)?;
    main_window::MainWindow::new()?.run()
}
