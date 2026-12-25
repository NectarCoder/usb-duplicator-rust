//! USB Duplicator: creates batch scripts that copy data to many USB drives.

#![windows_subsystem = "windows"]

mod drives;
mod files;
mod logging;
mod messages;
mod script;
mod source;
#[cfg(test)]
#[path = "../tests/support/test_drive.rs"]
mod test_drive;
#[cfg(test)]
mod test_support;
mod ui;

use winsafe::{HWND, co, prelude::*};

fn main() {
    // The app is still useful without a log.
    let _ = logging::start();
    tracing::info!(version = env!("FULL_VERSION"), "app started");
    if let Err(error) = ui::run() {
        tracing::error!(%error, "app stopped");
        // Nothing sensible is left to do if even the error message cannot be shown.
        let _ = HWND::NULL.MessageBox(&error.to_string(), "USB Duplicator", co::MB::ICONERROR);
    } else {
        tracing::info!("app closed");
    }
}
