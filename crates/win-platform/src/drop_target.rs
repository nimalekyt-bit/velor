use std::cell::Cell;
use std::sync::mpsc::Sender;
use windows::Win32::Foundation::{HWND, POINT, POINTL};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::{FORMATETC, IDataObject, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{
    DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl, OleInitialize,
    RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragFinish, DragQueryFileW, HDROP};
use windows::core::{Result, implement};

use crate::window_host::HostWindowEvent;

const CF_HDROP_FORMAT: u16 = 15;
const DVASPECT_CONTENT: u32 = 1;

#[implement(IDropTarget)]
struct VelorDropTarget {
    hwnd: HWND,
    tx: Sender<HostWindowEvent>,
    has_files: Cell<bool>,
}

impl VelorDropTarget {
    fn to_client(&self, pt: &POINTL) -> (i32, i32) {
        let mut p = POINT { x: pt.x, y: pt.y };
        // SAFETY: Valid HWND and mutable POINT.
        unsafe {
            let _ = ScreenToClient(self.hwnd, &mut p);
        }
        (p.x, p.y)
    }
}

impl IDropTarget_Impl for VelorDropTarget_Impl {
    fn DragEnter(
        &self,
        pdataobj: Option<&IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        let accepts =
            pdataobj.is_some_and(|obj| unsafe { obj.QueryGetData(&hdrop_format()).is_ok() });
        self.has_files.set(accepts);
        let effect = if accepts {
            DROPEFFECT_COPY
        } else {
            DROPEFFECT_NONE
        };
        if !pdweffect.is_null() {
            // SAFETY: Caller supplies writable DROPEFFECT pointer per COM contract.
            unsafe { *pdweffect = effect };
        }
        if accepts {
            let (x, y) = self.to_client(pt);
            let _ = self.tx.send(HostWindowEvent::ExternalDragOver(x, y));
        }
        Ok(())
    }

    fn DragOver(
        &self,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        let accepts = self.has_files.get();
        if !pdweffect.is_null() {
            let eff = if accepts {
                DROPEFFECT_COPY
            } else {
                DROPEFFECT_NONE
            };
            // SAFETY: Caller supplies writable DROPEFFECT pointer.
            unsafe { *pdweffect = eff };
        }
        if accepts {
            let (x, y) = self.to_client(pt);
            let _ = self.tx.send(HostWindowEvent::ExternalDragOver(x, y));
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        self.has_files.set(false);
        let _ = self.tx.send(HostWindowEvent::ExternalDragLeave);
        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: Option<&IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        self.has_files.set(false);
        let Some(obj) = pdataobj else {
            if !pdweffect.is_null() {
                unsafe { *pdweffect = DROPEFFECT_NONE };
            }
            let _ = self.tx.send(HostWindowEvent::ExternalDragLeave);
            return Ok(());
        };
        let fmt = hdrop_format();
        // SAFETY: Valid FORMATETC for CF_HDROP.
        if let Ok(mut medium) = unsafe { obj.GetData(&fmt) } {
            // SAFETY: medium holds an HGLOBAL containing HDROP for TYMED_HGLOBAL.
            let hdrop = HDROP(unsafe { medium.u.hGlobal.0 });
            let paths = collect_hdrop_paths(hdrop);
            // SAFETY: Medium obtained from GetData must be released via ReleaseStgMedium.
            unsafe { ReleaseStgMedium(&mut medium) };
            let (x, y) = self.to_client(pt);
            let _ = self.tx.send(HostWindowEvent::ExternalDrop { paths, x, y });
            if !pdweffect.is_null() {
                unsafe { *pdweffect = DROPEFFECT_COPY };
            }
        } else {
            let _ = self.tx.send(HostWindowEvent::ExternalDragLeave);
            if !pdweffect.is_null() {
                unsafe { *pdweffect = DROPEFFECT_NONE };
            }
        }
        Ok(())
    }
}

fn hdrop_format() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP_FORMAT,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

fn collect_hdrop_paths(hdrop: HDROP) -> Vec<String> {
    let mut paths = Vec::new();
    // SAFETY: Valid HDROP handle queried via DragQueryFileW.
    unsafe {
        let count = DragQueryFileW(hdrop, u32::MAX, None);
        for idx in 0..count {
            let len = DragQueryFileW(hdrop, idx, None) as usize;
            if len > 0 {
                let mut buf = vec![0_u16; len + 1];
                DragQueryFileW(hdrop, idx, Some(&mut buf));
                let s = String::from_utf16_lossy(&buf[..len]);
                if !s.is_empty() {
                    paths.push(s);
                }
            }
        }
    }
    paths
}

pub(crate) unsafe fn collect_dropped_paths(hdrop: HDROP) -> Vec<String> {
    let paths = collect_hdrop_paths(hdrop);
    // SAFETY: Caller hands over ownership of WM_DROPFILES HDROP handle.
    unsafe { DragFinish(hdrop) };
    paths
}

pub fn register_drop_target(hwnd: HWND, tx: Sender<HostWindowEvent>) -> bool {
    // SAFETY: OleInitialize prepares STA COM drag-drop for the window's UI thread.
    unsafe {
        let _ = OleInitialize(None);
        let target: IDropTarget = VelorDropTarget {
            hwnd,
            tx,
            has_files: Cell::new(false),
        }
        .into();
        RegisterDragDrop(hwnd, &target).is_ok()
    }
}

pub fn revoke_drop_target(hwnd: HWND) {
    // SAFETY: Revokes COM IDropTarget before DestroyWindow to ensure 0 COM leaks.
    unsafe {
        let _ = RevokeDragDrop(hwnd);
    }
}
