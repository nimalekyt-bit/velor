use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT,
    SHGetKnownFolderItem, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};

/// Read packaged applications directly from AppsFolder on the index worker.
/// Ordinary desktop shortcuts are indexed separately, preserving launch arguments.
#[must_use]
pub fn packaged_apps() -> Vec<(String, String)> {
    // SAFETY: all shell items are used and released on this worker before COM teardown.
    unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return Vec::new();
        }
        let apps = enumerate().unwrap_or_default();
        CoUninitialize();
        apps
    }
}

fn name(item: &IShellItem, kind: SIGDN) -> Option<String> {
    // SAFETY: GetDisplayName returns a COM-owned NUL-terminated allocation.
    unsafe {
        let ptr = item.GetDisplayName(kind).ok()?;
        let value = ptr.to_string().ok();
        CoTaskMemFree(Some(ptr.0.cast()));
        value
    }
}

fn enumerate() -> windows::core::Result<Vec<(String, String)>> {
    let mut apps = Vec::new();
    // SAFETY: local COM apartment, documented AppsFolder enumerator and one output slot.
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut slot = [None];
            items.Next(&mut slot, None)?;
            let [Some(item)] = slot else { break };
            if let Some(id) = name(&item, SIGDN_PARENTRELATIVEPARSING)
                && id.contains('!')
                && !id.contains(['\\', '/'])
                && let Some(title) = name(&item, SIGDN_NORMALDISPLAY)
                && !title.trim().is_empty()
            {
                apps.push((title, format!(r"shell:AppsFolder\{id}")));
            }
        }
    }
    Ok(apps)
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "reads the current user's installed app catalog"]
    fn read_local_apps() {
        let apps = super::packaged_apps();
        println!("packaged apps: {}", apps.len());
        assert!(apps.iter().all(|(_, id)| id.contains('!')));
    }
}
