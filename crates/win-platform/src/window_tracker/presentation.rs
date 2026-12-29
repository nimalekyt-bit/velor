//! The same window can be inspected by the foreground, monitor-center and
//! smart-hide paths. None of them needs a caption, a screenshot or a pixel read.
use core_types::{MonitorId, PhysicalRect};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetLayeredWindowAttributes, GetWindow,
    GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    LWA_ALPHA, LWA_COLORKEY, WS_CAPTION, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TRANSPARENT, WS_POPUP, WS_THICKFRAME,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layer {
    #[default]
    Opaque,
    Alpha(u8),
    ColorKey,
    PerPixelOrUnknown,
}

fn layer(attributes: Option<(u8, u32)>) -> Layer {
    match attributes {
        None => Layer::PerPixelOrUnknown,
        Some((_, flags)) if flags & LWA_COLORKEY.0 != 0 => Layer::ColorKey,
        Some((alpha, flags)) if flags & LWA_ALPHA.0 != 0 && alpha < 255 => Layer::Alpha(alpha),
        Some(_) => Layer::Opaque,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowFlags {
    pub class: String,
    pub style: u32,
    pub ex_style: u32,
    pub cloaked: bool,
    pub owned: bool,
    pub layer: Layer,
}

impl WindowFlags {
    pub fn shell_or_self(&self, own: bool) -> bool {
        own || matches!(
            self.class.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "VelorDockHostWindow"
                | "VelorLiveDesktopHost"
                | "MultitaskingViewFrame"
                | "TaskSwitcherWnd"
                | "XamlExplorerHostIslandWindow"
                | "Windows.UI.Core.CoreWindow.DesktopWindowXamlSource"
                | "tooltips_class32"
        )
    }

    pub fn overlay(&self, process: &str, covers: bool) -> Option<&'static str> {
        if self.cloaked {
            return Some("cloaked");
        }
        if self.ex_style & (WS_EX_TRANSPARENT.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
            return Some("non-interactive");
        }
        if self.layer != Layer::Opaque {
            return Some("layered-overlay");
        }
        let class = self.class.to_ascii_lowercase();
        if class.contains("splash")
            || class.contains("screenclip")
            || class.contains("snipping")
            || class.contains("lightbox")
            || class.contains("mediaviewer")
            || matches!(
                class.as_str(),
                "photos_appframe" | "photos_viewer" | "photolightweightviewer"
            )
        {
            return Some("transient-class");
        }
        if !covers {
            return None;
        }
        if matches!(
            process,
            "screenclippinghost.exe"
                | "screensketch.exe"
                | "snippingtool.exe"
                | "screenclip.exe"
                | "sharex.exe"
                | "greenshot.exe"
                | "lightshot.exe"
                | "flameshot.exe"
                | "picpick.exe"
                | "snipaste.exe"
                | "microsoft.photos.exe"
                | "photos.exe"
                | "microsoft.photos.legacy.exe"
                | "photoviewer.exe"
                | "imageglass.exe"
                | "i_view64.exe"
                | "i_view32.exe"
                | "telegram.exe"
                | "telegramdesktop.exe"
                | "kotatogram.exe"
                | "ayugram.exe"
                | "discord.exe"
                | "discordptb.exe"
                | "discordcanary.exe"
                | "whatsapp.exe"
                | "signal.exe"
                | "viber.exe"
                | "slack.exe"
                | "ms-teams.exe"
        ) {
            return Some("media-or-capture");
        }
        if class.starts_with("qt")
            && (class.contains("tool")
                || class.contains("popup")
                || class.contains("shadow")
                || class.contains("savebits"))
        {
            return Some("qt-overlay");
        }
        if self.owned && self.style & WS_POPUP.0 != 0 && !self.recognized_player(process) {
            return Some("owned-popup");
        }
        None
    }

    pub fn recognized_player(&self, process: &str) -> bool {
        matches!(
            self.class.as_str(),
            "UnityWndClass"
                | "UnrealWindow"
                | "Valve001"
                | "SDL_app"
                | "SDL3_app"
                | "GLFW30"
                | "Lwjgl"
                | "LWJGL"
                | "MozillaWindowClass"
        ) || matches!(
            process,
            "chrome.exe"
                | "msedge.exe"
                | "firefox.exe"
                | "brave.exe"
                | "vivaldi.exe"
                | "opera.exe"
                | "browser.exe"
                | "vlc.exe"
                | "mpv.exe"
        )
    }
}

pub struct WindowProbe {
    pub hwnd: isize,
    pub pid: u32,
    pub monitor: MonitorId,
    pub window: PhysicalRect,
    pub screen: PhysicalRect,
    pub client_covers: bool,
    pub flags: WindowFlags,
}

fn rect(r: RECT) -> PhysicalRect {
    PhysicalRect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

pub const fn covers(window: PhysicalRect, screen: PhysicalRect) -> bool {
    window.left <= screen.left
        && window.top <= screen.top
        && window.right >= screen.right
        && window.bottom >= screen.bottom
}

pub const fn borderless(window: PhysicalRect, screen: PhysicalRect, style: u32) -> bool {
    covers(window, screen)
        && (style & WS_POPUP.0 != 0 || style & (WS_CAPTION.0 | WS_THICKFRAME.0) == 0)
}

impl WindowProbe {
    pub fn read(hwnd: HWND) -> Option<Self> {
        // SAFETY: all queries use a borrowed window, with caller-owned output buffers.
        unsafe {
            if hwnd.is_invalid() || IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
                return None;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let mut class = [0u16; 256];
            let n = GetClassNameW(hwnd, &mut class) as usize;
            let mut wr = RECT::default();
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if pid == 0
                || n == 0
                || GetWindowRect(hwnd, &mut wr).is_err()
                || !GetMonitorInfoW(monitor, &mut mi).as_bool()
            {
                return None;
            }
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                (&raw mut cloaked).cast(),
                size_of::<u32>() as u32,
            );
            let layer = if ex_style & WS_EX_LAYERED.0 == 0 {
                Layer::Opaque
            } else {
                // UpdateLayeredWindow does not publish a constant alpha. An
                // unreadable layer is not evidence of an opaque presentation.
                let mut alpha = 255;
                let mut flags = Default::default();
                layer(
                    GetLayeredWindowAttributes(hwnd, None, Some(&mut alpha), Some(&mut flags))
                        .ok()
                        .map(|()| (alpha, flags.0)),
                )
            };
            let mut client = RECT::default();
            let mut origin = windows::Win32::Foundation::POINT::default();
            let screen = rect(mi.rcMonitor);
            let client_covers =
                windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client).is_ok()
                    && windows::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut origin).as_bool()
                    && origin.x == screen.left
                    && origin.y == screen.top
                    && client.right == screen.width()
                    && client.bottom == screen.height();
            Some(Self {
                client_covers,
                hwnd: hwnd.0 as isize,
                pid,
                monitor: MonitorId(monitor.0 as usize as u64),
                window: rect(wr),
                screen: rect(mi.rcMonitor),
                flags: WindowFlags {
                    class: String::from_utf16_lossy(&class[..n]),
                    style: GetWindowLongPtrW(hwnd, GWL_STYLE) as u32,
                    ex_style,
                    cloaked: cloaked != 0,
                    owned: GetWindow(hwnd, GW_OWNER).is_ok_and(|owner| !owner.is_invalid()),
                    layer,
                },
            })
        }
    }

    pub fn process_name(&self) -> Option<String> {
        let path = crate::uipi_access::query_process_image_path(self.pid)?;
        Some(
            std::path::Path::new(&path)
                .file_name()?
                .to_str()?
                .to_ascii_lowercase(),
        )
    }

    pub(super) fn transient(&self) -> bool {
        if self.flags.shell_or_self(self.pid == std::process::id()) {
            return true;
        }
        let full = covers(self.window, self.screen);
        let process = full.then(|| self.process_name()).flatten();
        self.flags
            .overlay(process.as_deref().unwrap_or_default(), full)
            .is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layered_windows_need_proven_opacity() {
        assert_eq!(layer(None), Layer::PerPixelOrUnknown);
        assert_eq!(layer(Some((254, LWA_ALPHA.0))), Layer::Alpha(254));
        assert_eq!(
            layer(Some((255, LWA_COLORKEY.0 | LWA_ALPHA.0))),
            Layer::ColorKey
        );
        assert_eq!(layer(Some((255, LWA_ALPHA.0))), Layer::Opaque);
    }
}
