use config::ThemeConfig;
use core_types::{MonitorInfo, TaskbarMode};
use i18n::I18nService;
use plugins_api::UiNode;
use std::path::Path;
use std::sync::{Arc, Mutex};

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
        && (state.lock().expect("lock").config.taskbar_mode == TaskbarMode::ReplaceWindows
            || win_platform::taskbar_hider::was_taskbar_hidden());
    if should_restore {
        surfaces.work_area.disarm();
    }
    drop(surfaces);
    let _ = std::fs::remove_file(endpoint_file);
    if should_restore {
        let _ = win_platform::taskbar_hider::restore_explorer_taskbar();
        win_platform::appbar::restore_default_work_area();
    }
}

pub fn sync_work_area(smoke_test: bool, guard: &VelorAppState, surfaces: &mut UiSurfaces) {
    if smoke_test || guard.game_guard_paused {
        return;
    }
    let top_bar_enabled =
        guard.config.layout == core_types::LayoutMode::DualBar && !guard.hidden_by_user;
    let replace = guard.config.taskbar_mode == TaskbarMode::ReplaceWindows;
    let dock_reserve = if replace && !guard.config.smart_autohide && !guard.hidden_by_user {
        let thickness = guard.config.icon_size_dip + 24.0 + 18.0;
        Some((guard.config.position, thickness))
    } else {
        None
    };
    if surfaces.work_area.sync_monitors(
        top_bar_enabled,
        guard.config.display.multi_monitor_bars,
        replace,
        dock_reserve,
    ) {
        clamp_all_active_monitors(&surfaces.work_area);
    }
}

pub fn clamp_all_active_monitors(work_area: &win_platform::appbar::WorkAreaReservation) {
    for &(work, mon_bounds) in work_area.active_regions() {
        win_platform::window_tracker::clamp_windows_to_work_area(work, mon_bounds);
    }
}

pub fn ensure_watchdog_spawned(spawned: &mut bool) {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    if *spawned {
        return;
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let wd = dir.join("velor-watchdog.exe");
        if !wd.exists() {
            tracing::warn!(path = %wd.display(), "velor-watchdog.exe missing next to velor.exe");
            return;
        }
        if std::process::Command::new(wd)
            .arg("--parent-pid")
            .arg(std::process::id().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
            .spawn()
            .is_ok()
        {
            *spawned = true;
        }
    }
}
