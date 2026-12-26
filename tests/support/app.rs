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
        self.close_with(button.0.GetDlgCtrlID().unwrap());
    }

    pub fn cancel(self) {
        self.close_with(co::DLGID::CANCEL.raw());
    }

    /// Enters a path in a "Browse" or "Save as" dialog and confirms it.
    ///
    /// When `has_default_name` is true, waits until the dialog has filled in its default file name
    /// before replacing it.
    fn choose_path(self, path: &Path, has_default_name: bool) {
        let path = path.to_str().unwrap();
        wait_for("the path is entered", || {
            // The dialog is already visible while Windows still builds it. A path that is entered
            // too early can be replaced by the default name, so it also has to stay there.
            self.wait_until_settled();
            let file_name = self.file_name()?;
            let text = file_name.text();
            if text == path {
                return Some(());
            }
            if !has_default_name || !text.is_empty() {
                file_name.set_text(path);
            }
            None
        });
        self.close_with(co::DLGID::OK.raw());
    }

    /// The text box for the file name in a "Browse" or "Save as" dialog.
    fn file_name(&self) -> Option<Control> {
        const FILE_NAME_IDS: [u16; 2] = [1148, 1001]; // in "Browse" and in "Save as"
        controls(&self.0).into_iter().find(|control| {
            // Skip hidden Edit controls such as the address bar, which also uses ID 1001 on
            // Windows Server.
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
        })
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

    fn close_with(self, button: u16) {
        let title = self.0.GetWindowText().unwrap_or_default();
        post(&self.0, co::WM::COMMAND, usize::from(button));
        wait_for(&format!("the window {title:?} closes"), || {
            (!self.0.IsWindow()).then_some(())
        });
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
            .choose_path(path, false);
        wait_for("the source is entered", || {
            Some(source.text()).filter(|text| !text.is_empty())
        })
    }

    /// Saves the script and returns the contents of the file. Call this only once per test.
    pub fn save(&self, path: &Path) -> String {
        self.click_opens("Save Output to File...", "Save as...")
            .choose_path(path, true);
        // The dialog closes before the file is written.
        wait_for("the script is saved", || {
            self.log().contains("script saved").then_some(())
        });
        fs::read_to_string(path).unwrap_or_else(|error| {
            panic!(
                "could not read {}: {error}\nlog:\n{}",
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
