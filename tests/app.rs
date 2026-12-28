//! Tests of the real application: they start the `.exe`, click its buttons and read what it shows.
//!
//! They only run on request, because windows appear on the screen:
//! `cargo test --test app -- --ignored`. Scripts are only executed on temporary drive letters.

#![allow(
    unreachable_pub,
    reason = "helpers are shared between two test programs"
)]

mod support;

use std::fs;

use rstest::rstest;

use support::{
    app::{App, Menu},
    test_drive::{TestDrive, create_junction, run_script},
};

const SOURCE: &str = "Select source file/folder";
const LETTERS: &str = "Enter the letters";
const ACCEPTED_LETTERS: &str = "Final drive letter list";
const BATCH_NAME: &str = "Output File Name";

const CLEAR: &str = "Yes, clear USB of all existing data.";
const SAVE: &str = "Save Output to File...";
const RUN: &str = "Run Instantly in Command Prompt";

/// Title of the error if the source is on a destination drive.
const SAME_DRIVE: &str = "Set Destination Drive Error";

/// Starts the application, and enters a source and drives in the "Manual" pane.
fn start_with(source: &str, letters: &str) -> App {
    let app = App::start();
    app.text_box(SOURCE).set_text(source);
    app.click("Manual");
    app.text_box(LETTERS).set_text(letters);
    app
}

/// The commands in the preview, without the check of the source and the batch number.
fn commands(app: &App) -> Vec<String> {
    let preview = app.preview();
    preview
        .lines()
        .filter(|line| {
            ["RMDIR", "ROBOCOPY", "START"]
                .iter()
                .any(|command| line.starts_with(command))
        })
        .map(str::to_owned)
        .collect()
}

#[test]
#[ignore = "opens windows on the screen"]
fn checkboxes_choose_the_drives() {
    let app = App::start();
    app.text_box(SOURCE).set_text("D:\\My Media");
    app.click("F:");
    app.click("C:");
    assert!(app.warning().contains("'C:'"));
    app.click("Apply");
    assert_eq!(
        commands(&app),
        [
            "ROBOCOPY \"D:\\My Media\" C:\\ /E",
            "ROBOCOPY \"D:\\My Media\" F:\\ /E"
        ]
    );

    app.click("Deselect All");
    assert_eq!(app.warning(), "");
    app.click("Select All");
    assert!(app.button("Z:").is_checked());
    for unlikely in ["A:", "B:", "C:"] {
        assert!(!app.button(unlikely).is_checked(), "{unlikely}");
    }
    app.close();
}

#[test]
#[ignore = "opens windows on the screen"]
fn list_chooses_the_drives() {
    let app = App::start();
    app.text_box(SOURCE).set_text("D:\\x");
    app.click("List");
    let [available, chosen] = app.visible("ListBox").try_into().ok().unwrap();
    for index in [2, 4, 5] {
        available.select_item(index, true); // C, E and F
    }
    app.click("Select");
    assert!(app.warning().contains("'C:'"));
    chosen.select_item(0, true);
    app.click("Remove");
    app.click("Apply");
    assert_eq!(
        commands(&app),
        ["ROBOCOPY \"D:\\x\" E:\\ /E", "ROBOCOPY \"D:\\x\" F:\\ /E"]
    );

    app.click("Reset");
    assert_eq!(app.warning(), "");
    app.click_opens("Apply", "No Destination Drives").ok();
    app.close();
}

#[test]
#[ignore = "opens windows on the screen"]
fn typed_letters_choose_the_drives() {
    let app = start_with("D:\\x", "f, c,e,12");
    app.click("Process");
    assert_eq!(app.text_box(ACCEPTED_LETTERS).text(), "C:\r\nE:\r\nF:\r\n");
    assert!(app.warning().contains("'C:'"));

    app.click("Reset");
    assert_eq!(app.text_box(LETTERS).text(), "");
    assert_eq!(app.text_box(ACCEPTED_LETTERS).text(), "");
    assert_eq!(app.warning(), "");

    app.text_box(LETTERS).set_text("g"); // "Apply" also works without "Process"
    app.click("Apply");
    assert_eq!(commands(&app), ["ROBOCOPY \"D:\\x\" G:\\ /E"]);
    app.close();
}

#[test]
#[ignore = "opens windows on the screen"]
fn options_change_the_commands() {
    let app = start_with("D:\\x", "e,f");
    let clear_mode = || app.visible("ComboBox").swap_remove(0);
    assert!(!clear_mode().is_enabled());

    app.click(CLEAR);
    assert!(clear_mode().is_enabled());
    app.click("Apply");
    let (clear_e, clear_f) = ("RMDIR /S /Q E:\\", "RMDIR /S /Q F:\\");
    let (copy_e, copy_f) = (
        "ROBOCOPY \"D:\\x\" E:\\ /MIR",
        "ROBOCOPY \"D:\\x\" F:\\ /MIR",
    );
    assert_eq!(commands(&app), [clear_e, clear_f, copy_e, copy_f]);

    clear_mode().choose(1);
    app.click("Apply");
    assert_eq!(commands(&app), [clear_e, copy_e, clear_f, copy_f]);

    app.click("No, leave existing data as is.");
    app.click("Parallel");
    app.click("Apply");
    assert_eq!(
        commands(&app),
        [
            "START CMD /K ROBOCOPY \"D:\\x\" E:\\ /E",
            "START CMD /K ROBOCOPY \"D:\\x\" F:\\ /E"
        ]
    );
    app.close();
}

#[rstest]
#[case::no_source("", "e", "Source Path Empty")]
#[case::invalid_source("Media", "e", "Source Path Invalid")]
#[case::no_drives("D:\\x", "", "No Destination Drives")]
#[case::source_drive("D:\\x", "d,e", SAME_DRIVE)]
#[ignore = "opens windows on the screen"]
fn mistakes_are_explained(#[case] source: &str, #[case] letters: &str, #[case] title: &str) {
    let app = start_with(source, letters);
    let message = app.click_opens("Apply", title);
    assert!(message.text().contains("ERROR: "));
    message.ok();
    assert_eq!(app.preview(), "");
    app.close();
}

#[test]
#[ignore = "opens windows on the screen"]
fn source_drive_is_rejected_everywhere() {
    let app = App::start();
    app.text_box(SOURCE).set_text("e:\\x");
    app.click("E:");
    app.click_opens("Apply", SAME_DRIVE).ok();

    app.click("List");
    app.visible("ListBox")[0].select_item(4, true); // E
    app.click("Select");
    app.click_opens("Apply", SAME_DRIVE).ok();

    app.click("Manual");
    app.text_box(LETTERS).set_text("e");
    app.click_opens("Process", SAME_DRIVE).ok();
    app.click_opens("Apply", SAME_DRIVE).ok();
    assert_eq!(app.preview(), "");
    app.close();
}

#[test]
#[ignore = "opens windows on the screen and creates temporary drive letters"]
fn aliased_source_drive_is_rejected() {
    let usb = TestDrive::new();
    let host = usb.path().to_str().unwrap().chars().next().unwrap();

    // Local administrative share targeting E:.
    let app = start_with(r"\\localhost\E$\Media", "e");
    app.click_opens("Apply", SAME_DRIVE).ok();
    assert_eq!(app.preview(), "");

    // SUBST drive as source, its backing drive as destination.
    app.text_box(SOURCE).set_text(&format!("{}:\\", usb.letter));
    app.text_box(LETTERS).set_text(&host.to_string());
    app.click_opens("Apply", SAME_DRIVE).ok();
    assert_eq!(app.preview(), "");

    // Backing folder as source, its SUBST drive as destination.
    app.text_box(SOURCE).set_text(usb.path().to_str().unwrap());
    app.text_box(LETTERS).set_text(&usb.letter.to_string());
    app.click_opens("Apply", SAME_DRIVE).ok();
    assert_eq!(app.preview(), "");
    app.close();
}

#[test]
#[ignore = "opens windows on the screen and creates temporary drive letters"]
fn source_drive_is_checked_again_before_saving_and_running() {
    let usb = TestDrive::new();
    let parent = tempfile::tempdir().unwrap();
    let media = parent.path().join("media");
    fs::create_dir(&media).unwrap();

    let app = start_with(media.to_str().unwrap(), &usb.letter.to_string());
    app.click("Apply");
    let applied = app.preview();
    assert_eq!(commands(&app).len(), 1);

    // The same path now leads to the destination drive.
    fs::remove_dir(&media).unwrap();
    create_junction(&media, usb.path());
    for button in [SAVE, RUN] {
        app.click_opens(button, SAME_DRIVE).ok();
    }
    app.assert_nothing_else_is_open();
    assert_eq!(app.preview(), applied);
    app.close();
}

#[test]
#[ignore = "opens windows on the screen"]
fn preview_only_changes_after_apply() {
    let app = start_with("D:\\x", "e");
    assert_eq!(app.preview(), "");
    app.click("Apply");
    let applied = app.preview();
    assert!(applied.contains("ROBOCOPY \"D:\\x\" E:\\ /E"));

    app.text_box(SOURCE).set_text("D:\\y");
    app.text_box(LETTERS).set_text("f");
    app.click("Parallel");
    app.click(CLEAR);
    assert_eq!(app.preview(), applied);
    assert_eq!(app.save(&app.folder().join("saved.bat")), applied);

    app.click("Apply");
    assert_ne!(app.preview(), applied);
    app.close();
}

#[test]
#[ignore = "opens windows on the screen"]
fn batch_number_is_optional() {
    let app = start_with("D:\\x", "e");
    app.click("Apply");
    assert!(app.preview().contains("> \"D:\\x\\BATCHNO.GVA\""));
    app.text_box(BATCH_NAME).set_text("N.TXT");
    assert!(app.preview().contains("> \"D:\\x\\N.TXT\""));

    app.text_box(BATCH_NAME).set_text("..\\N.TXT");
    for button in [SAVE, RUN] {
        app.click_opens(button, "Batch Number File Name").ok();
    }

    app.batch_number_check_box().click();
    assert!(!app.text_box(BATCH_NAME).is_enabled());
    assert!(!app.preview().contains("%date%"));
    app.close();
}

#[test]
#[ignore = "opens windows on the screen"]
fn empty_preview_cannot_be_saved_or_run() {
    let app = start_with("D:\\x", "e");
    for button in [SAVE, RUN] {
        app.click_opens(button, "Preview Empty").ok();
    }
    app.click("Apply");
    app.click("Clear Screen");
    assert_eq!(app.preview(), "");
    app.click_opens(SAVE, "Preview Empty").ok();
    app.close();
}

#[test]
#[ignore = "opens windows on the screen"]
fn c_drive_needs_an_extra_confirmation() {
    let app = start_with("D:\\x", "c");
    app.click("Apply");
    let question = app.click_opens(SAVE, "C: Drive Detected!");
    assert!(question.text().contains("ABSOLUTELY sure"));
    question.cancel();
    app.assert_nothing_else_is_open();
    app.close();
}

#[test]
#[ignore = "opens windows on the screen"]
fn cancelled_run_does_nothing() {
    let app = start_with("D:\\x", "e");
    app.click("Apply");
    let question = app.click_opens(RUN, "Instant CMD Run");
    assert!(question.text().contains("Verify all your commands"));
    question.cancel();
    app.assert_nothing_else_is_open();
    assert!(!app.folder().join("batch-runs").exists());
    app.close();
}

#[test]
#[ignore = "opens windows on the screen"]
fn cancelled_dialogs_change_nothing() {
    let app = start_with("D:\\x", "e");
    app.click_opens("Browse Folder...", "Get Folder Path")
        .cancel();
    app.click_opens("Browse File...", "Get File Path").cancel();
    assert_eq!(app.text_box(SOURCE).text(), "D:\\x");
    app.click("Apply");
    app.click_opens(SAVE, "Save as...").cancel();
    app.close();
}

#[test]
#[ignore = "opens windows on the screen"]
fn clear_all_restores_the_defaults() {
    let app = start_with("D:\\x", "e");
    app.click("Parallel");
    app.click(CLEAR);
    app.click("Apply");
    app.click("Clear All");
    assert_eq!(app.preview(), "");
    assert_eq!(app.text_box(SOURCE).text(), "");
    assert_eq!(app.text_box(LETTERS).text(), "");
    assert!(app.button("No, leave existing data as is.").is_checked());
    assert!(!app.button(CLEAR).is_checked());
    assert!(app.button("Sequential [default, recommended]").is_checked());
    assert!(!app.button("Parallel").is_checked());
    app.close();
}

#[test]
#[ignore = "opens windows on the screen"]
fn help_and_information_can_be_opened() {
    let app = App::start();
    let [clear_help, method_help] = app.help_buttons().try_into().ok().unwrap();
    app.opens(&clear_help, "Info Help - Clear USB Data").ok();
    app.opens(&method_help, "Info Help - Duplication Method")
        .ok();
    app.visible("ComboBox")[1].choose(1); // light mode

    app.menu_opens(Menu::Wiki, "Coming Soon").ok();
    let about = app.menu_opens(Menu::About, "About");
    let version = concat!("Version ", env!("CARGO_PKG_VERSION"));
    assert!(about.text().contains(version));
    about.cancel(); // the Esc key
    app.choose_menu(Menu::Exit);
    app.wait_until_closed();
}

/// Everything together: choose a file, save the script and execute it.
#[rstest]
#[case::one_by_one(false)]
#[case::parallel(true)]
#[ignore = "opens windows on the screen and creates temporary drive letters"]
fn saved_script_copies_the_file(#[case] parallel: bool) {
    let media = tempfile::tempdir().unwrap();
    let song = media.path().join("100% Übung & (音楽).mp3");
    fs::write(&song, "new").unwrap();
    let usb = TestDrive::with_old_files();

    let app = App::start();
    let source = app.browse_file(&song, &app.text_box(SOURCE));
    // Windows may have replaced short names such as `USERNA~1` in the path.
    assert_eq!(
        fs::canonicalize(source).unwrap(),
        fs::canonicalize(&song).unwrap()
    );
    app.click(&format!("{}:", usb.letter));
    if parallel {
        app.click("Parallel");
    }
    app.click("Apply");
    let script = app.save(&media.path().join("script.bat"));
    assert_eq!(script, app.preview());
    app.close();

    run_script(&script);
    assert_eq!(usb.read("100% Übung & (音楽).mp3").as_deref(), Some("new"));
    assert!(usb.read("BATCHNO.GVA").is_some());
    assert_eq!(usb.read("old\\old.txt").as_deref(), Some("old"));
}
