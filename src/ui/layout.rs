//! Creates controls at fixed positions, like SWT's `setBounds`.

use winsafe::{co, gui, prelude::*};

use super::scale;

/// Left, top, width and height in pixels at 100% scaling.
pub(super) type Bounds = (i32, i32, i32, i32);

/// Creates controls on `parent`, with positions relative to `origin`.
///
/// Group boxes are not parents of their controls, because they would swallow the notifications.
/// Instead, `origin` is the position of the group box, and the group box is created last so that
/// it lies behind its controls.
pub(super) struct Layout<'a, P> {
    parent: &'a P,
    origin: (i32, i32),
}

/// Appearance of a text box.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TextBox {
    /// One line with a border, editable.
    Input,
    /// One line that looks like a label.
    Caption,
    /// Word-wrapped and read-only, without a border.
    Message,
    /// Word-wrapped and read-only, with a border.
    BorderedMessage,
    /// Word-wrapped and read-only, with a vertical scroll bar.
    ScrollingMessage,
    /// Read-only lines with a border and a vertical scroll bar.
    Lines,
    /// Read-only lines with a border and both scroll bars.
    Script,
}

impl<'a, P: GuiParent + 'static> Layout<'a, P> {
    pub(super) const fn new(parent: &'a P, origin: (i32, i32)) -> Self {
        Self { parent, origin }
    }

    fn position(&self, bounds: Bounds) -> (i32, i32) {
        scale::size(self.origin.0 + bounds.0, self.origin.1 + bounds.1)
    }

    /// Size of a checkbox or radio button. The box itself always has the scaling level of Windows.
    fn button_size(bounds: Bounds) -> (i32, i32) {
        let (width, height) = scale::size(bounds.2, bounds.3);
        (width, height.max(gui::dpi_y(13)))
    }

    /// Creates a panel for other controls.
    pub(super) fn panel(&self, bounds: Bounds, border: bool, visible: bool) -> gui::WindowControl {
        let mut style = co::WS::CHILD | co::WS::CLIPSIBLINGS;
        if visible {
            style |= co::WS::VISIBLE;
        }
        let mut ex_style = co::WS_EX::CONTROLPARENT; // lets the Tab key reach the controls inside
        if border {
            ex_style |= co::WS_EX::CLIENTEDGE;
        }
        gui::WindowControl::new(
            self.parent,
            gui::WindowControlOpts {
                position: self.position(bounds),
                size: scale::size(bounds.2, bounds.3),
                style,
                ex_style,
                ..Default::default()
            },
        )
    }

    /// Creates a label that never wraps.
    pub(super) fn label(&self, text: &str, bounds: Bounds) -> gui::Label {
        self.styled_label(text, bounds, co::SS::LEFTNOWORDWRAP)
    }

    pub(super) fn styled_label(&self, text: &str, bounds: Bounds, style: co::SS) -> gui::Label {
        gui::Label::new(
            self.parent,
            gui::LabelOpts {
                text,
                position: self.position(bounds),
                size: scale::size(bounds.2, bounds.3),
                control_style: style | co::SS::NOTIFY, // needed for tooltips
                ..Default::default()
            },
        )
    }

    pub(super) fn text_box(&self, kind: TextBox, text: &str, bounds: Bounds) -> gui::Edit {
        let read_only_lines = co::ES::MULTILINE | co::ES::READONLY;
        let control_style = match kind {
            TextBox::Input => co::ES::AUTOHSCROLL,
            TextBox::Caption => co::ES::AUTOHSCROLL | co::ES::READONLY,
            TextBox::Message | TextBox::BorderedMessage | TextBox::ScrollingMessage => {
                read_only_lines | co::ES::AUTOVSCROLL
            }
            TextBox::Lines | TextBox::Script => {
                read_only_lines | co::ES::AUTOVSCROLL | co::ES::AUTOHSCROLL
            }
        };
        let mut window_style = co::WS::CHILD | co::WS::VISIBLE | co::WS::GROUP;
        if kind != TextBox::Caption {
            window_style |= co::WS::TABSTOP;
        }
        if matches!(
            kind,
            TextBox::ScrollingMessage | TextBox::Lines | TextBox::Script
        ) {
            window_style |= co::WS::VSCROLL;
        }
        if kind == TextBox::Script {
            window_style |= co::WS::HSCROLL;
        }
        let border = !matches!(
            kind,
            TextBox::Caption | TextBox::Message | TextBox::ScrollingMessage
        );
        let (width, height) = scale::size(bounds.2, bounds.3);
        let edit = gui::Edit::new(
            self.parent,
            gui::EditOpts {
                text,
                position: self.position(bounds),
                width,
                height,
                control_style,
                window_style,
                window_ex_style: if border {
                    co::WS_EX::CLIENTEDGE
                } else {
                    co::WS_EX::LEFT
                },
                ..Default::default()
            },
        );
        if control_style.has(co::ES::MULTILINE) {
            // By default these also claim Tab and Esc, which would trap the keyboard focus.
            edit.on_subclass()
                .wm_get_dlg_code(|_| Ok(co::DLGC::WANTARROWS));
        }
        edit
    }

    pub(super) fn button(&self, text: &str, bounds: Bounds) -> gui::Button {
        self.button_with_id(text, bounds, 0)
    }

    /// Creates a button with a fixed control ID, or an automatic one if `ctrl_id` is 0.
    pub(super) fn button_with_id(&self, text: &str, bounds: Bounds, ctrl_id: u16) -> gui::Button {
        let (width, height) = scale::size(bounds.2, bounds.3);
        gui::Button::new(
            self.parent,
            gui::ButtonOpts {
                text,
                position: self.position(bounds),
                width,
                height,
                ctrl_id,
                ..Default::default()
            },
        )
    }

    pub(super) fn check_box(&self, text: &str, bounds: Bounds, checked: bool) -> gui::CheckBox {
        gui::CheckBox::new(
            self.parent,
            gui::CheckBoxOpts {
                text,
                position: self.position(bounds),
                size: Self::button_size(bounds),
                control_style: co::BS::AUTOCHECKBOX,
                check_state: if checked {
                    co::BST::CHECKED
                } else {
                    co::BST::UNCHECKED
                },
                ..Default::default()
            },
        )
    }

    /// Creates mutually exclusive radio buttons.
    pub(super) fn radio_group(
        &self,
        buttons: &[(&str, Bounds)],
        selected: usize,
    ) -> gui::RadioGroup {
        let options: Vec<_> = buttons
            .iter()
            .enumerate()
            .map(|(index, &(text, bounds))| gui::RadioButtonOpts {
                text,
                position: self.position(bounds),
                size: Self::button_size(bounds),
                control_style: co::BS::AUTORADIOBUTTON,
                selected: index == selected,
                ..Default::default()
            })
            .collect();
        gui::RadioGroup::new(self.parent, &options)
    }

    /// Creates a drop-down list with the first item selected. The height follows the font.
    pub(super) fn combo_box(&self, items: &[&str], bounds: Bounds) -> gui::ComboBox {
        gui::ComboBox::new(
            self.parent,
            gui::ComboBoxOpts {
                position: self.position(bounds),
                width: scale::px(bounds.2),
                items,
                selected_item: Some(0),
                ..Default::default()
            },
        )
    }

    /// Creates a list that supports Ctrl and Shift for selecting several items.
    pub(super) fn list_box(&self, items: &[&str], bounds: Bounds) -> gui::ListBox {
        gui::ListBox::new(
            self.parent,
            gui::ListBoxOpts {
                position: self.position(bounds),
                size: scale::size(bounds.2, bounds.3),
                control_style: co::LBS::NOTIFY | co::LBS::NOINTEGRALHEIGHT | co::LBS::EXTENDEDSEL,
                window_style: co::WS::CHILD
                    | co::WS::VISIBLE
                    | co::WS::GROUP
                    | co::WS::TABSTOP
                    | co::WS::VSCROLL,
                window_ex_style: co::WS_EX::CLIENTEDGE,
                items,
                ..Default::default()
            },
        )
    }

    /// Creates a group box. Call this after creating the controls inside it.
    pub(super) fn group_box(&self, title: &str, bounds: Bounds) -> gui::Button {
        let (width, height) = scale::size(bounds.2, bounds.3);
        gui::Button::new(
            self.parent,
            gui::ButtonOpts {
                text: title,
                position: self.position(bounds),
                width,
                height,
                control_style: co::BS::GROUPBOX,
                window_style: co::WS::CHILD | co::WS::VISIBLE | co::WS::CLIPSIBLINGS,
                ..Default::default()
            },
        )
    }
}
