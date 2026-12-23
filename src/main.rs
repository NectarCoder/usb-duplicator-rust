//! USB Media Auto Duplicator: creates batch scripts that copy data to many USB drives.

#![windows_subsystem = "windows"]

mod drives;
mod files;
mod messages;
mod script;
mod source;
#[cfg(test)]
mod test_support;
mod ui;

use winsafe::{HWND, co, prelude::*};

fn main() {
    if let Err(error) = ui::run() {
        // Nothing sensible is left to do if even the error message cannot be shown.
        let _ = HWND::NULL.MessageBox(
            &error.to_string(),
            "USB Media Auto Duplicator",
            co::MB::ICONERROR,
        );
    }
}
