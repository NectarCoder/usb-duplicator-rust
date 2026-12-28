//! The "Browse" and "Save as" dialogs.

use winsafe::{
    AnyResult, CoCreateInstance, HWND, HrResult, IBindCtx, IFileOpenDialog, IFileSaveDialog,
    IShellItem, IUnknown, SHCreateItemFromParsingName, co, prelude::*,
};

const START_FOLDER: &str = "C:\\";

/// Asks for a source folder. Returns `None` if the user cancels.
pub(super) fn pick_folder(owner: &HWND) -> AnyResult<Option<String>> {
    let dialog = open_dialog()?;
    dialog.SetTitle("Get Folder Path")?;
    dialog.SetOptions(dialog.GetOptions()? | common_options() | co::FOS::PICKFOLDERS)?;
    show(&dialog, owner)
}

/// Asks for a source file. Returns `None` if the user cancels.
pub(super) fn pick_file(owner: &HWND) -> AnyResult<Option<String>> {
    let dialog = open_dialog()?;
    dialog.SetTitle("Get File Path")?;
    dialog.SetOptions((dialog.GetOptions()? | common_options()) & !co::FOS::FILEMUSTEXIST)?;
    dialog.SetFileTypes(&[("Any File", "*.*"), ("Audio File", "*.mp3")])?;
    show(&dialog, owner)
}

/// Asks where to save the script. Returns `None` if the user cancels.
pub(super) fn pick_save_path(owner: &HWND) -> AnyResult<Option<String>> {
    let dialog: IFileSaveDialog = CoCreateInstance(
        &co::CLSID::FileSaveDialog,
        None::<&IUnknown>,
        co::CLSCTX::INPROC_SERVER,
    )?;
    dialog.SetTitle("Save as...")?;
    dialog.SetOptions(dialog.GetOptions()? | common_options() | co::FOS::OVERWRITEPROMPT)?;
    dialog.SetFileTypes(&[("Batch File", "*.bat"), ("Text File", "*.txt")])?;
    dialog.SetDefaultExtension("")?; // makes the dialog add the extension of the chosen file type
    dialog.SetFileName("Duplication File.bat")?;
    show(&dialog, owner)
}

fn open_dialog() -> HrResult<IFileOpenDialog> {
    CoCreateInstance(
        &co::CLSID::FileOpenDialog,
        None::<&IUnknown>,
        co::CLSCTX::INPROC_SERVER,
    )
}

fn common_options() -> co::FOS {
    co::FOS::FORCEFILESYSTEM | co::FOS::NOCHANGEDIR
}

fn show(dialog: &impl shell_IFileDialog, owner: &HWND) -> AnyResult<Option<String>> {
    // A missing start folder is no reason to fail: the dialog then opens somewhere else.
    if let Ok(folder) = SHCreateItemFromParsingName::<IShellItem>(START_FOLDER, None::<&IBindCtx>) {
        dialog.SetFolder(&folder)?;
    }
    if !dialog.Show(owner)? {
        return Ok(None);
    }
    Ok(Some(
        dialog.GetResult()?.GetDisplayName(co::SIGDN::FILESYSPATH)?,
    ))
}
