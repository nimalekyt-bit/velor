//! Shell-resolved folders and copy-only OLE file drags. No clipboard mutation.
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{
    BOOL, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{
    DROPEFFECT, DROPEFFECT_COPY, IDropSource, IDropSource_Impl, OleInitialize, OleUninitialize,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::{
    BHID_DataObject, FOLDERID_Desktop, FOLDERID_Downloads, FOLDERID_Screenshots, IShellItem,
    KF_FLAG_DEFAULT, SHCreateItemFromParsingName, SHDoDragDrop, SHGetKnownFolderPath,
};
use windows::core::{GUID, PCWSTR};
use windows::core::{HRESULT, implement};

pub enum Folder {
    Downloads,
    Screenshots,
    Desktop,
}

pub fn known_folder(folder: Folder) -> Option<PathBuf> {
    let id: GUID = match folder {
        Folder::Downloads => FOLDERID_Downloads,
        Folder::Screenshots => FOLDERID_Screenshots,
        Folder::Desktop => FOLDERID_Desktop,
    };
    // SAFETY: the shell allocates a terminated string, released with CoTaskMemFree.
    unsafe {
        let path = SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None).ok()?;
        let result = path.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(path.0.cast()));
        result
    }
}

/// A separate STA keeps the shell's modal OLE loop off Velor's rendering thread.
pub fn drag_file(path: &Path) -> std::io::Result<()> {
    let path = path.to_owned();
    std::thread::Builder::new()
        .name("stack-file-drag".into())
        .spawn(move || {
            // SAFETY: all shell objects are created, used and released on this STA.
            unsafe {
                if OleInitialize(None).is_err() {
                    return;
                }
                let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
                if let Ok(item) =
                    SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(wide.as_ptr()), None)
                    && let Ok(data) = item.BindToHandler::<_, IDataObject>(None, &BHID_DataObject)
                {
                    let source: IDropSource = FileDropSource.into();
                    let _ = SHDoDragDrop(None, &data, &source, DROPEFFECT_COPY);
                }
                OleUninitialize();
            }
        })
        .map(|_| ())
}

#[implement(IDropSource)]
struct FileDropSource;
fn continue_drag(escape: bool, left_button: bool) -> HRESULT {
    if escape {
        DRAGDROP_S_CANCEL
    } else if !left_button {
        DRAGDROP_S_DROP
    } else {
        HRESULT(0)
    }
}
impl IDropSource_Impl for FileDropSource_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        continue_drag(escape.as_bool(), keys.contains(MK_LBUTTON))
    }
    fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drag_cancels_on_escape_and_drops_only_on_button_release() {
        assert_eq!(continue_drag(true, true), DRAGDROP_S_CANCEL);
        assert_eq!(continue_drag(true, false), DRAGDROP_S_CANCEL);
        assert_eq!(continue_drag(false, false), DRAGDROP_S_DROP);
        assert_eq!(continue_drag(false, true), HRESULT(0));
    }
}
