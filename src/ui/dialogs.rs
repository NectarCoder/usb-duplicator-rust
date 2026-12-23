//! The "About" and "Wiki" windows.

use winsafe::{AnyResult, co, gui, msg, prelude::*};

use super::{
    images,
    layout::{Layout, TextBox},
    scale, theme,
};

/// Size of the contents of both windows.
const SIZE: (i32, i32) = (435, 343);

const STM_SETIMAGE: u32 = 0x0172;

const WIKI_TEXT: &str = "The wiki is currently under development, it will be available in a future update.\r\n\r\nUntil then, hover your mouse over buttons or fields, and helpful tooltip suggestions will be displayed to you.";

const ABOUT_TEXT: &str = "System Requirements:\r\nOperating System:            Windows 10 or later (64-bit only)\r\n\r\nAbout:\r\nThe purpose of this application is to easily create batch scripts that copy data to many USB devices for distribution. In general, it is tedious to go in each time and edit a batch script to change the path and destination drives without any error checking. All of the formatting, error checking, and safety measures are taken care of - the user simply has to provide details in an easy to use GUI. No learning curve needed.\r\n\r\n\r\nRefer to the README.md for information.";

pub fn show_wiki(parent: &gui::WindowMain) -> AnyResult<()> {
    let window = window("Coming Soon", gui::Icon::None);
    let layout = Layout::new(&window, (0, 0));
    ok_button(&window, &layout, (180, 312, 75, 25));
    let _text = layout.text_box(TextBox::BorderedMessage, WIKI_TEXT, (16, 10, 402, 296));

    show(&window, parent, || Ok(()))
}

pub fn show_about(parent: &gui::WindowMain) -> AnyResult<()> {
    let window = window("About", gui::Icon::Id(theme::INFO_ICON_ID));
    let layout = Layout::new(&window, (0, 0));
    ok_button(&window, &layout, (180, 305, 75, 25));

    let logo = layout.styled_label("", (10, 10, 80, 80), co::SS::BITMAP);
    let title = layout.label("USB Media Auto Duplicator", (96, 10, 344, 23));
    let version = layout.label(
        concat!("Version ", env!("CARGO_PKG_VERSION")),
        (96, 39, 89, 25),
    );
    let _copyright = layout.label(
        "Copyright © SrivasTech.org, 2023. All Rights Reserved.",
        (96, 75, 284, 15),
    );
    let _text = layout.text_box(TextBox::ScrollingMessage, ABOUT_TEXT, (21, 123, 392, 157));

    window
        .on()
        .wm_ctl_color_static(|p| Ok(theme::paint_with(&p.hdc, theme::BLACK, theme::WHITE)?));

    let title_font = theme::font("Segoe UI", 13, co::FW::NORMAL)?;
    let version_font = theme::font("Segoe UI", 11, co::FW::NORMAL)?;
    let logo_image = images::load(include_bytes!("../../assets/logo.png"), scale::px(80), true)?;
    // The closure owns the fonts and the image, so they live as long as the window.
    show(&window, parent, move || {
        theme::set_font(title.hwnd(), &title_font);
        theme::set_font(version.hwnd(), &version_font);
        // SAFETY: the parameters match the STM_SETIMAGE documentation, with IMAGE_BITMAP = 0.
        unsafe {
            logo.hwnd().SendMessage(msg::Wm {
                msg_id: co::WM::from_raw(STM_SETIMAGE),
                wparam: 0,
                lparam: logo_image.ptr() as isize,
            });
        }
        Ok(())
    })
}

fn window(title: &str, icon: gui::Icon) -> gui::WindowModal {
    // Windows hides the title bar icon of windows with a modal frame.
    let ex_style = match icon {
        gui::Icon::None => co::WS_EX::DLGMODALFRAME,
        _ => co::WS_EX::LEFT,
    };
    gui::WindowModal::new(gui::WindowModalOpts {
        title,
        class_icon: icon,
        class_bg_brush: gui::Brush::Color(co::COLOR::WINDOW),
        ex_style,
        ..Default::default()
    })
}

/// Creates the OK button. It is created first so that it gets the keyboard focus.
fn ok_button(
    window: &gui::WindowModal,
    layout: &Layout<gui::WindowModal>,
    bounds: super::layout::Bounds,
) {
    let button = layout.button_with_id("OK", bounds, co::DLGID::OK.raw());
    let clicked = window.clone();
    button.on().bn_clicked(move || {
        clicked.close();
        Ok(())
    });
    // Sent by the Esc key.
    let escape = window.clone();
    window
        .on()
        .wm_command_acc_menu(co::DLGID::CANCEL.raw(), move || {
            escape.close();
            Ok(())
        });
}

/// Shows the window until it is closed. `prepare` runs once its controls exist.
fn show(
    window: &gui::WindowModal,
    parent: &gui::WindowMain,
    prepare: impl Fn() -> AnyResult<()> + 'static,
) -> AnyResult<()> {
    let created = window.clone();
    let parent_area = parent.hwnd().GetWindowRect()?;
    let font = theme::reduced_font()?;
    window.on().wm_create(move |_| {
        theme::place_centered(created.hwnd(), SIZE, parent_area)?;
        if let Some(font) = &font {
            theme::set_all_fonts(created.hwnd(), font);
        }
        prepare()?;
        Ok(0)
    });
    window.show_modal(parent)
}
