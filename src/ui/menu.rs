//! The menu bar.

use winsafe::{
    AnyResult, HBITMAP, HMENU, IdPos, MENUITEMINFO, MenuItem, co, guard::DeleteObjectGuard, gui,
};

use super::images;

pub(super) const EXIT: u16 = 101;
pub(super) const WIKI: u16 = 102;
pub(super) const ABOUT: u16 = 103;

/// The menu and its icons, which must live as long as the window.
pub(super) struct MenuBar {
    pub menu: HMENU,
    pub icons: Vec<DeleteObjectGuard<HBITMAP>>,
}

pub(super) fn create() -> AnyResult<MenuBar> {
    let file = HMENU::CreatePopupMenu()?;
    file.append_item(&[MenuItem::Entry {
        cmd_id: EXIT,
        text: "Exit",
    }])?;

    let help = HMENU::CreatePopupMenu()?;
    help.append_item(&[
        MenuItem::Entry {
            cmd_id: WIKI,
            text: "Wiki",
        },
        MenuItem::Separator,
        MenuItem::Entry {
            cmd_id: ABOUT,
            text: "About",
        },
    ])?;

    let menu = HMENU::CreateMenu()?;
    menu.append_item(&[
        MenuItem::Submenu {
            submenu: &file,
            text: "File",
        },
        MenuItem::Submenu {
            submenu: &help,
            text: "Help",
        },
    ])?;

    let images: [(&HMENU, u16, &[u8]); 3] = [
        (&file, EXIT, include_bytes!("../../assets/exit.png")),
        (&help, WIKI, include_bytes!("../../assets/wiki.png")),
        (&help, ABOUT, include_bytes!("../../assets/info.png")),
    ];
    let mut icons = Vec::with_capacity(images.len());
    for (menu, id, png) in images {
        let icon = images::load(png, gui::dpi_x(16), false)?;
        let mut info = MENUITEMINFO::default();
        info.fMask = co::MIIM::BITMAP;
        // SAFETY: `MenuBar` keeps the bitmap alive for as long as the menu exists.
        info.hbmpItem = unsafe { icon.raw_copy() };
        menu.SetMenuItemInfo(IdPos::Id(id), &info)?;
        icons.push(icon);
    }
    Ok(MenuBar { menu, icons })
}
