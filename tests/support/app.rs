//! Starts the real application and uses it like a person would, through window messages.
//!
//! Nothing here can confirm a question about running a script or about the `C:` drive, so a test
//! can never change a real drive.

use std::{
    fs,
    path::Path,
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};

use winsafe::{EnumWindows, HWND, WString, co, msg, prelude::*};

/// Long enough for a busy computer. Tests only wait this long if something is wrong.
const TIMEOUT: Duration = Duration::from_secs(60);

/// Questions that tests must never answer with "OK".
const DANGEROUS: [&str; 2] = ["Instant CMD Run", "C: Drive Detected!"];

/// Entries of the menu bar, with the IDs from `src/ui/menu.rs`.
#[derive(Clone, Copy)]
pub enum Menu {
    Exit = 101,
    Wiki = 102,
    About = 103,
}

/// Waits until `find` returns something.
fn wait_for<T>(what: &str, find: impl Fn() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(found) = find() {
            return found;
        }
        assert!(start.elapsed() < TIMEOUT, "timed out: {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

/// Sends a message and waits until it was handled.
fn send(window: &HWND, message: co::WM, wparam: usize, lparam: isize) -> isize {
    let timeout = u32::try_from(TIMEOUT.as_millis()).unwrap();
    // SAFETY: callers only pass pointers that match the message and outlive the call.
    unsafe {
        window.SendMessageTimeout(
            msg::Wm::new(message, wparam, lparam),
            co::SMTO::NORMAL,
            timeout,
        )
    }
    .expect("the application answers")
}

/// Sends a message without waiting, because it may open a window that has to be closed first.
fn post(window: &HWND, message: co::WM, wparam: usize) {
    // SAFETY: the message has no pointers.
    unsafe { window.PostMessage(msg::Wm::new(message, wparam, 0)) }.unwrap();
}

/// A button, text box or other control.
pub struct Control(HWND);

impl Control {
    pub fn text(&self) -> String {
        let length = usize::try_from(send(&self.0, co::WM::GETTEXTLENGTH, 0, 0)).unwrap();
        let mut buffer = vec![0_u16; length + 1];
        let pointer = buffer.as_mut_ptr() as isize;
        let copied = send(&self.0, co::WM::GETTEXT, buffer.len(), pointer);
        String::from_utf16(&buffer[..usize::try_from(copied).unwrap()]).unwrap()
    }

    /// Replaces the text of a text box.
    pub fn set_text(&self, text: &str) {
        let text = WString::from_str(text);
        send(&self.0, co::WM::SETTEXT, 0, text.as_ptr() as isize);
    }

    /// Replaces the text of a text box one character at a time, like a keyboard does.
    fn type_text(&self, text: &str) {
        send(&self.0, co::EM::SETSEL.into(), 0, -1); // everything
        for unit in text.encode_utf16() {
            send(&self.0, co::WM::CHAR, unit.into(), 1);
        }
    }

    /// Clicks a button and waits until the application has reacted. Use [`App::click_opens`] if the
    /// click opens another window.
    pub fn click(&self) {
        send(&self.0, co::BM::CLICK.into(), 0, 0);
    }

    pub fn is_checked(&self) -> bool {
        send(&self.0, co::BM::GETCHECK.into(), 0, 0) == 1
    }

    pub fn is_enabled(&self) -> bool {
        self.0.IsWindowEnabled()
    }

    /// Selects one more item of a list, or removes the selection from it.
    pub fn select_item(&self, index: isize, select: bool) {
        let result = send(&self.0, co::LB::SETSEL.into(), select.into(), index);
        assert!(result >= 0, "the list has no item {index}");
    }

    /// Chooses an item of a drop-down list, including the notification that a person would cause.
    pub fn choose(&self, index: usize) {
        send(&self.0, co::CB::SETCURSEL.into(), index, 0);
        let id = usize::from(self.0.GetDlgCtrlID().unwrap());
        let code = usize::from(co::CBN::SELCHANGE.raw());
        let parent = self.0.GetParent().unwrap();
        send(
            &parent,
            co::WM::COMMAND,
            id | code << 16,
            self.0.ptr() as isize,
        );
    }

    fn has_class(&self, class: &str) -> bool {
        self.0
            .GetClassName()
            .is_ok_and(|name| name.eq_ignore_ascii_case(class))
    }
}

/// All controls of a window, in the order in which they were created.
fn controls(window: &HWND) -> Vec<Control> {
    let mut found = Vec::new();
    window.EnumChildWindows(|control| {
        found.push(Control(control));
        true
    });
    found
}

/// A message box or another window that blocks the main window.
pub struct Dialog(HWND);

impl Dialog {
    /// All texts in the window.
    pub fn text(&self) -> String {
        let texts: Vec<_> = controls(&self.0).iter().map(Control::text).collect();
        texts.join("\n")
    }

    pub fn ok(self) {
        let title = self.0.GetWindowText().unwrap();
        assert!(
            !DANGEROUS.contains(&title.as_str()),
            "tests never confirm this"
        );
        // Not always `DLGID::OK`: if it is the only button of a message box, it has another ID.
        let button = controls(&self.0)
            .into_iter()
            .find(|control| control.has_class("Button") && control.text() == "OK")
            .expect("the window has an OK button");
        self.close_with(button.0.GetDlgCtrlID().unwrap(), "");
    }

    pub fn cancel(self) {
        self.close_with(co::DLGID::CANCEL.raw(), "");
    }

    /// Enters a path in a "Browse" or "Save as" dialog and confirms it. Returns a description of
    /// the text boxes, which helps to find out why a dialog used another path.
    ///
    /// `default_name` is the start of the file name that the dialog suggests, if it does.
    fn choose_path(self, path: &Path, default_name: Option<&str>) -> String {
        let path = path.to_str().unwrap();
        // The dialog is already visible while Windows still builds it.
        self.wait_until_settled();
        let what = format!("the path is entered in one of\n{}", self.text_boxes());
        wait_for(&what, || {
            let file_name = self.file_name(path, default_name)?;
            if file_name.text() == path {
                return Some(());
            }
            if default_name.is_some() {
                // On Windows Server, the dialog shows a path from `set_text`, but still saves to
                // the default name. Type it and leave the text box, like a person would.
                file_name.type_text(path);
                self.focus_ok();
            } else {
                file_name.set_text(path);
            }
            self.wait_until_settled(); // the path has to stay there
            None
        });
        let text_boxes = self.text_boxes();
        self.close_with(co::DLGID::OK.raw(), &text_boxes);
        text_boxes
    }

    /// The text box for the file name in a "Browse" or "Save as" dialog. It contains the default
    /// name or the path that was already entered.
    fn file_name(&self, path: &str, default_name: Option<&str>) -> Option<Control> {
        const FILE_NAME_IDS: [u16; 2] = [1148, 1001]; // in "Browse" and in "Save as"
        controls(&self.0).into_iter().find(|control| {
            control.has_class("Edit")
                && control.0.IsWindowVisible()
                && control.0.IsWindowEnabled()
                && control
                    .0
                    .GetDlgCtrlID()
                    .is_ok_and(|id| FILE_NAME_IDS.contains(&id))
                && control
                    .0
                    .GetParent()
                    .is_ok_and(|parent| Control(parent).has_class("ComboBox"))
                // The text box of any combo box can have the ID 1001, such as the address bar.
                && default_name.is_none_or(|name| {
                    let text = control.text();
                    text == path || text.starts_with(name)
                })
        })
    }

    /// Moves the keyboard focus to the "Open" or "Save" button.
    fn focus_ok(&self) {
        let button = controls(&self.0)
            .into_iter()
            .find(|control| {
                control.has_class("Button") && control.0.GetDlgCtrlID() == Ok(co::DLGID::OK.raw())
            })
            .expect("the dialog has a button to confirm it");
        send(&self.0, co::WM::NEXTDLGCTL, button.0.ptr() as usize, 1);
    }

    /// Describes all text boxes, one per line.
    fn text_boxes(&self) -> String {
        controls(&self.0)
            .iter()
            .filter(|control| control.has_class("Edit"))
            .map(|control| {
                format!(
                    "  ID {:?}, visible: {}, text: {:?}\n",
                    control.0.GetDlgCtrlID(),
                    control.0.IsWindowVisible(),
                    control.text()
                )
            })
            .collect()
    }

    /// Waits until no control was added, removed, shown, hidden, enabled or disabled for half a
    /// second.
    fn wait_until_settled(&self) {
        let state = || -> Vec<_> {
            controls(&self.0)
                .iter()
                .map(|Control(window)| {
                    (
                        window.ptr() as usize,
                        window.IsWindowVisible(),
                        window.IsWindowEnabled(),
                    )
                })
                .collect()
        };
        wait_for("the dialog stops changing", || {
            let before = state();
            let settled = (0..50).all(|_| {
                thread::sleep(Duration::from_millis(10));
                state() == before
            });
            settled.then_some(())
        });
    }

    /// Closes the window with a button. `details` are shown if it stays open.
    fn close_with(self, button: u16, details: &str) {
        let title = self.0.GetWindowText().unwrap_or_default();
        let what = format!("the window {title:?} closes\n{details}");
        post(&self.0, co::WM::COMMAND, usize::from(button));
        wait_for(&what, || (!self.0.IsWindow()).then_some(()));
    }
}

/// The running application. It is started from a temporary folder, so that every test has its own
/// log.
pub struct App {
    process: Child,
    window: HWND,
    folder: tempfile::TempDir,
}

impl App {
    pub fn start() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let exe = folder.path().join("usb-duplicator.exe");
        let built = env!("CARGO_BIN_EXE_usb-duplicator");
        // A link starts faster, because virus scanners check every new copy. It only works on the
        // same drive.
        if fs::hard_link(built, &exe).is_err() {
            fs::copy(built, &exe).unwrap();
        }
        let process = Command::new(exe).spawn().unwrap();
        let mut app = Self {
            process,
            window: HWND::NULL,
            folder,
        };
        app.window = app.wait_for_window("USB Duplicator v");
        app
    }

    /// Waits for a visible window with a title that starts with `title`.
    fn wait_for_window(&self, title: &str) -> HWND {
        wait_for(title, || {
            let mut found = None;
            let _ = EnumWindows(|window| {
                let (_, process) = window.GetWindowThreadProcessId();
                if process == self.process.id()
                    && window.IsWindowVisible()
                    && window
                        .GetWindowText()
                        .is_ok_and(|text| text.starts_with(title))
                {
                    found = Some(window);
                }
                true
            });
            found
        })
    }

    /// The visible controls of a class, such as `Edit`.
    pub fn visible(&self, class: &str) -> Vec<Control> {
        controls(&self.window)
            .into_iter()
            .filter(|control| control.has_class(class) && control.0.IsWindowVisible())
            .collect()
    }

    /// The visible button, checkbox or radio button with this text.
    pub fn button(&self, text: &str) -> Control {
        self.visible("Button")
            .into_iter()
            .find(|button| button.text() == text)
            .unwrap_or_else(|| panic!("there is no visible button {text:?}"))
    }

    /// The text box that follows a label.
    pub fn text_box(&self, label: &str) -> Control {
        controls(&self.window)
            .into_iter()
            .skip_while(|control| !control.text().starts_with(label))
            .find(|control| control.has_class("Edit"))
            .unwrap_or_else(|| panic!("there is no text box after {label:?}"))
    }

    /// The buttons that show help, from top to bottom.
    pub fn help_buttons(&self) -> Vec<Control> {
        let mut buttons = self.visible("Button");
        buttons.retain(|button| button.text() == "?");
        buttons
    }

    /// The checkbox that adds a batch number. Its text is a separate label.
    pub fn batch_number_check_box(&self) -> Control {
        self.button("")
    }

    /// The script in the preview.
    pub fn preview(&self) -> String {
        let preview = controls(&self.window)
            .into_iter()
            .take_while(|control| control.text() != "Clear Screen")
            .filter(|control| control.has_class("Edit"))
            .last();
        preview.unwrap().text()
    }

    /// The red warning next to the destination drives, or an empty string.
    pub fn warning(&self) -> String {
        let texts = self.visible("Edit").into_iter().map(|edit| edit.text());
        texts
            .into_iter()
            .find(|text| text.starts_with("WARNING"))
            .unwrap_or_default()
    }

    /// Checks that no question or dialog is open.
    pub fn assert_nothing_else_is_open(&self) {
        thread::sleep(Duration::from_millis(500)); // a window that is just opening would be missed
        let mut windows = 0;
        let _ = EnumWindows(|window| {
            let (_, process) = window.GetWindowThreadProcessId();
            windows += i32::from(process == self.process.id() && window.IsWindowVisible());
            true
        });
        assert_eq!(windows, 1);
    }

    /// The folder that contains the application.
    pub fn folder(&self) -> &Path {
        self.folder.path()
    }

    pub fn click(&self, button: &str) {
        self.button(button).click();
    }

    /// Clicks a button and returns the window that it opens.
    pub fn click_opens(&self, button: &str, title: &str) -> Dialog {
        self.opens(&self.button(button), title)
    }

    pub fn opens(&self, button: &Control, title: &str) -> Dialog {
        post(&button.0, co::BM::CLICK.into(), 0);
        Dialog(self.wait_for_window(title))
    }

    /// Selects a file with "Browse File..." and returns the source path that was entered.
    pub fn browse_file(&self, path: &Path, source: &Control) -> String {
        self.click_opens("Browse File...", "Get File Path")
            .choose_path(path, None);
        wait_for("the source is entered", || {
            Some(source.text()).filter(|text| !text.is_empty())
        })
    }

    /// Saves the script and returns the contents of the file. Call this only once per test.
    pub fn save(&self, path: &Path) -> String {
        let text_boxes = self
            .click_opens("Save Output to File...", "Save as...")
            .choose_path(path, Some("Duplication File"));
        // The dialog closes before the file is written.
        wait_for("the script is saved", || {
            self.log().contains("script saved").then_some(())
        });
        fs::read_to_string(path).unwrap_or_else(|error| {
            panic!(
                "could not read {}: {error}\ntext boxes:\n{text_boxes}log:\n{}",
                path.display(),
                self.log()
            )
        })
    }

    pub fn choose_menu(&self, entry: Menu) {
        post(&self.window, co::WM::COMMAND, entry as usize);
    }

    pub fn menu_opens(&self, entry: Menu, title: &str) -> Dialog {
        self.choose_menu(entry);
        Dialog(self.wait_for_window(title))
    }

    /// Closes the application and checks that nothing went wrong while it was running.
    pub fn close(self) {
        post(&self.window, co::WM::CLOSE, 0);
        self.wait_until_closed();
    }

    pub fn wait_until_closed(mut self) {
        let start = Instant::now();
        let status = loop {
            if let Some(status) = self.process.try_wait().unwrap() {
                break status;
            }
            assert!(
                start.elapsed() < TIMEOUT,
                "timed out: the application closes"
            );
            thread::sleep(Duration::from_millis(10));
        };
        assert!(status.success(), "{status}");
        let log = self.log();
        assert!(log.contains("app closed"), "{log}");
        assert!(!log.contains(" ERROR "), "{log}");
    }

    fn log(&self) -> String {
        let logs = fs::read_dir(self.folder.path().join("logs")).unwrap();
        logs.map(|log| fs::read_to_string(log.unwrap().path()).unwrap())
            .collect()
    }
}

impl Drop for App {
    /// Only has an effect if a test failed before it closed the application.
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}
