use crate::detector::{check_borderless_rect, foreground_process_name};
use crate::rules::{GameRuleDecision, ProcessRules};
use core_types::{MonitorId, MonitorInfo};
use std::collections::HashSet;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetClassNameW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    WindowFromPoint,
};

#[derive(Debug, Default)]
pub struct GameGuardMonitorState {
    paused_monitors: HashSet<MonitorId>,
    checked: Option<Instant>,
}

impl GameGuardMonitorState {
    /// A fullscreen browser can continue playing on one output when another
    /// receives focus. Sample the top visible window at each display center,
    /// instead of assuming every borderless window in the Z-order is visible.
    pub fn poll(
        &mut self,
        monitors: &[MonitorInfo],
        rules: &ProcessRules,
        now: Instant,
        force: bool,
    ) {
        if monitors.len() < 2 {
            self.clear();
            return;
        }
        if !force
            && self.checked.is_some_and(|last| {
                now.saturating_duration_since(last) < Duration::from_millis(180)
            })
        {
            return;
        }
        self.checked = Some(now);
        self.replace(monitors.iter().filter(|m| covered(m, rules)).map(|m| m.id));
    }

    fn replace(&mut self, ids: impl IntoIterator<Item = MonitorId>) {
        self.paused_monitors.clear();
        self.paused_monitors.extend(ids);
    }

    pub fn set_paused(&mut self, monitor: MonitorId, paused: bool) {
        if paused {
            self.paused_monitors.insert(monitor);
        } else {
            self.paused_monitors.remove(&monitor);
        }
    }

    pub fn clear(&mut self) {
        self.paused_monitors.clear();
        self.checked = None;
    }

    #[must_use]
    pub fn is_paused(&self, monitor: MonitorId) -> bool {
        self.paused_monitors.contains(&monitor)
    }

    #[must_use]
    pub fn any_paused(&self) -> bool {
        !self.paused_monitors.is_empty()
    }
}

fn covered(monitor: &MonitorInfo, rules: &ProcessRules) -> bool {
    let rect = monitor.bounds;
    let center = POINT {
        x: rect.left + rect.width() / 2,
        y: rect.top + rect.height() / 2,
    };
    // SAFETY: inspect only the window visible at this physical desktop point.
    // WindowFromPoint may return a browser child, so inspect its top-level root.
    unsafe {
        let hwnd = GetAncestor(WindowFromPoint(center), GA_ROOT);
        if hwnd.is_invalid() || IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == std::process::id() {
            return false;
        }
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if MonitorId(hmon.0 as usize as u64) != monitor.id || !check_borderless_rect(hwnd, hmon) {
            return false;
        }
        let mut class = [0u16; 96];
        let count = GetClassNameW(hwnd, &mut class) as usize;
        if matches!(
            String::from_utf16_lossy(&class[..count]).as_ref(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return false;
        }
        foreground_process_name(hwnd)
            .is_none_or(|name| rules.evaluate(&name) != GameRuleDecision::ForceIgnore)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn video_does_not_pause_the_free_output_and_exiting_releases_it() {
        let a = MonitorId(7);
        let b = MonitorId(9);
        let mut state = GameGuardMonitorState::default();
        state.replace([a]);
        assert!(state.is_paused(a));
        assert!(!state.is_paused(b));
        state.replace([b]);
        assert!(!state.is_paused(a));
        assert!(state.is_paused(b));
        state.replace([a, b]);
        assert!(state.is_paused(a) && state.is_paused(b));
        state.replace([]);
        assert!(!state.any_paused());
    }
    #[test]
    fn disconnect_and_disable_drop_stale_fullscreen_state() {
        let mut state = GameGuardMonitorState::default();
        state.replace([MonitorId(42)]);
        state.poll(&[], &ProcessRules::default(), Instant::now(), false);
        assert!(!state.any_paused());
        state.replace([MonitorId(7)]);
        state.clear();
        assert!(!state.any_paused());
    }
}
