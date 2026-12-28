use core_types::{MonitorId, PhysicalRect};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::UI::Shell::{QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, WS_CAPTION, WS_POPUP, WS_THICKFRAME,
};

use crate::rules::{GameRuleDecision, ProcessRules};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FullscreenSignal {
    pub active: bool,
    pub exclusive: bool,
    pub monitor: Option<MonitorId>,
    pub process_name: Option<String>,
}

#[must_use]
pub fn detect_fullscreen_signal(rules: &ProcessRules) -> FullscreenSignal {
    let Some(hwnd) = active_non_shell_hwnd() else {
        return FullscreenSignal {
            active: false,
            exclusive: false,
            monitor: None,
            process_name: None,
        };
    };

    let proc_name = foreground_process_name(hwnd);
    let hmon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let mon_id = MonitorId(hmon.0 as usize as u64);

    if let Some(ref name) = proc_name {
        match rules.evaluate(name) {
            GameRuleDecision::ForceIgnore => {
                return FullscreenSignal {
                    active: false,
                    exclusive: false,
                    monitor: None,
                    process_name: Some(name.clone()),
                };
            }
            GameRuleDecision::ForcePause => {
                return FullscreenSignal {
                    active: true,
                    exclusive: true,
                    monitor: Some(mon_id),
                    process_name: Some(name.clone()),
                };
            }
            GameRuleDecision::Auto => {}
        }
    }

    let is_d3d_fse =
        unsafe { SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN) };
    let active = is_d3d_fse || check_borderless_rect(hwnd, hmon);

    FullscreenSignal {
        active,
        exclusive: is_d3d_fse,
        monitor: active.then_some(mon_id),
        process_name: proc_name,
    }
}

fn active_non_shell_hwnd() -> Option<HWND> {
    // SAFETY: Standard Win32 foreground window and class-name query.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() || IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
            return None;
        }
        let mut cls = [0_u16; 64];
        let cls_len = GetClassNameW(hwnd, &mut cls) as usize;
        let class_name = String::from_utf16_lossy(&cls[..cls_len]);
        if matches!(class_name.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
            return None;
        }
        Some(hwnd)
    }
}

pub(super) fn foreground_process_name(hwnd: HWND) -> Option<String> {
    let mut pid = 0_u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    win_platform::uipi_access::query_process_image_path(pid).and_then(|p| {
        std::path::Path::new(&p)
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_owned)
    })
}

pub(super) fn check_borderless_rect(hwnd: HWND, hmon: HMONITOR) -> bool {
    let mut win_rect = RECT::default();
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: Standard rect and monitor info queries on valid HWND/HMONITOR.
    unsafe {
        if GetWindowRect(hwnd, &mut win_rect).is_err() || !GetMonitorInfoW(hmon, &mut mi).as_bool()
        {
            return false;
        }
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        is_borderless_fullscreen(
            PhysicalRect {
                left: win_rect.left,
                top: win_rect.top,
                right: win_rect.right,
                bottom: win_rect.bottom,
            },
            PhysicalRect {
                left: mi.rcMonitor.left,
                top: mi.rcMonitor.top,
                right: mi.rcMonitor.right,
                bottom: mi.rcMonitor.bottom,
            },
            style,
        )
    }
}

#[must_use]
pub const fn is_borderless_fullscreen(
    window: PhysicalRect,
    monitor: PhysicalRect,
    style: u32,
) -> bool {
    let covers = window.left <= monitor.left
        && window.top <= monitor.top
        && window.right >= monitor.right
        && window.bottom >= monitor.bottom;
    let borderless = (style & WS_POPUP.0) != 0 || (style & (WS_CAPTION.0 | WS_THICKFRAME.0)) == 0;
    covers && borderless
}
