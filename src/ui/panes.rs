//! The three panes for choosing the destination drives.

use winsafe::{AnyResult, NMCUSTOMDRAW, RECT, SysResult, co, gui, msg, prelude::*};

use super::{
    layout::{Layout, TextBox},
    text, theme,
};
use crate::{drives, messages};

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

/// "Checkboxes" pane.
pub(super) struct CheckBoxPane {
    pub(super) panel: gui::WindowControl,
    /// In alphabetical order.
    boxes: Vec<(char, gui::CheckBox)>,
    pub(super) c_drive: gui::CheckBox,
    pub(super) select_all: gui::Button,
    pub(super) deselect_all: gui::Button,
    warning: gui::Edit,
}

/// "List" pane.
pub(super) struct ListPane {
    pub(super) panel: gui::WindowControl,
    available: gui::ListBox,
    chosen: gui::ListBox,
    pub(super) select: gui::Button,
    pub(super) remove: gui::Button,
    pub(super) reset: gui::Button,
    pub(super) hint: gui::Label,
    warning: gui::Edit,
}

/// "Manual" pane.
pub(super) struct ManualPane {
    pub(super) panel: gui::WindowControl,
    pub(super) input_label: gui::Label,
    pub(super) input: gui::Edit,
    pub(super) accepted: gui::Edit,
    pub(super) process: gui::Button,
    pub(super) reset: gui::Button,
    pub(super) warning: gui::Edit,
}

impl CheckBoxPane {
    pub(super) fn new(panel: gui::WindowControl) -> Self {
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
        let (_, c_drive) = boxes
            .iter()
            .find(|&&(letter, _)| letter == 'C')
            .expect("every letter has a checkbox");
        let c_drive = c_drive.clone();
        highlight_if_checked(&c_drive);
        let select_all = area.button("Select All", (221, 69, 80, 25));
        let deselect_all = area.button("Deselect All", (221, 108, 80, 25));
        handle_colors(&panel, &warning);
        Self {
            panel,
            boxes,
            c_drive,
            select_all,
            deselect_all,
            warning,
        }
    }

    pub(super) fn checked(&self) -> Vec<char> {
        self.boxes
            .iter()
            .filter(|(_, check_box)| check_box.is_checked())
            .map(|&(letter, _)| letter)
            .collect()
    }

    /// Checks all letters except A, B and C, which are unlikely to be USB drives.
    pub(super) fn select_all(&self) {
        for (letter, check_box) in &self.boxes {
            if !matches!(letter, 'A'..='C') {
                check_box.set_check(true);
            }
        }
    }

    pub(super) fn deselect_all(&self) -> AnyResult<()> {
        for (_, check_box) in &self.boxes {
            check_box.set_check(false);
        }
        Ok(self.update_warning()?)
    }

    /// Shows or hides the `C:` warning, and repaints the checkbox in the matching colour.
    pub(super) fn update_warning(&self) -> SysResult<()> {
        self.c_drive.hwnd().InvalidateRect(None, true)?;
        self.warning.set_text(drives::c_drive_warning(
            &self.checked(),
            messages::C_DRIVE_SELECTED,
        ))
    }
}

impl ListPane {
    pub(super) fn new(panel: gui::WindowControl) -> Self {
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
        handle_colors(&panel, &warning);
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

    pub(super) fn chosen(&self) -> SysResult<Vec<char>> {
        let labels = self.chosen.items().iter()?.collect::<SysResult<Vec<_>>>()?;
        Ok(drives::from_labels(&labels))
    }

    /// Replaces the destination drives with the selected source drives.
    pub(super) fn select(&self) -> AnyResult<()> {
        let labels = self
            .available
            .items()
            .iter_selected()?
            .map(|item| item.map(|(_, label)| label))
            .collect::<SysResult<Vec<_>>>()?;
        self.warning.set_text(drives::c_drive_warning(
            &drives::from_labels(&labels),
            messages::C_DRIVE_SELECTED,
        ))?;
        self.chosen.items().delete_all();
        self.chosen.items().add(&labels)?;
        Ok(())
    }

    /// Removes the selected destination drives. The `C:` warning stays, to be on the safe side.
    pub(super) fn remove(&self) -> AnyResult<()> {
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

    pub(super) fn reset(&self) -> AnyResult<()> {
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
    pub(super) fn new(panel: gui::WindowControl) -> Self {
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
        handle_colors(&panel, &warning);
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

    pub(super) fn reset(&self) -> AnyResult<()> {
        for text_box in [&self.accepted, &self.input, &self.warning] {
            text_box.set_text("")?;
        }
        Ok(())
    }
}

/// Paints a pane white and its warning red.
fn handle_colors(panel: &gui::WindowControl, warning: &gui::Edit) {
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

/// Shows the text of a checkbox in red while it is checked.
fn highlight_if_checked(check_box: &gui::CheckBox) {
    let drawn = check_box.clone();
    check_box.on().nm_custom_draw(move |p| {
        if p.dwDrawStage != co::CDDS::PREPAINT || !drawn.is_checked() {
            return Ok(co::CDRF::DODEFAULT);
        }
        draw_red_caption(&drawn, p)?;
        Ok(co::CDRF::SKIPDEFAULT)
    });
}

/// Draws the text of a checkbox in red. Themed checkboxes ignore the usual text colour.
fn draw_red_caption(check_box: &gui::CheckBox, p: &NMCUSTOMDRAW) -> AnyResult<()> {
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
