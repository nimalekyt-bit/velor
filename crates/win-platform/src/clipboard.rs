//! Clipboard operations for explicit copy/paste and opt-in, local history.
//! No clipboard operation occurs simply by loading this module.
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GHND, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{CF_DIB, CF_DIBV5, CF_UNICODETEXT};
use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE};
use windows::core::w;

mod dib;
mod watch;
pub use watch::Watch;

const TEXT: u32 = CF_UNICODETEXT.0 as u32;
const MAX_UNITS: usize = 64 * 1024;

#[derive(PartialEq, Eq)]
pub enum Content {
    Text(String),
    /// Top-down premultiplied RGBA for Velor's icon renderer.
    Image {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
}

// A null owner passed to OpenClipboard makes EmptyClipboard set the owner
// to NULL, at which point SetClipboardData may fail. Use a real local HWND.
struct Owner(HWND);

impl Owner {
    fn new() -> Option<Self> {
        // SAFETY: built-in STATIC class, message-only window on the calling thread.
        let hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                None,
                Default::default(),
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                None,
                None,
                None,
            )
        }
        .ok()?;
        Some(Self(hwnd))
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        // SAFETY: created on this thread and never shared or made visible.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

struct Open;

impl Open {
    fn new(hwnd: HWND) -> Option<Self> {
        // SAFETY: hwnd is either null for reading or a local window.
        unsafe { OpenClipboard(hwnd) }.ok()?;
        Some(Self)
    }

    fn data(&self, format: u32, max: usize, truncate: bool) -> Option<Vec<u8>> {
        // SAFETY: called only for HGLOBAL formats while this thread owns
        // the open clipboard. GlobalSize bounds every read, including UTF-16.
        unsafe {
            let mem = HGLOBAL(GetClipboardData(format).ok()?.0);
            let len = GlobalSize(mem);
            if len == 0 || (!truncate && len > max) {
                return None;
            }
            let p = GlobalLock(mem).cast::<u8>();
            if p.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(p, len.min(max)).to_vec();
            let _ = GlobalUnlock(mem);
            Some(bytes)
        }
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: created after one successful OpenClipboard call.
        let _ = unsafe { CloseClipboard() };
    }
}

fn decode_text(bytes: &[u8], strict: bool) -> Option<String> {
    let words = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| u16::from_le_bytes([p[0], p[1]]));
    let units: Vec<_> = words.take_while(|v| *v != 0).collect();
    if strict {
        if units.len() > MAX_UNITS || units.len() == bytes.len() / 2 {
            return None;
        }
        String::from_utf16(&units).ok()
    } else {
        Some(String::from_utf16_lossy(&units))
    }
}

#[must_use]
pub fn read_text() -> Option<String> {
    let clipboard = Open::new(HWND::default())?;
    decode_text(&clipboard.data(TEXT, 8192 * 2, true)?, false)
}

struct Policy {
    exclude: [u32; 4],
    include: u32,
    cloud: u32,
}

impl Policy {
    fn register() -> Option<Self> {
        // SAFETY: registration uses static, nul-terminated format names only.
        let formats = unsafe {
            Self {
                exclude: [
                    RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")),
                    RegisterClipboardFormatW(w!("Clipboard Viewer Ignore")),
                    RegisterClipboardFormatW(w!("ClipboardHistoryIgnore")),
                    RegisterClipboardFormatW(w!("com.agilebits.onepassword")),
                ],
                include: RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory")),
                cloud: RegisterClipboardFormatW(w!("CanUploadToCloudClipboard")),
            }
        };
        (!formats.exclude.contains(&0) && formats.include != 0 && formats.cloud != 0)
            .then_some(formats)
    }

    fn allows(&self, open: &Open) -> bool {
        // The cloud setting only governs uploading in Windows. Here we also
        // treat an explicit opt-out as a reason to skip local collection.
        !self.exclude.iter().any(|&id| available(id))
            && [self.include, self.cloud]
                .into_iter()
                .all(|id| !available(id) || allowed_flag(open.data(id, 4, true).as_deref()))
    }
}

fn available(format: u32) -> bool {
    // SAFETY: querying a registered or predefined clipboard format number.
    unsafe { IsClipboardFormatAvailable(format) }.is_ok()
}

fn allowed_flag(bytes: Option<&[u8]>) -> bool {
    bytes == Some(1u32.to_le_bytes().as_slice())
}

enum Raw {
    Text(Vec<u8>),
    Image(Vec<u8>),
}

impl Raw {
    fn read(open: &Open, policy: &Policy) -> Option<Self> {
        if !policy.allows(open) {
            return None;
        }
        if available(TEXT) {
            return open
                .data(TEXT, (MAX_UNITS + 1) * 2 + 16, false)
                .map(Self::Text);
        }
        for fmt in [CF_DIBV5, CF_DIB] {
            let id = u32::from(fmt.0);
            if available(id)
                && let Some(buf) = open.data(id, dib::MAX_BYTES + 16, false)
            {
                return Some(Self::Image(buf));
            }
        }
        None
    }
    fn decode(self) -> Option<Content> {
        match self {
            Self::Image(buf) => dib::decode(&buf),
            Self::Text(buf) => {
                let text = decode_text(&buf, true)?;
                (!text.trim().is_empty()).then_some(Content::Text(text))
            }
        }
    }
}

struct Payload(HGLOBAL);

impl Payload {
    fn new(bytes: &[u8]) -> Option<Self> {
        // SAFETY: GHND creates movable, zero-initialized storage. The source
        // slice stays live until the copy completes. Drop frees on any error.
        unsafe {
            let mem = Self(GlobalAlloc(GHND, bytes.len()).ok()?);
            let p = GlobalLock(mem.0).cast::<u8>();
            if p.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
            let _ = GlobalUnlock(mem.0);
            Some(mem)
        }
    }
    fn publish(self, format: u32, _open: &Open) -> Option<()> {
        // SAFETY: movable block is unlocked. On success only Windows owns it.
        unsafe { SetClipboardData(format, HANDLE(self.0.0)) }.ok()?;
        std::mem::forget(self);
        Some(())
    }
}

impl Drop for Payload {
    fn drop(&mut self) {
        // SAFETY: ownership was not transferred.
        let _ = unsafe { GlobalFree(self.0) };
    }
}

fn write(format: u32, buf: &[u8], local: bool) -> Option<()> {
    let data = Payload::new(buf)?;
    let flags = if local {
        let p = Policy::register()?;
        Some([
            (p.cloud, Payload::new(&[0; 4])?),
            (p.include, Payload::new(&[0; 4])?),
        ])
    } else {
        None
    };
    let owner = Owner::new()?;
    let open = Open::new(owner.0)?;
    // SAFETY: this thread owns the open clipboard. Prepare all allocations
    // above before replacing anything. Keep restored items local to the PC.
    unsafe { EmptyClipboard() }.ok()?;
    if let Some(flags) = flags {
        for (id, flag) in flags {
            flag.publish(id, &open)?;
        }
    }
    data.publish(format, &open)
}

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain(Some(0))
        .flat_map(u16::to_le_bytes)
        .collect()
}

pub fn copy_text(text: &str) -> bool {
    write(TEXT, &utf16(text), false).is_some()
}

impl Content {
    pub fn restore(&self) -> bool {
        match self {
            Self::Text(text) => write(TEXT, &utf16(text), true).is_some(),
            Self::Image {
                width,
                height,
                rgba,
            } => dib::encode(*width, *height, rgba)
                .and_then(|dib| write(u32::from(CF_DIBV5.0), &dib, true))
                .is_some(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_never_truncates_or_follows_a_missing_terminator() {
        let buf = utf16("Привет 🙂\n");
        assert_eq!(decode_text(&buf, true).as_deref(), Some("Привет 🙂\n"));
        assert!(decode_text(&buf[..buf.len() - 1], true).is_none());
        assert!(decode_text(&[0, 216, 0, 0], true).is_none());
        assert!(decode_text(&utf16(&"x".repeat(MAX_UNITS + 1)), true).is_none());
        assert!(Raw::Text(utf16(" \n ")).decode().is_none());
    }
    #[test]
    fn a_present_marker_must_explicitly_allow_storage() {
        assert!(allowed_flag(Some(&[1, 0, 0, 0])));
        assert!(!allowed_flag(Some(&[0; 4])));
        assert!(!allowed_flag(Some(&[1])));
        assert!(!allowed_flag(None));
    }
}
