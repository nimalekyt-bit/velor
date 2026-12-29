use config::ThemeConfig;
use core_types::{MonitorInfo, TaskbarMode};
use i18n::I18nService;
use plugins_api::UiNode;
use std::path::Path;
use std::sync::PoisonError;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::cli::CliArgs;
use crate::onboarding::should_show_onboarding;
use crate::state::VelorAppState;
use crate::ui_surfaces::UiSurfaces;

pub fn build_autostart_command(exe_path: &Path) -> String {
    format!("\"{}\"", exe_path.display())
}

pub fn log_startup_info(
    args: &CliArgs,
    mon: &MonitorInfo,
    guard: &VelorAppState,
    theme: &ThemeConfig,
    i18n: &I18nService,
) {
    let clock = tray_widgets::clock::read_local_clock();
    let status_node = UiNode::Text(clock.formatted_hm);
    let autostart_cmd = std::env::current_exe()
        .map(|p| build_autostart_command(&p))
        .unwrap_or_default();
    tracing::debug!(?status_node, %autostart_cmd, "tray & autostart initialized");
    if !args.smoke_test {
        let mode = if guard.config.taskbar_mode == TaskbarMode::ReplaceWindows {
            "macos-replace-taskbar"
        } else {
            "keep-windows-taskbar"
        };
        println!(
            "Velor active | {}x{} @ {}Hz (DPI {}) | theme: {} | {}",
            mon.bounds.width(),
            mon.bounds.height(),
            mon.refresh_hz,
            mon.dpi,
            theme.name,
            mode
        );
        if should_show_onboarding(&guard.config) {
            tracing::info!(title = %i18n.text("onboarding-title"), "first launch ready");
        }
    }
}

pub fn shutdown_surfaces_and_restore(
    smoke_test: bool,
    state: &Arc<Mutex<VelorAppState>>,
    mut surfaces: UiSurfaces,
    endpoint_file: &Path,
) {
    let should_restore = !smoke_test
        && !win_platform::watchdog::revoked()
        && (state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .replacement_ready
            || win_platform::taskbar_hider::was_taskbar_hidden());
    if should_restore {
        surfaces.work_area.disarm();
    }
    let watchdog = surfaces.watchdog.take();
    drop(surfaces);
    if should_restore {
        let _ = win_platform::taskbar_hider::restore_explorer_taskbar();
        win_platform::appbar::restore_default_work_area();
    }
    if let Some(watchdog) = watchdog {
        watchdog.lease.disarm();
    }
    let _ = std::fs::remove_file(endpoint_file);
}

#[derive(Debug, PartialEq, Eq)]
pub struct WorkAreaSignature {
    layout: core_types::LayoutMode,
    taskbar: TaskbarMode,
    hidden: bool,
    extra_bars: bool,
    extra_docks: bool,
    icon_size: u32,
    smart_hide: bool,
    edge: core_types::DockPosition,
}
impl WorkAreaSignature {
    pub fn new(state: &VelorAppState) -> Self {
        let cfg = &state.config;
        Self {
            layout: cfg.layout,
            taskbar: cfg.taskbar_mode,
            hidden: state.hidden_by_user,
            extra_bars: cfg.display.multi_monitor_bars,
            extra_docks: cfg.display.multi_monitor_docks,
            icon_size: cfg.icon_size_dip.to_bits(),
            smart_hide: cfg.smart_autohide,
            edge: cfg.position,
        }
    }
}

// Taskbar visibility and foreground changes are not geometry changes.
// Only a real display change or an incomplete reservation queues work.
#[derive(Default)]
pub struct WorkAreaSchedule {
    topology_at: Option<Instant>,
    retry: bool,
}

impl WorkAreaSchedule {
    pub fn observe(&mut self, now: Instant, topology_changed: bool) {
        if topology_changed {
            self.topology_at = Some(now + Duration::from_millis(400));
        }
    }

    pub fn retry(&mut self) {
        self.retry = true;
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.topology_at
    }

    pub fn reason(
        &self,
        now: Instant,
        layout_changed: bool,
        blocked: bool,
    ) -> Option<&'static str> {
        if blocked {
            return None;
        }
        if layout_changed {
            return Some("layout");
        }
        if let Some(at) = self.topology_at {
            return (now >= at).then_some("topology");
        }
        self.retry.then_some("incomplete-reservation")
    }
}

pub fn sync_work_area(smoke_test: bool, guard: &VelorAppState, surfaces: &mut UiSurfaces) {
    let signature = WorkAreaSignature::new(guard);
    let layout_changed = surfaces.prev_work_sig.as_ref() != Some(&signature);
    let blocked = smoke_test
        || guard.session_locked
        || guard.game_guard_paused
        || (guard.config.taskbar_mode == TaskbarMode::ReplaceWindows && !guard.replacement_ready);
    let Some(reason) = surfaces
        .work_schedule
        .reason(Instant::now(), layout_changed, blocked)
    else {
        return;
    };
    let reason = if surfaces.prev_work_sig.is_none() {
        "initial-or-recovered"
    } else {
        reason
    };
    let top_bar_enabled =
        guard.config.layout == core_types::LayoutMode::DualBar && !guard.hidden_by_user;
    let replace = guard.config.taskbar_mode == TaskbarMode::ReplaceWindows;
    let dock_reserve = if replace && !guard.config.smart_autohide && !guard.hidden_by_user {
        use core_types::{DockPosition, LayoutMode};
        let pos = guard.config.position;
        let size = guard.config.icon_size_dip;
        let horizontal = if pos == DockPosition::Top {
            pos
        } else {
            DockPosition::Bottom
        };
        Some(match guard.config.layout {
            LayoutMode::FullTaskbar => (horizontal, size.min(40.) + 16.),
            LayoutMode::SplitIslands => (horizontal, size.min(42.) + 34.),
            _ => (pos, size + 42.),
        })
    } else {
        None
    };
    let (changed, complete) = surfaces.work_area.sync_monitors(
        top_bar_enabled,
        guard.config.display.multi_monitor_bars,
        replace,
        dock_reserve,
        guard.config.display.multi_monitor_docks && !guard.safe_mode,
        |id| guard.fullscreen_on(id),
    );
    // Remember attempts to avoid per-frame retries. Retry partial failures on the fallback tick.
    surfaces.retry_work_area = !complete;
    tracing::info!(reason, changed, complete, layout=?signature.layout, taskbar=?signature.taskbar,
        edge=?signature.edge, hidden=signature.hidden, smart_hide=signature.smart_hide,
        monitors=guard.monitors.len(), "sync_work_area");
    surfaces.prev_work_sig = Some(signature);
    surfaces.work_schedule = WorkAreaSchedule::default();
    // A topology change or retry may require repairing rcWork. In
    // those cases Windows already owns the placement transition for open apps.
    if changed && layout_changed {
        clamp_all_active_monitors(&surfaces.work_area, guard);
    }
}

fn clamp_all_active_monitors(
    work_area: &win_platform::appbar::WorkAreaReservation,
    guard: &VelorAppState,
) {
    if guard.session_locked
        || (guard.config.taskbar_mode == TaskbarMode::ReplaceWindows && !guard.replacement_ready)
    {
        return;
    }
    for &(work, mon_bounds) in work_area.active_regions() {
        if guard
            .monitors
            .iter()
            .any(|m| m.bounds == mon_bounds && !guard.fullscreen_on(m.id))
        {
            win_platform::window_tracker::clamp_windows_to_work_area(work, mon_bounds);
        }
    }
}

pub const WATCHDOG_PULSE_INTERVAL: Duration = Duration::from_secs(4);

pub struct Watchdog {
    child: std::process::Child,
    lease: win_platform::watchdog::Lease,
    retry_hide_after: Option<Instant>,
    last_pulse: Instant,
}

impl Watchdog {
    pub fn next_pulse(&self) -> Instant {
        self.last_pulse + WATCHDOG_PULSE_INTERVAL
    }

    pub fn needs_pulse(&self, now: Instant) -> bool {
        now >= self.next_pulse()
    }

    fn start() -> Option<Self> {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        let lease = win_platform::watchdog::Lease::create().ok()?;
        let wd = std::env::current_exe()
            .ok()?
            .parent()?
            .join("velor-watchdog.exe");
        let child = Command::new(wd)
            .arg("--parent-pid")
            .arg(std::process::id().to_string())
            .arg("--lease")
            .arg(lease.id())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .spawn()
            .ok()?;
        Some(Self {
            child,
            lease,
            retry_hide_after: None,
            last_pulse: Instant::now(),
        })
    }

    fn status(&mut self) -> win_platform::watchdog::Status {
        self.last_pulse = Instant::now();
        match self.child.try_wait() {
            Ok(None) => self.lease.pulse(),
            _ => win_platform::watchdog::Status::Failed,
        }
    }
}

/// Called from the UI thread at startup, when switching mode and at least once
/// per two seconds, including idle and Game Guard. Never block a frame on launch.
pub fn ensure_watchdog_spawned(
    smoke_test: bool,
    guard: &mut VelorAppState,
    surfaces: &mut UiSurfaces,
) {
    use win_platform::watchdog::Status;
    if smoke_test {
        return;
    }
    if win_platform::watchdog::revoked() {
        surfaces.work_area.disarm();
        guard.replacement_ready = false;
        guard.shutdown_requested = true;
        return;
    }
    if guard.config.taskbar_mode == TaskbarMode::ReplaceWindows && !guard.safe_mode {
        if surfaces.watchdog.is_none() {
            surfaces.watchdog = Watchdog::start();
        }
        match surfaces.watchdog.as_mut().map(Watchdog::status) {
            Some(Status::Starting) => return,
            Some(Status::Ready) => {
                if guard.session_locked || (guard.game_guard_paused && !guard.replacement_ready) {
                    return;
                }
                let Some(watchdog) = surfaces.watchdog.as_mut() else {
                    return;
                };
                if watchdog
                    .retry_hide_after
                    .is_some_and(|t| Instant::now() < t)
                {
                    return;
                }
                let ready = win_platform::taskbar_hider::hide_explorer_taskbar();
                // A partially available Explorer must not cause a hide/restore
                // cycle on every frame. Keep pulsing the lease while waiting.
                watchdog.retry_hide_after =
                    (!ready).then(|| Instant::now() + Duration::from_secs(2));
                if ready != guard.replacement_ready {
                    guard.backdrop_refresh_requested = true;
                }
                guard.replacement_ready = ready;
                if !ready && win_platform::taskbar_hider::was_taskbar_hidden() {
                    // A partial replacement should never leave a monitor without a bar.
                    let _ = win_platform::taskbar_hider::restore_explorer_taskbar();
                    surfaces.work_area.disarm();
                    win_platform::appbar::restore_default_work_area();
                }
                return;
            }
            _ => {
                tracing::warn!("watchdog unavailable or lease revoked, restoring Windows");
                guard.config.taskbar_mode = TaskbarMode::KeepWindows;
                guard.config_dirty = true;
            }
        }
    }
    guard.replacement_ready = false;
    if win_platform::taskbar_hider::was_taskbar_hidden() {
        let _ = win_platform::taskbar_hider::restore_explorer_taskbar();
        surfaces.work_area.disarm();
        win_platform::appbar::restore_default_work_area();
    }
    if let Some(watchdog) = surfaces.watchdog.take() {
        watchdog.lease.disarm();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_overlay_and_taskbar_reveal_never_schedule_a_work_area_write() {
        let mut s = WorkAreaSchedule::default();
        let now = Instant::now();
        for i in 0..20 {
            let t = now + Duration::from_millis(i * 100);
            s.observe(t, false);
            assert_eq!(s.reason(t, false, i % 2 == 0), None);
        }
        assert_eq!(s.reason(now + Duration::from_secs(10), false, false), None);
        assert_eq!(s.reason(now, false, true), None);
        assert_eq!(s.reason(now, true, false), Some("layout"));
    }

    #[test]
    fn actual_topology_change_waits_for_quiet_and_a_free_display() {
        let mut s = WorkAreaSchedule::default();
        let now = Instant::now();
        s.observe(now, true);
        s.observe(now + Duration::from_millis(250), true);
        s.retry();
        assert_eq!(
            s.reason(now + Duration::from_millis(500), false, false),
            None
        );
        assert_eq!(s.reason(now + Duration::from_secs(3), false, true), None);
        assert_eq!(
            s.reason(now + Duration::from_secs(3), false, false),
            Some("topology")
        );
    }
}
