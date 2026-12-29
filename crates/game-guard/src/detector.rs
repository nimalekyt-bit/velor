use crate::rules::{GameRuleDecision, ProcessRules};
use core_types::MonitorId;
use win_platform::window_tracker::presentation::{WindowFlags, WindowProbe, covers};
use windows::Win32::UI::Shell::{QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

pub use win_platform::window_tracker::presentation::borderless as is_borderless_fullscreen;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FullscreenSignal {
    pub active: bool,
    pub exclusive: bool,
    pub monitor: Option<MonitorId>,
    pub process_name: Option<String>,
    pub flags: WindowFlags,
    pub reason: &'static str,
    pub(crate) immediate: bool,
    pub(crate) source: isize,
    pub(crate) display: Option<MonitorId>,
}

impl FullscreenSignal {
    pub(crate) fn inactive(reason: &'static str) -> Self {
        Self {
            active: false,
            exclusive: false,
            monitor: None,
            process_name: None,
            flags: WindowFlags::default(),
            reason,
            immediate: false,
            source: 0,
            display: None,
        }
    }
}

#[must_use]
pub fn detect_fullscreen_signal(rules: &ProcessRules) -> FullscreenSignal {
    // SAFETY: the shell hint is global. Only the foreground path can attribute
    // it to an output, never the independent center probe for another display.
    let Some(probe) = WindowProbe::read(unsafe { GetForegroundWindow() }) else {
        return FullscreenSignal::inactive("no-foreground");
    };
    let d3d =
        unsafe { SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN) };
    inspect(probe, rules, d3d, true)
}

pub(crate) fn inspect(
    probe: WindowProbe,
    rules: &ProcessRules,
    d3d: bool,
    foreground: bool,
) -> FullscreenSignal {
    let name = probe.process_name();
    classify(&probe, name, rules, d3d, foreground)
}

pub(crate) fn classify(
    probe: &WindowProbe,
    name: Option<String>,
    rules: &ProcessRules,
    d3d: bool,
    foreground: bool,
) -> FullscreenSignal {
    let f = &probe.flags;
    let exe = name.as_deref().unwrap_or_default();
    let rule = rules.evaluate(exe);
    let full = covers(probe.window, probe.screen);
    let player = f.recognized_player(exe);
    let borderless = is_borderless_fullscreen(probe.window, probe.screen, f.style)
        || (player && probe.client_covers && full);
    let (reason, active, exclusive, immediate) = if f.shell_or_self(probe.pid == std::process::id())
    {
        ("shell-or-self", false, false, false)
    } else if rule == GameRuleDecision::ForceIgnore {
        ("user-ignore", false, false, false)
    } else if f.cloaked {
        ("cloaked", false, false, false)
    } else if rule == GameRuleDecision::ForcePause && (foreground || borderless) {
        ("user-pause", true, true, true)
    } else if let Some(reason) = f.overlay(exe, full) {
        (reason, false, false, false)
    } else if d3d && foreground {
        ("d3d-fullscreen", true, true, true)
    } else if borderless && player {
        ("fullscreen-player", true, false, true)
    } else if borderless {
        ("borderless", true, false, false)
    } else {
        ("windowed", false, false, false)
    };
    FullscreenSignal {
        active,
        exclusive,
        monitor: active.then_some(probe.monitor),
        process_name: name,
        flags: f.clone(),
        reason,
        immediate,
        source: probe.hwnd,
        display: Some(probe.monitor),
    }
}
