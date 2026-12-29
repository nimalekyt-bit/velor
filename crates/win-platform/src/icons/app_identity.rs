//! Resolve a packaged app's identity independently of its host executable.
//! Window handles here are borrowed; neither the window nor its icon is destroyed.
use super::{ExtractedIconRgba, hicon_extract, pe_extract, win32_extract};
use core_types::WindowId;
use std::path::Path;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GCLP_HICON, GetClassLongPtrW, GetWindowThreadProcessId, ICON_BIG,
    SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_GETICON,
};

// This one kernel32 entry point avoids pulling in the WinRT packaging stack.
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetApplicationUserModelId(process: HANDLE, len: *mut u32, buffer: *mut u16) -> i32;
}

const SETTINGS: &str = r"shell:AppsFolder\windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";

fn packaged_path(hwnd: HWND) -> Option<String> {
    let mut pid = 0;
    let mut buf = [0_u16; 256];
    let mut n = buf.len() as u32;
    // SAFETY: process handle is query-only, the API receives the full writable capacity.
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let result = GetApplicationUserModelId(handle, &mut n, buf.as_mut_ptr());
        let _ = CloseHandle(handle);
        if result != 0 {
            return None;
        }
    }
    let id = String::from_utf16(buf.get(..n.checked_sub(1)? as usize)?).ok()?;
    (id.contains('!') && !id.contains(['\\', '/', '\0'])).then(|| format!(r"shell:AppsFolder\{id}"))
}

fn packaged_app(hwnd: HWND, host: bool) -> Option<String> {
    if host {
        // ApplicationFrameHost owns the frame; the child CoreWindow is the actual app.
        let mut previous = HWND::default();
        for _ in 0..16 {
            // SAFETY: enumerate children of the tracked top-level frame.
            let Ok(child) = (unsafe { FindWindowExW(hwnd, previous, None, None) }) else {
                break;
            };
            if child.is_invalid() || child == previous {
                break;
            }
            if let Some(key) = packaged_path(child) {
                return Some(key);
            }
            previous = child;
        }
    }
    packaged_path(hwnd)
}

fn settings_asset(size: u32) -> Option<ExtractedIconRgba> {
    let root = std::env::var_os("SystemRoot")?;
    let path = Path::new(&root)
        .join(r"ImmersiveControlPanel\images\logo.targetsize-256_altform-unplated.png");
    let n = size.clamp(64, 256);
    let mut pixels = crate::image_decode::decode_image_scaled_rgba(&path, n, n)?;
    pe_extract::premultiply_rgba(&mut pixels);
    Some(ExtractedIconRgba {
        width: n,
        height: n,
        pixels_rgba: pixels,
    })
}

fn usable(image: &ExtractedIconRgba) -> bool {
    image
        .pixels_rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] > 24)
        .nth(7)
        .is_some()
}

fn borrowed_icon(hwnd: HWND, size: u32) -> Option<ExtractedIconRgba> {
    // SAFETY: WM_GETICON returns a borrowed handle. A slow application is bounded.
    unsafe {
        let mut raw = 0usize;
        let _ = SendMessageTimeoutW(
            hwnd,
            WM_GETICON,
            WPARAM(ICON_BIG as usize),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            18,
            Some(&mut raw),
        );
        if raw == 0 {
            raw = GetClassLongPtrW(hwnd, GCLP_HICON);
        }
        hicon_extract::extract_hicon_rgba(raw as isize, size)
    }
}

fn has_detail(icon: &ExtractedIconRgba) -> bool {
    icon.pixels_rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|rgba| rgba[3] > 48)
        .take(2304)
        .count()
        == 2304
}

fn settings_path(name: &str, title: &str) -> bool {
    name.eq_ignore_ascii_case("SystemSettings.exe")
        || (name.eq_ignore_ascii_case("ApplicationFrameHost.exe")
            && (title.eq_ignore_ascii_case("Settings") || title == "Параметры"))
}

pub(super) fn icon(
    path: &str,
    window: Option<WindowId>,
    title: &str,
    size: u32,
) -> Option<ExtractedIconRgba> {
    let name = Path::new(path).file_name()?.to_str()?;
    let host = name.eq_ignore_ascii_case("ApplicationFrameHost.exe");
    let hwnd = window.map(|id| HWND(id.0 as _)).filter(|h| !h.is_invalid());
    let shell = |key: &str| win32_extract::extract_jumbo_icon(key, size).filter(usable);
    if (settings_path(name, title) || path.eq_ignore_ascii_case(SETTINGS))
        && let Some(icon) = settings_asset(size)
            .filter(usable)
            .or_else(|| shell(SETTINGS))
    {
        return Some(icon);
    }
    if let Some(id) = hwnd.and_then(|h| packaged_app(h, host))
        && let Some(icon) = shell(&id)
    {
        return Some(icon);
    }
    if super::lnk_resolver::is_shortcut_file(Path::new(path)) {
        // Respect custom shortcut resources. If the shell only offers a
        // small thumbnail, try the executable without changing the launch path.
        let image = shell(path);
        if image.as_ref().is_some_and(has_detail) {
            return image;
        }
        return super::lnk_resolver::resolve_shortcut_target(Path::new(path))
            .filter(|s| s.to_ascii_lowercase().ends_with(".exe") && !s.starts_with(r"\"))
            .and_then(|target| pe_extract::extract_largest_pe_png_icon(&target, size))
            .filter(usable)
            .or(image);
    }
    pe_extract::extract_largest_pe_png_icon(path, size)
        .filter(usable)
        .or_else(|| {
            // Prefer a detailed shell image over a 16/32px title-bar bitmap.
            // A tiny icon centred on a jumbo transparent canvas is not detailed.
            let shell_icon = shell(path);
            if shell_icon.as_ref().is_some_and(has_detail) {
                return shell_icon;
            }
            hwnd.and_then(|h| borrowed_icon(h, size))
                .filter(usable)
                .or(shell_icon)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_host_never_implies_settings_by_itself() {
        assert!(settings_path("SystemSettings.EXE", ""));
        assert!(settings_path("ApplicationFrameHost.exe", "Параметры"));
        assert!(!settings_path("ApplicationFrameHost.exe", "Calculator"));
        assert!(!settings_path("editor.exe", "Параметры"));
    }
    #[test]
    fn jumbo_canvas_does_not_disguise_small_icon() {
        let mut img = ExtractedIconRgba {
            width: 256,
            height: 256,
            pixels_rgba: vec![0; 256 * 256 * 4],
        };
        img.pixels_rgba[..32 * 32 * 4].fill(255);
        assert!(!has_detail(&img));
        img.pixels_rgba[..96 * 96 * 4].fill(255);
        assert!(has_detail(&img));
    }
    #[test]
    fn transparent_frames_are_not_cached() {
        let blank = ExtractedIconRgba {
            width: 32,
            height: 32,
            pixels_rgba: vec![0; 4096],
        };
        assert!(!usable(&blank));
    }
    #[test]
    fn local_settings_asset_matches_both_hosted_and_direct_icons() {
        let Some(root) = std::env::var_os("SystemRoot") else {
            return;
        };
        if !Path::new(&root)
            .join(r"ImmersiveControlPanel\images\logo.targetsize-256_altform-unplated.png")
            .exists()
        {
            return;
        }
        let asset = settings_asset(128).expect("installed Settings asset must decode");
        assert!(usable(&asset));
        for (path, title) in [
            ("SystemSettings.exe", "Settings"),
            ("ApplicationFrameHost.exe", "Параметры"),
        ] {
            let result = icon(path, None, title, 128).unwrap();
            assert_eq!(asset.pixels_rgba, result.pixels_rgba);
        }
    }
}
