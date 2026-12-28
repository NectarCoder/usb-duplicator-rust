//! The main window and everything its controls do.

use std::{cell::RefCell, path::Path, rc::Rc};

use winsafe::{
    AnyResult, HBITMAP, HBRUSH, HFONT, HMONITOR, POINT, RECT, SysResult, co,
    guard::DeleteObjectGuard, gui, msg, prelude::*,
};

use super::{
    dialogs, file_dialogs,
    layout::{Bounds, Layout, TextBox},
    menu, scale, text, theme, tooltips,
};
use crate::{
    drives, files, logging, messages,
    script::{ClearMode, Job, Options},
    source::{Source, SourceError},
};

/// Size of the contents of the window.
const SIZE: (i32, i32) = (1097, 707);

/// Positions of the group boxes, relative to the panel that contains them.
const SOURCE_GROUP: Bounds = (10, 10, 510, 97);
const DESTINATION_GROUP: Bounds = (10, 113, 510, 285);
const CLEAR_GROUP: Bounds = (10, 404, 510, 119);
const METHOD_GROUP: Bounds = (10, 531, 510, 119);
const PREVIEW_GROUP: Bounds = (10, 10, 510, 540);
const EXPORT_GROUP: Bounds = (10, 556, 510, 125);

/// The area of the destination group that shows one of the three panes.
const PANE: Bounds = (10, 68, 490, 207);

/// Position and width of the checkbox for each letter, in alphabetical order.
const CHECK_BOXES: [(char, i32, i32, i32); 26] = [
    ('A', 315, 29, 93),
    ('B', 315, 51, 93),
    ('C', 315, 73, 93),
    ('D', 10, 29, 32),
    ('E', 10, 51, 32),
    ('F', 10, 73, 32),
    ('G', 10, 95, 32),
    ('H', 10, 117, 32),
    ('I', 10, 139, 32),
    ('J', 10, 159, 32),
    ('K', 10, 181, 32),
    ('L', 77, 29, 32),
    ('M', 77, 51, 32),
    ('N', 77, 73, 32),
    ('O', 77, 95, 32),
    ('P', 77, 117, 32),
    ('Q', 77, 139, 32),
    ('R', 77, 159, 32),
    ('S', 77, 181, 32),
    ('T', 145, 29, 32),
    ('U', 145, 51, 35),
    ('V', 145, 73, 35),
    ('W', 145, 95, 35),
    ('X', 145, 117, 32),
    ('Y', 145, 139, 32),
    ('Z', 145, 159, 32),
];

const LIST_TIP: &str = "Shift+Left Click, or Drag while holding Left Click to select multiple drives.\nCtrl+Left Click to select drives in a random order.";
const SELECT_TIP: &str =
    "Select the drives in the Source Drives box and click this 'Select' button to add them.";
const REMOVE_TIP: &str = "Select the drives in the Destination Drives box and click this 'Remove' button to remove them.";
const PREVIEW_TIP: &str = "If nothing is appearing in the box, make sure to fill all the information and click the [Apply] button on the previous page.";

fn origin(group: Bounds) -> (i32, i32) {
    (group.0, group.1)
}

/// "Checkboxes" pane.
struct CheckBoxPane {
    panel: gui::WindowControl,
    /// In alphabetical order.
    boxes: Vec<(char, gui::CheckBox)>,
    c_drive: gui::CheckBox,
    select_all: gui::Button,
    deselect_all: gui::Button,
    warning: gui::Edit,
}

/// "List" pane.
struct ListPane {
    panel: gui::WindowControl,
    available: gui::ListBox,
    chosen: gui::ListBox,
    select: gui::Button,
    remove: gui::Button,
    reset: gui::Button,
    hint: gui::Label,
    warning: gui::Edit,
}

/// "Manual" pane.
struct ManualPane {
    panel: gui::WindowControl,
    input_label: gui::Label,
    input: gui::Edit,
    accepted: gui::Edit,
    process: gui::Button,
    reset: gui::Button,
    warning: gui::Edit,
}

struct Controls {
    window: gui::WindowMain,

    /// What the script in the preview does. Later changes to the other controls do not affect it
    /// until "Apply" is clicked again.
    applied: RefCell<Option<Job>>,

    source: gui::Edit,
    browse_folder: gui::Button,
    browse_file: gui::Button,

    pane_choice: gui::RadioGroup,
    check_boxes: CheckBoxPane,
    lists: ListPane,
    manual: ManualPane,

    /// "Yes" is the first button, "No" the second.
    clear_choice: gui::RadioGroup,
    clear_mode: gui::ComboBox,
    clear_help: gui::Button,

    /// "Sequential" is the first button, "Parallel" the second.
    method_choice: gui::RadioGroup,
    method_help: gui::Button,

    apply: gui::Button,
    clear_all: gui::Button,

    preview: gui::Edit,
    clear_preview: gui::Button,
    theme: gui::ComboBox,

    use_batch_number: gui::CheckBox,
    batch_name_label: gui::Label,
    batch_name: gui::Edit,
    save: gui::Button,
    run: gui::Button,

    group_boxes: Vec<gui::Button>,
    preview_group: gui::Button,

    reduced_font: Option<DeleteObjectGuard<HFONT>>,
    bold_font: DeleteObjectGuard<HFONT>,
    script_font: DeleteObjectGuard<HFONT>,
    _menu_icons: Vec<DeleteObjectGuard<HBITMAP>>,
}

/// A script that is ready to be saved or run.
struct Output {
    drives: Vec<char>,
    script: String,
    targets_c_drive: bool,
}

#[derive(Clone)]
pub struct MainWindow(Rc<Controls>);

impl MainWindow {
    pub fn new() -> AnyResult<Self> {
        let style = co::WS::CAPTION
            | co::WS::SYSMENU
            | co::WS::MINIMIZEBOX
            | co::WS::CLIPCHILDREN
            | co::WS::BORDER;
        scale::fit(SIZE, style, primary_work_area()?)?;

        let menu_bar = menu::create()?;
        let window = gui::WindowMain::new(gui::WindowMainOpts {
            title: concat!("USB Duplicator v", env!("CARGO_PKG_VERSION")),
            class_icon: gui::Icon::Id(theme::APP_ICON_ID),
            style,
            menu: menu_bar.menu,
            ..Default::default()
        });
        let root = Layout::new(&window, (0, 0));
        let left = root.panel((10, 9, 530, 691), true, true);
        let right = root.panel((555, 9, 530, 691), true, true);
        root.styled_label("", (546, -1, 2, 716), co::SS::ETCHEDVERT);

        // Controls are created in tab order.
        let area = Layout::new(&left, origin(SOURCE_GROUP));
        area.label("Select source file/folder to be copied:", (10, 27, 206, 15));
        let source = area.text_box(TextBox::Input, "", (10, 48, 290, 21));
        let browse_folder = area.button("Browse Folder...", (306, 46, 95, 25));
        let browse_file = area.button("Browse File...", (407, 46, 95, 25));

        let area = Layout::new(&left, origin(DESTINATION_GROUP));
        area.text_box(
            TextBox::Caption,
            "Choose interface to set drive letters:",
            (155, 15, 200, 21),
        );
        let pane_choice = area.radio_group(
            &[
                ("Checkboxes (Default)", (38, 38, 134, 16)),
                ("List", (235, 38, 39, 16)),
                ("Manual", (381, 38, 61, 16)),
            ],
            0,
        );
        let check_boxes = CheckBoxPane::new(area.panel(PANE, false, true));
        let lists = ListPane::new(area.panel(PANE, false, false));
        let manual = ManualPane::new(area.panel(PANE, false, false));
        area.styled_label("", (10, 63, 490, 2), co::SS::ETCHEDHORZ);

        let area = Layout::new(&left, origin(CLEAR_GROUP));
        area.label("Clear USB data before copy?", (10, 31, 153, 15));
        let clear_choice = area.radio_group(
            &[
                ("Yes, clear USB of all existing data.", (52, 52, 192, 16)),
                ("No, leave existing data as is.", (52, 77, 168, 16)),
            ],
            1,
        );
        let clear_help = area.button("?", (164, 28, 20, 20));
        let clear_mode = area.combo_box(
            &[
                "Clear all USBs, then start duplication.",
                "Clear a USB, start duplication, then repeat.",
            ],
            (250, 50, 251, 23),
        );

        let area = Layout::new(&left, origin(METHOD_GROUP));
        area.label("Select Duplication Method:", (10, 36, 143, 15));
        let method_choice = area.radio_group(
            &[
                ("Sequential [default, recommended]", (52, 57, 208, 16)),
                ("Parallel", (52, 82, 90, 16)),
            ],
            0,
        );
        let method_help = area.button("?", (159, 33, 20, 20));

        let left_area = Layout::new(&left, (0, 0));
        let apply = left_area.button("Apply", (324, 656, 95, 25));
        left_area.text_box(
            TextBox::Caption,
            "Don't forget to click 'Apply' after making changes!",
            (10, 661, 271, 21),
        );
        let clear_all = left_area.button("Clear All", (425, 656, 95, 25));

        let area = Layout::new(&right, origin(PREVIEW_GROUP));
        let preview = area.text_box(TextBox::Script, "", (10, 23, 490, 476));
        let clear_preview = area.button("Clear Screen", (399, 505, 101, 25));
        let theme = area.combo_box(&["Dark Mode", "Light Mode"], (117, 507, 101, 23));
        area.label("Output box theme:", (10, 510, 101, 15));

        let area = Layout::new(&right, origin(EXPORT_GROUP));
        area.label("Create batch number?", (10, 28, 122, 15));
        let batch_name_label = area.label("Output File Name:", (60, 49, 97, 15));
        let batch_name = area.text_box(TextBox::Input, "BATCHNO.GVA", (163, 46, 163, 21));
        let use_batch_number = area.check_box("", (132, 28, 25, 16), true);
        let save = area.button("Save Output to File...", (176, 90, 121, 25));
        let run = area.button("Run Instantly in Command Prompt", (303, 90, 197, 25));

        let right_area = Layout::new(&right, (0, 0));
        let preview_group = right_area.group_box("Preview Output", PREVIEW_GROUP);
        let group_boxes = vec![
            left_area.group_box("Select Source", SOURCE_GROUP),
            left_area.group_box("Select Destination Drives", DESTINATION_GROUP),
            left_area.group_box("Clear Existing USB Data", CLEAR_GROUP),
            left_area.group_box("Duplication Method", METHOD_GROUP),
            preview_group.clone(),
            right_area.group_box("Export Options", EXPORT_GROUP),
        ];

        let main = Self(Rc::new(Controls {
            window,
            applied: RefCell::new(None),
            source,
            browse_folder,
            browse_file,
            pane_choice,
            check_boxes,
            lists,
            manual,
            clear_choice,
            clear_mode,
            clear_help,
            method_choice,
            method_help,
            apply,
            clear_all,
            preview,
            clear_preview,
            theme,
            use_batch_number,
            batch_name_label,
            batch_name,
            save,
            run,
            group_boxes,
            preview_group,
            reduced_font: theme::reduced_font()?,
            bold_font: theme::font("Segoe UI", 9, co::FW::BOLD)?,
            script_font: theme::font("Consolas", 12, co::FW::NORMAL)?,
            _menu_icons: menu_bar.icons,
        }));
        main.handle_colors(&left, &right);
        main.handle_window();
        main.handle_clicks();
        Ok(main)
    }

    /// Shows the window and returns when it is closed.
    pub fn run(&self) -> AnyResult<()> {
        self.0.window.run_main(None)?;
        Ok(())
    }

    /// Turns `action` into an event handler. WinSafe closes the app if a handler returns an error,
    /// so errors are shown to the user instead.
    fn handler(
        &self,
        action: fn(&Controls) -> AnyResult<()>,
    ) -> impl Fn() -> AnyResult<()> + 'static {
        let main = self.clone();
        move || {
            if let Err(error) = action(&main.0) {
                tracing::error!(%error, "action failed");
                // Nothing sensible is left to do if even the message cannot be shown.
                let _ = main
                    .0
                    .error("An error occurred", &format!("ERROR: {error}"));
            }
            Ok(())
        }
    }

    /// Calls `action` when `button` is clicked.
    fn on_click(&self, button: &gui::Button, action: fn(&Controls) -> AnyResult<()>) {
        let handler = self.handler(action);
        let clicked = button.clone();
        button.on().bn_clicked(move || {
            let button = text::read(clicked.hwnd()).unwrap_or_default();
            tracing::debug!(button, "button clicked");
            handler()
        });
    }

    fn on_menu(&self, id: u16, action: fn(&Controls) -> AnyResult<()>) {
        self.0
            .window
            .on()
            .wm_command_acc_menu(id, self.handler(action));
    }

    fn handle_window(&self) {
        let main = self.clone();
        self.0.window.on().wm_create(move |_| {
            main.0.prepare()?;
            Ok(0)
        });
        // Group boxes normally let the mouse through, which would disable the tooltip.
        self.0
            .preview_group
            .on_subclass()
            .wm_nc_hit_test(|_| Ok(co::HT::CLIENT));

        self.on_menu(menu::EXIT, |c| {
            c.window.close();
            Ok(())
        });
        self.on_menu(menu::WIKI, |c| dialogs::show_wiki(&c.window));
        self.on_menu(menu::ABOUT, |c| dialogs::show_about(&c.window));
    }

    fn handle_clicks(&self) {
        let c = &self.0;
        self.on_click(&c.browse_folder, |c| {
            c.set_source(file_dialogs::pick_folder(c.window.hwnd())?)
        });
        self.on_click(&c.browse_file, |c| {
            c.set_source(file_dialogs::pick_file(c.window.hwnd())?)
        });

        c.pane_choice.on().bn_clicked(self.handler(|c| {
            c.show_selected_pane();
            Ok(())
        }));
        self.on_click(&c.check_boxes.select_all, |c| {
            c.check_boxes.select_all();
            Ok(())
        });
        self.on_click(&c.check_boxes.deselect_all, |c| {
            c.check_boxes.deselect_all()
        });
        c.check_boxes
            .c_drive
            .on()
            .bn_clicked(self.handler(|c| Ok(c.check_boxes.update_warning()?)));
        self.on_click(&c.lists.select, |c| c.lists.select());
        self.on_click(&c.lists.remove, |c| c.lists.remove());
        self.on_click(&c.lists.reset, |c| c.lists.reset());
        self.on_click(&c.manual.process, |c| {
            c.process_manual_input()?;
            Ok(())
        });
        self.on_click(&c.manual.reset, |c| c.manual.reset());

        c.clear_choice.on().bn_clicked(self.handler(|c| {
            c.enable_clear_mode();
            Ok(())
        }));
        self.on_click(&c.clear_help, |c| {
            c.info("Info Help - Clear USB Data", messages::CLEAR_USB_INFO)
        });
        self.on_click(&c.method_help, |c| {
            c.info(
                "Info Help - Duplication Method",
                messages::DUPLICATION_METHOD_INFO,
            )
        });

        self.on_click(&c.apply, Controls::apply);
        self.on_click(&c.clear_all, Controls::clear_all);
        self.on_click(&c.clear_preview, |c| c.set_applied(None));
        c.theme
            .on()
            .cbn_sel_change(self.handler(|c| Ok(c.preview.hwnd().InvalidateRect(None, true)?)));

        c.use_batch_number.on().bn_clicked(self.handler(|c| {
            let enable = c.use_batch_number.is_checked();
            c.batch_name_label.hwnd().EnableWindow(enable);
            c.batch_name.hwnd().EnableWindow(enable);
            c.show_script()
        }));
        c.batch_name
            .on()
            .en_change(self.handler(Controls::show_script));
        self.on_click(&c.save, Controls::save);
        self.on_click(&c.run, Controls::run);
    }

    /// Paints everything on the panels white, with coloured warnings and preview.
    fn handle_colors(&self, left: &gui::WindowControl, right: &gui::WindowControl) {
        left.on()
            .wm_ctl_color_static(|p| Ok(theme::paint_with(&p.hdc, theme::BLACK, theme::WHITE)?));

        let main = self.clone();
        right.on().wm_ctl_color_static(move |p| {
            let batch_name = main.0.batch_name.hwnd();
            if p.hwnd == *batch_name && !batch_name.IsWindowEnabled() {
                p.hdc.SetBkMode(co::BKMODE::TRANSPARENT)?;
                return Ok(HBRUSH::from_sys_color(co::COLOR::BTNFACE));
            }
            let (text, background) = if p.hwnd != *main.0.preview.hwnd() {
                (theme::BLACK, theme::WHITE)
            } else if main.0.theme.items().selected_index() == Some(1) {
                (theme::BLUE, theme::WHITE)
            } else {
                (theme::GREEN, theme::BLACK)
            };
            Ok(theme::paint_with(&p.hdc, text, background)?)
        });

        let c = &self.0;
        for (panel, warning) in [
            (&c.check_boxes.panel, &c.check_boxes.warning),
            (&c.lists.panel, &c.lists.warning),
            (&c.manual.panel, &c.manual.warning),
        ] {
            let warning = warning.clone();
            panel.on().wm_ctl_color_static(move |p| {
                let text = if p.hwnd == *warning.hwnd() {
                    theme::RED
                } else {
                    theme::BLACK
                };
                Ok(theme::paint_with(&p.hdc, text, theme::WHITE)?)
            });
        }

        let c_drive = c.check_boxes.c_drive.clone();
        c.check_boxes.c_drive.on().nm_custom_draw(move |p| {
            if p.dwDrawStage != co::CDDS::PREPAINT || !c_drive.is_checked() {
                return Ok(co::CDRF::DODEFAULT);
            }
            draw_red_caption(&c_drive, p)?;
            Ok(co::CDRF::SKIPDEFAULT)
        });
    }
}

/// The part of the primary screen that is not covered by the taskbar.
fn primary_work_area() -> SysResult<RECT> {
    HMONITOR::MonitorFromPoint(POINT::default(), co::MONITOR::DEFAULTTOPRIMARY)
        .GetMonitorInfo()
        .map(|monitor| monitor.rcWork)
}

/// Draws the text of a checkbox in red. Themed checkboxes ignore the usual text colour.
fn draw_red_caption(check_box: &gui::CheckBox, p: &winsafe::NMCUSTOMDRAW) -> AnyResult<()> {
    let glyph_width = match check_box.hwnd().OpenThemeData("BUTTON") {
        Some(theme) => {
            theme
                .GetThemePartSize(
                    Some(&p.hdc),
                    co::VS::BUTTON_CHECKBOX_UNCHECKEDNORMAL,
                    None,
                    co::THEMESIZE::TRUE,
                )?
                .cx
        }
        None => gui::dpi_x(13),
    };
    // Windows leaves half the width of a "0" between the box and its text.
    let gap = p.hdc.GetTextExtentPoint32("0")?.cx / 2;
    let mut bounds = RECT {
        left: p.rc.left + glyph_width + gap,
        ..p.rc
    };
    p.hdc.SetBkMode(co::BKMODE::TRANSPARENT)?;
    p.hdc.SetTextColor(theme::RED)?;
    p.hdc.DrawText(
        &text::read(check_box.hwnd())?,
        &mut bounds,
        co::DT::SINGLELINE | co::DT::VCENTER | co::DT::LEFT,
    )?;
    if p.uItemState.has(co::CDIS::FOCUS) && p.uItemState.has(co::CDIS::SHOWKEYBOARDCUES) {
        p.hdc.DrawFocusRect(bounds)?;
    }
    Ok(())
}

impl CheckBoxPane {
    fn new(panel: gui::WindowControl) -> Self {
        let area = Layout::new(&panel, (0, 0));
        let warning = area.text_box(TextBox::Message, "", (315, 95, 165, 102));
        area.label("Other drive letters:", (315, 6, 97, 15));
        area.label(
            "Select the letters of the destination drives:",
            (10, 6, 230, 15),
        );
        area.styled_label("", (307, 8, 2, 189), co::SS::ETCHEDVERT);
        let boxes: Vec<_> = CHECK_BOXES
            .iter()
            .map(|&(letter, x, y, width)| {
                let label = format!("{letter}:");
                (letter, area.check_box(&label, (x, y, width, 16), false))
            })
            .collect();
        let c_drive = boxes[2].1.clone();
        let select_all = area.button("Select All", (221, 69, 80, 25));
        let deselect_all = area.button("Deselect All", (221, 108, 80, 25));
        Self {
            panel,
            boxes,
            c_drive,
            select_all,
            deselect_all,
            warning,
        }
    }

    fn checked(&self) -> Vec<char> {
        self.boxes
            .iter()
            .filter(|(_, check_box)| check_box.is_checked())
            .map(|&(letter, _)| letter)
            .collect()
    }

    /// Checks all letters except A, B and C, which are unlikely to be USB drives.
    fn select_all(&self) {
        for (letter, check_box) in &self.boxes {
            if !matches!(letter, 'A'..='C') {
                check_box.set_check(true);
            }
        }
    }

    fn deselect_all(&self) -> AnyResult<()> {
        for (_, check_box) in &self.boxes {
            check_box.set_check(false);
        }
        Ok(self.update_warning()?)
    }

    fn update_warning(&self) -> SysResult<()> {
        self.c_drive.hwnd().InvalidateRect(None, true)?;
        self.warning.set_text(if self.c_drive.is_checked() {
            messages::C_DRIVE_SELECTED
        } else {
            ""
        })
    }
}

impl ListPane {
    fn new(panel: gui::WindowControl) -> Self {
        let labels: Vec<String> = ('A'..='Z').map(|letter| format!("{letter}:")).collect();
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();

        let area = Layout::new(&panel, (0, 0));
        let available = area.list_box(&labels, (10, 26, 129, 175));
        let chosen = area.list_box(&[], (351, 26, 129, 175));
        let select = area.button("Select", (207, 25, 75, 25));
        let remove = area.button("Remove", (207, 56, 75, 25));
        let reset = area.button("Reset", (207, 172, 75, 25));
        let hint_frame = area.panel((145, 26, 20, 20), true, true);
        let hint =
            Layout::new(&hint_frame, (0, 0)).styled_label("?", (0, 0, 16, 16), co::SS::CENTER);
        area.styled_label("Source Drives", (10, 5, 129, 15), co::SS::CENTER);
        area.styled_label("Destination Drives", (351, 5, 129, 15), co::SS::CENTER);
        let warning = area.text_box(TextBox::Message, "", (145, 87, 200, 79));
        Self {
            panel,
            available,
            chosen,
            select,
            remove,
            reset,
            hint,
            warning,
        }
    }

    fn chosen(&self) -> SysResult<Vec<char>> {
        let labels = self.chosen.items().iter()?.collect::<SysResult<Vec<_>>>()?;
        Ok(drives::from_labels(&labels))
    }

    /// Replaces the destination drives with the selected source drives.
    fn select(&self) -> AnyResult<()> {
        let labels = self
            .available
            .items()
            .iter_selected()?
            .map(|item| item.map(|(_, label)| label))
            .collect::<SysResult<Vec<_>>>()?;
        let has_c_drive = drives::contains_c_drive(&drives::from_labels(&labels));
        self.warning.set_text(if has_c_drive {
            messages::C_DRIVE_SELECTED
        } else {
            ""
        })?;
        self.chosen.items().delete_all();
        self.chosen.items().add(&labels)?;
        Ok(())
    }

    /// Removes the selected destination drives. The `C:` warning stays, to be on the safe side.
    fn remove(&self) -> AnyResult<()> {
        let indices = self
            .chosen
            .items()
            .iter_selected()?
            .map(|item| item.map(|(index, _)| index))
            .collect::<SysResult<Vec<_>>>()?;
        for index in indices.into_iter().rev() {
            self.chosen.items().delete(index)?;
        }
        Ok(())
    }

    fn reset(&self) -> AnyResult<()> {
        // SAFETY: the message has no pointers. No index means all items.
        unsafe {
            self.available.hwnd().SendMessage(msg::LbSetSel {
                select: false,
                index: None,
            })?;
        }
        self.chosen.items().delete_all();
        Ok(self.warning.set_text("")?)
    }
}

impl ManualPane {
    fn new(panel: gui::WindowControl) -> Self {
        let area = Layout::new(&panel, (0, 0));
        area.label(
            "Final drive letter list - invalid entries have been eliminated:",
            (10, 60, 312, 15),
        );
        let accepted = area.text_box(TextBox::Lines, "", (10, 80, 120, 118));
        let input_label = area.label(
            "Enter the letters of the destination drives, separated with commas [,]:",
            (10, 5, 368, 15),
        );
        let input = area.text_box(TextBox::Input, "", (10, 25, 364, 21));
        let warning = area.text_box(TextBox::Message, "", (136, 80, 235, 87));
        let reset = area.button("Reset", (395, 173, 95, 25));
        let process = area.button("Process", (294, 173, 95, 25));
        Self {
            panel,
            input_label,
            input,
            accepted,
            process,
            reset,
            warning,
        }
    }

    fn reset(&self) -> AnyResult<()> {
        for text_box in [&self.accepted, &self.input, &self.warning] {
            text_box.set_text("")?;
        }
        Ok(())
    }
}

impl Controls {
    /// Finishes the window once all controls exist.
    fn prepare(&self) -> AnyResult<()> {
        theme::place_centered(self.window.hwnd(), SIZE, primary_work_area()?)?;

        if let Some(font) = &self.reduced_font {
            theme::set_all_fonts(self.window.hwnd(), font);
        }
        for group_box in &self.group_boxes {
            theme::set_font(group_box.hwnd(), &self.bold_font);
        }
        theme::set_font(self.lists.hint.hwnd(), &self.bold_font);
        theme::set_font(self.preview.hwnd(), &self.script_font);
        for text_box in [
            &self.source,
            &self.manual.input,
            &self.manual.accepted,
            &self.batch_name,
            &self.preview,
        ] {
            text_box.limit_text(None); // the default limit is too short for long scripts
        }
        // Makes the Tab key stop at "No", the selected button, instead of at "Yes".
        self.clear_choice[0].select(false);
        self.clear_mode.hwnd().EnableWindow(false);

        tooltips::add(
            self.window.hwnd(),
            &[
                (self.lists.select.hwnd(), SELECT_TIP),
                (self.lists.remove.hwnd(), REMOVE_TIP),
                (self.lists.hint.hwnd(), LIST_TIP),
                (self.manual.input_label.hwnd(), "Example: x,y,z"),
                (self.clear_help.hwnd(), "Help"),
                (self.method_help.hwnd(), "Help"),
                (self.preview_group.hwnd(), PREVIEW_TIP),
            ],
        )?;
        self.source.focus()?;
        Ok(())
    }

    fn message(&self, title: &str, text: &str, flags: co::MB) -> SysResult<co::DLGID> {
        if flags.has(co::MB::ICONINFORMATION) {
            tracing::debug!(title, "message shown");
        } else {
            tracing::warn!(title, "message shown");
        }
        let answer = self.window.hwnd().MessageBox(text, title, flags)?;
        tracing::debug!(title, %answer, "message closed");
        Ok(answer)
    }

    fn info(&self, title: &str, text: &str) -> AnyResult<()> {
        self.message(title, text, co::MB::OK | co::MB::ICONINFORMATION)?;
        Ok(())
    }

    fn error(&self, title: &str, text: &str) -> AnyResult<()> {
        self.message(title, text, co::MB::OK | co::MB::ICONERROR)?;
        Ok(())
    }

    /// Shows a warning and returns whether the user wants to go on.
    fn confirm(&self, title: &str, text: &str) -> SysResult<bool> {
        let answer = self.message(title, text, co::MB::OKCANCEL | co::MB::ICONWARNING)?;
        Ok(answer == co::DLGID::OK)
    }

    fn set_source(&self, path: Option<String>) -> AnyResult<()> {
        if let Some(path) = path {
            tracing::info!(path, "source chosen");
            self.source.set_text(&path)?;
        }
        Ok(())
    }

    fn show_selected_pane(&self) {
        let panels = [
            &self.check_boxes.panel,
            &self.lists.panel,
            &self.manual.panel,
        ];
        let selected = self.pane_choice.selected_index();
        for (index, panel) in panels.into_iter().enumerate() {
            let show = selected == Some(index);
            panel
                .hwnd()
                .ShowWindow(if show { co::SW::SHOW } else { co::SW::HIDE });
        }
    }

    /// Whether "Yes, clear USB of all existing data" is selected.
    fn wants_clear(&self) -> bool {
        self.clear_choice.selected_index() == Some(0)
    }

    fn enable_clear_mode(&self) {
        self.clear_mode.hwnd().EnableWindow(self.wants_clear());
    }

    /// Reads how to copy from the controls.
    fn options(&self) -> Options {
        let clear_mode = match self.clear_mode.items().selected_index() {
            Some(1) => ClearMode::OneByOne,
            _ => ClearMode::AllFirst,
        };
        Options {
            parallel: self.method_choice.selected_index() == Some(1),
            clear: self.wants_clear().then_some(clear_mode),
        }
    }

    /// Shows an error and returns `true` if the source overlaps any of the destination drives.
    fn reject_same_drive(&self, source: Option<&Source>, drives: &[char]) -> AnyResult<bool> {
        let same = source.is_some_and(|source| source.conflicts_with_drives(drives));
        if same {
            self.error("Set Destination Drive Error", messages::SAME_DRIVE_ERROR)?;
        }
        Ok(same)
    }

    /// Reads the manually entered letters. Returns `None` if they include the source drive.
    fn process_manual_input(&self) -> AnyResult<Option<Vec<char>>> {
        // "Process" also works before a source is entered.
        let source = Source::from_input(&text::read(self.source.hwnd())?).ok();
        let drives = drives::parse_manual_input(&text::read(self.manual.input.hwnd())?);
        if self.reject_same_drive(source.as_ref(), &drives)? {
            return Ok(None);
        }
        self.manual
            .accepted
            .set_text(&drives::format_list(&drives))?;
        self.manual
            .warning
            .set_text(drives::manual_c_drive_warning(&drives))?;
        Ok(Some(drives))
    }

    /// Reads the destination drives from the visible pane. Returns `None` if they include the
    /// source drive.
    fn destinations(&self, source: &Source) -> AnyResult<Option<Vec<char>>> {
        let drives = match self.pane_choice.selected_index() {
            Some(2) => return self.process_manual_input(),
            Some(1) => self.lists.chosen()?,
            _ => self.check_boxes.checked(),
        };
        Ok((!self.reject_same_drive(Some(source), &drives)?).then_some(drives))
    }

    /// Generates the script and shows it in the preview.
    fn apply(&self) -> AnyResult<()> {
        let source = match Source::from_input(&text::read(self.source.hwnd())?) {
            Ok(source) => source,
            Err(SourceError::Empty) => {
                return self.error("Source Path Empty", messages::SOURCE_EMPTY_ERROR);
            }
            Err(SourceError::Invalid) => {
                return self.error("Source Path Invalid", messages::SOURCE_INVALID_ERROR);
            }
        };
        let Some(drives) = self.destinations(&source)? else {
            return Ok(());
        };
        if drives.is_empty() {
            return self.error("No Destination Drives", messages::NO_DRIVES_ERROR);
        }
        let job = Job {
            source,
            drives,
            options: self.options(),
        };
        tracing::info!(
            source = job.source.path(),
            drives = job.drives.iter().collect::<String>(),
            parallel = job.options.parallel,
            clear = ?job.options.clear,
            "script generated"
        );
        self.set_applied(Some(job))
    }

    fn set_applied(&self, job: Option<Job>) -> AnyResult<()> {
        *self.applied.borrow_mut() = job;
        self.show_script()
    }

    /// Shows exactly what would be saved or run.
    fn show_script(&self) -> AnyResult<()> {
        let batch_name = self.batch_name()?;
        let job = self.applied.borrow().clone();
        let script = job.map(|job| job.script(batch_name.as_deref()));
        self.preview.set_text(&script.unwrap_or_default())?;
        Ok(())
    }

    /// Returns the name of the batch number file, or `None` if it is not wanted.
    fn batch_name(&self) -> SysResult<Option<String>> {
        if !self.use_batch_number.is_checked() {
            return Ok(None);
        }
        Ok(Some(text::read(self.batch_name.hwnd())?.trim().to_owned()))
    }

    /// Puts everything on the left back to its defaults and empties the preview.
    fn clear_all(&self) -> AnyResult<()> {
        self.source.set_text("")?;

        self.clear_choice[0].select(false);
        self.clear_choice[1].select(true);
        self.enable_clear_mode();
        self.clear_mode.items().select(Some(0));

        self.method_choice[0].select(true);
        self.method_choice[1].select(false);

        self.lists.reset()?;
        self.manual.reset()?;
        self.check_boxes.deselect_all()?;
        self.set_applied(None)
    }

    /// Returns what the preview shows. Shows an error and returns `None` if it cannot be used.
    ///
    /// Drive letters can change after "Apply", for example if a USB drive is replaced, so this checks
    /// once more that the source is not on a destination drive.
    fn output(&self) -> AnyResult<Option<Output>> {
        let Some(job) = self.applied.borrow().clone() else {
            self.error("Preview Empty", messages::PREVIEW_EMPTY_ERROR)?;
            return Ok(None);
        };
        if self.reject_same_drive(Some(&job.source), &job.drives)? {
            return Ok(None);
        }
        let batch_name = self.batch_name()?;
        if batch_name
            .as_deref()
            .is_some_and(|name| !job.accepts_batch_name(name))
        {
            self.error("Batch Number File Name", messages::BATCH_NAME_ERROR)?;
            return Ok(None);
        }
        Ok(Some(Output {
            script: job.script(batch_name.as_deref()),
            targets_c_drive: drives::contains_c_drive(&job.drives),
            drives: job.drives,
        }))
    }

    fn save(&self) -> AnyResult<()> {
        let Some(output) = self.output()? else {
            return Ok(());
        };
        if output.targets_c_drive
            && !self.confirm("C: Drive Detected!", messages::C_DRIVE_EXPORT_WARNING)?
        {
            return Ok(());
        }
        if let Some(path) = file_dialogs::pick_save_path(self.window.hwnd())? {
            files::export(Path::new(&path), &output.script)
                .map_err(|error| format!("Could not save {path}: {error}"))?;
            tracing::info!(path, "script saved");
        }
        Ok(())
    }

    fn run(&self) -> AnyResult<()> {
        let Some(output) = self.output()? else {
            return Ok(());
        };
        if !self.confirm("Instant CMD Run", messages::RUN_WARNING)? {
            return Ok(());
        }
        if output.targets_c_drive
            && !self.confirm("C: Drive Detected!", messages::C_DRIVE_RUN_WARNING)?
        {
            return Ok(());
        }
        let base = files::data_dir(&output.drives);
        tracing::info!(folder = %base.display(), "running script");
        match files::run(&base, &output.script) {
            Ok(path) => {
                tracing::info!(path = %path.display(), "script started");
                Ok(())
            }
            Err(error) => {
                tracing::error!(?error, "script not started");
                let log = logging::path().map_or_else(String::new, |path| {
                    format!("\n\nDetails were saved in {}", path.display())
                });
                self.error(
                    "An error occurred",
                    &format!("{}\n\n{error}{log}", messages::RUN_ERROR),
                )
            }
        }
    }
}
