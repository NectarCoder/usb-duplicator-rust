//! Unit, property, and script-execution tests for the `usb_duplicator` library.

#![allow(
    unreachable_pub,
    reason = "helpers are shared between two test programs"
)]

#[path = "../support/test_drive.rs"]
mod test_drive;

mod drives;
mod files;
mod logging;
mod script;
mod script_random;
mod source;
mod ui;

use usb_duplicator::source::Source;

fn test_folder(path: &str) -> Source {
    Source::new(path, |_| false).unwrap()
}

fn test_file(path: &str) -> Source {
    Source::new(path, |_| true).unwrap()
}
