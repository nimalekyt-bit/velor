use std::path::PathBuf;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FILEMUSTEXIST, FOS_OVERWRITEPROMPT, FileOpenDialog, FileSaveDialog, IFileOpenDialog,
    IFileSaveDialog, SIGDN_FILESYSPATH,
};
use windows::core::{HSTRING, w};

#[must_use]
pub fn pick_velortheme_open_file() -> Option<PathBuf> {
    // SAFETY: Standard Shell FileOpenDialog on apartment thread, freeing returned CoTaskMem path.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        let filter = [COMDLG_FILTERSPEC {
            pszName: w!("Velor Theme (*.velortheme)"),
            pszSpec: w!("*.velortheme"),
        }];
        let _ = dialog.SetFileTypes(&filter);
        let _ = dialog.SetOptions(FOS_FILEMUSTEXIST);
        if dialog.Show(None).is_err() {
            return None;
        }
        let item = dialog.GetResult().ok()?;
        let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path_str = pwstr.to_string().ok();
        CoTaskMemFree(Some(pwstr.0.cast()));
        path_str.map(PathBuf::from)
    }
}

#[must_use]
pub fn pick_velortheme_save_file(default_name: &str) -> Option<PathBuf> {
    // SAFETY: Standard Shell FileSaveDialog on apartment thread, freeing returned CoTaskMem path.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL).ok()?;
        let filter = [COMDLG_FILTERSPEC {
            pszName: w!("Velor Theme (*.velortheme)"),
            pszSpec: w!("*.velortheme"),
        }];
        let _ = dialog.SetFileTypes(&filter);
        let _ = dialog.SetDefaultExtension(w!("velortheme"));
        let _ = dialog.SetOptions(FOS_OVERWRITEPROMPT);
        let fname = HSTRING::from(default_name);
        let _ = dialog.SetFileName(&fname);
        if dialog.Show(None).is_err() {
            return None;
        }
        let item = dialog.GetResult().ok()?;
        let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path_str = pwstr.to_string().ok();
        CoTaskMemFree(Some(pwstr.0.cast()));
        path_str.map(PathBuf::from)
    }
}
