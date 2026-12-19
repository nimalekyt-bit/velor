use config::ThemeConfig;
use core_types::{LayoutMode, MaterialKind, MonitorInfo, PhysicalRect, TaskbarMode};
use i18n::I18nService;
use plugins_api::UiNode;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::icon_atlas::IconGpuCache;
use render_engine::{
    D2DOverlayRenderer, DCompSurface, GpuDevice, PanelRenderEngine, RenderScheduler,
};
use std::path::{Path, PathBuf};
use tray_widgets::system_tray_bridge::SystemTrayBridge;
use win_platform::appbar::WorkAreaReservation;
use win_platform::window_host::HostWindow;

use crate::autostart::build_autostart_command;
use crate::calendar_popover::CalendarPopover;
use crate::cli::CliArgs;
use crate::context_menus::{
    apply_popup_action, build_dock_items, build_file_popup_items, build_system_popup_items,
    build_view_popup_items, build_windows_popup_items,
};
use crate::control_center::ControlCenterPopup;
use crate::event_dispatch::is_optical;
use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_popup::GlassPopupMenu;
use crate::multi_monitor::MultiMonitorManager;
use crate::onboarding::should_show_onboarding;
use crate::osd_popup::VolumeOsdPopup;
use crate::preview_manager::PreviewManager;
use crate::settings_window::SettingsWindow;
use crate::spotlight::SpotlightPopup;
use crate::state::VelorAppState;
use crate::theme_morph::ThemeMorpher;
use crate::top_bar::{TopBarAction, TopBarController, TopZone};
use crate::tray_popover::TrayPopover;

pub struct UiSurfaces {
    pub top_bar: Option<TopBarController>,
    pub multi_mon: MultiMonitorManager,
    pub previews: PreviewManager,
    pub popup_monitor: Option<MonitorInfo>,
    pub popup: Option<GlassPopupMenu>,
    pub control_center: Option<ControlCenterPopup>,
    pub spotlight: Option<SpotlightPopup>,
    pub calendar: Option<CalendarPopover>,
    pub settings: Option<SettingsWindow>,
    pub tray_popover: Option<TrayPopover>,
    pub volume_osd: VolumeOsdPopup,
    pub theme_morph: ThemeMorpher,
    pub tray_bridge: SystemTrayBridge,
    pub work_area: WorkAreaReservation,
    pub prev_work_sig: Option<(LayoutMode, TaskbarMode, bool, bool)>,
    pub watchdog_spawned: bool,
}

impl UiSurfaces {
    pub fn has_open_overlay(&self) -> bool {
        self.popup.is_some()
            || self.control_center.is_some()
            || self.spotlight.is_some()
            || self.calendar.is_some()
            || self.settings.is_some()
            || self.tray_popover.is_some()
    }

    pub fn new(smoke_test: bool) -> Self {
        Self {
            top_bar: None,
            multi_mon: MultiMonitorManager::new(),
            previews: PreviewManager::new(),
            popup_monitor: None,
            popup: None,
            control_center: None,
            spotlight: None,
            calendar: None,
            settings: None,
            tray_popover: None,
            volume_osd: VolumeOsdPopup::new(),
            theme_morph: ThemeMorpher::new(),
            tray_bridge: SystemTrayBridge::start(!smoke_test),
            work_area: WorkAreaReservation::default(),
            prev_work_sig: None,
            watchdog_spawned: false,
        }
    }
}

pub fn init_render_context(
    gpu: GpuDevice,
    host: &HostWindow,
    monitor: &MonitorInfo,
    bounds: PhysicalRect,
    use_capture: bool,
) -> Result<RenderContext, String> {
    let shader_dir = PathBuf::from("assets/shaders");
    let shader_dir_opt = shader_dir.exists().then_some(shader_dir.as_path());
    let render_engine = PanelRenderEngine::new(&gpu.device, shader_dir_opt)?;
    let overlay = D2DOverlayRenderer::new(&gpu.device).ok();
    let dcomp = DCompSurface::create(&gpu.device, host.hwnd(), bounds)?;
    let capture = DesktopCaptureRoi::new(
        &gpu.device,
        bounds.width().max(1) as u32,
        bounds.height().max(1) as u32,
    )
    .ok();
    Ok(RenderContext {
        gpu,
        dcomp,
        render_engine,
        overlay,
        capture,
        icon_cache: IconGpuCache::new(256),
        scheduler: RenderScheduler::new(monitor.refresh_hz),
        use_capture,
    })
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
            "Velor active | {}x{} @ {}Hz (DPI {}) | theme: {} | {} | Esc: exit",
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

pub fn sync_work_area(smoke_test: bool, guard: &VelorAppState, surfaces: &mut UiSurfaces) {
    if smoke_test || guard.game_guard_paused {
        return;
    }
    let top_bar_enabled = guard.config.layout == LayoutMode::DualBar && !guard.hidden_by_user;
    let replace = guard.config.taskbar_mode == TaskbarMode::ReplaceWindows;
    if surfaces.work_area.sync_monitors(
        top_bar_enabled,
        guard.config.display.multi_monitor_bars,
        replace,
    ) {
        clamp_all_active_monitors(&surfaces.work_area);
    }
}

pub fn clamp_all_active_monitors(work_area: &WorkAreaReservation) {
    for &(work, mon_bounds) in work_area.active_regions() {
        win_platform::window_tracker::clamp_windows_to_work_area(work, mon_bounds);
    }
}

pub fn shutdown_surfaces_and_restore(
    smoke_test: bool,
    state: &std::sync::Arc<std::sync::Mutex<VelorAppState>>,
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

#[allow(clippy::too_many_arguments)]
pub fn step_secondary_surfaces(
    smoke_test: bool,
    locales_dir: &Path,
    i18n: &mut I18nService,
    dt: f32,
    time_sec: f32,
    mon: &MonitorInfo,
    guard: &mut VelorAppState,
    theme: &mut ThemeConfig,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) -> (bool, bool) {
    if guard.config.layout == LayoutMode::DualBar {
        if surfaces.top_bar.is_none() {
            surfaces.top_bar = TopBarController::create(mon, i18n, smoke_test, guard, rctx).ok();
        }
    } else {
        surfaces.top_bar = None;
    }

    if guard.backdrop_refresh_requested {
        guard.backdrop_refresh_requested = false;
        if !rctx.use_capture {
            if let Some(ref mut bar) = surfaces.top_bar {
                bar.refresh_static_capture(&rctx.gpu, guard);
            }
            surfaces.multi_mon.refresh_backdrops(&rctx.gpu, guard);
        }
    }
    if let Some(ref mut bar) = surfaces.top_bar {
        let acts = bar.tick(i18n, dt, time_sec, theme, guard, rctx, smoke_test);
        for act in acts {
            dispatch_top_bar_action(mon, act, i18n, guard, theme, rctx, surfaces);
        }
    }
    let sec_acts = surfaces
        .multi_mon
        .sync_and_tick(smoke_test, i18n, dt, time_sec, guard, theme, rctx);
    for (sec_mon, act) in sec_acts {
        dispatch_top_bar_action(&sec_mon, act, i18n, guard, theme, rctx, surfaces);
    }

    handle_open_requests(mon, i18n, guard, theme, rctx, surfaces);
    let preview_active = surfaces
        .previews
        .tick(smoke_test, dt, time_sec, mon, i18n, guard, theme, rctx);
    let (popups_active, exit_req) = step_open_popups(
        dt,
        time_sec,
        locales_dir,
        i18n,
        guard,
        theme,
        rctx,
        surfaces,
    );
    let osd_active = surfaces
        .volume_osd
        .tick(smoke_test, dt, time_sec, mon, guard, theme, rctx);
    (preview_active || popups_active || osd_active, exit_req)
}

fn dispatch_top_bar_action(
    mon: &MonitorInfo,
    act: TopBarAction,
    i18n: &I18nService,
    guard: &mut VelorAppState,
    theme: &ThemeConfig,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) {
    surfaces.popup_monitor = Some(mon.clone());
    match act {
        TopBarAction::OpenMenu(zone, sx, sy) => {
            dismiss_transient_popups(surfaces);
            let items = match zone {
                TopZone::File => build_file_popup_items(i18n),
                TopZone::View => build_view_popup_items(i18n, guard),
                TopZone::Windows => build_windows_popup_items(i18n, guard),
                _ => build_system_popup_items(i18n, guard),
            };
            surfaces.popup = GlassPopupMenu::open(mon, sx, sy, items, theme, guard, rctx).ok();
        }
        TopBarAction::OpenDockMenu(sx, sy) => {
            dismiss_transient_popups(surfaces);
            let items = build_dock_items(i18n, guard);
            surfaces.popup = GlassPopupMenu::open(mon, sx, sy, items, theme, guard, rctx).ok();
        }
        TopBarAction::ToggleControlCenter => guard.toggle_control_center_requested = true,
        TopBarAction::ToggleSpotlight => guard.toggle_spotlight_requested = true,
        TopBarAction::ToggleCalendar => guard.toggle_calendar_requested = true,
        TopBarAction::ToggleTray(anchor_x) => guard.toggle_tray_requested = Some(anchor_x),
        TopBarAction::DismissPopups => dismiss_all_popups(surfaces),
    }
}

fn dismiss_transient_popups(surfaces: &mut UiSurfaces) {
    if let Some(ref mut p) = surfaces.control_center {
        p.request_close();
    }
    if let Some(ref mut p) = surfaces.spotlight {
        p.request_close();
    }
    if let Some(ref mut p) = surfaces.calendar {
        p.request_close();
    }
    if let Some(ref mut p) = surfaces.tray_popover {
        p.request_close();
    }
}

fn dismiss_all_popups(surfaces: &mut UiSurfaces) {
    dismiss_transient_popups(surfaces);
    if let Some(ref mut p) = surfaces.popup {
        p.request_close();
    }
}

fn handle_open_requests(
    mon: &MonitorInfo,
    i18n: &I18nService,
    guard: &mut VelorAppState,
    theme: &ThemeConfig,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) {
    if guard.dismiss_popups_requested {
        guard.dismiss_popups_requested = false;
        dismiss_all_popups(surfaces);
    }
    let target_mon = surfaces
        .popup_monitor
        .clone()
        .unwrap_or_else(|| mon.clone());
    if guard.toggle_control_center_requested {
        guard.toggle_control_center_requested = false;
        let was = surfaces
            .control_center
            .as_ref()
            .is_some_and(|p| !p.is_closing());
        dismiss_all_popups(surfaces);
        if !was {
            surfaces.control_center =
                ControlCenterPopup::open(&target_mon, theme, guard, rctx).ok();
        }
    }
    if guard.toggle_spotlight_requested {
        guard.toggle_spotlight_requested = false;
        let was = surfaces.spotlight.as_ref().is_some_and(|p| !p.is_closing());
        dismiss_all_popups(surfaces);
        if !was {
            surfaces.spotlight = SpotlightPopup::open(&target_mon, guard, rctx, i18n).ok();
        }
    }
    if guard.toggle_calendar_requested {
        guard.toggle_calendar_requested = false;
        let was = surfaces.calendar.as_ref().is_some_and(|p| !p.is_closing());
        dismiss_all_popups(surfaces);
        if !was {
            surfaces.calendar = CalendarPopover::open(&target_mon, guard, rctx).ok();
        }
    }
    if let Some(anchor_raw) = guard.toggle_tray_requested.take() {
        let was = surfaces
            .tray_popover
            .as_ref()
            .is_some_and(|p| !p.is_closing());
        dismiss_all_popups(surfaces);
        if !was {
            let anchor_x = if anchor_raw < 0 {
                target_mon.bounds.right - (180.0 * target_mon.scale_factor().factor()) as i32
            } else {
                anchor_raw
            };
            surfaces.tray_popover =
                TrayPopover::open(&target_mon, anchor_x, &surfaces.tray_bridge, guard, rctx).ok();
        }
    }
    if guard.open_settings_requested {
        guard.open_settings_requested = false;
        if let Some(ref win) = surfaces.settings {
            win.bring_to_front();
        } else {
            surfaces.settings = SettingsWindow::open(mon, guard, rctx).ok();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn step_open_popups(
    dt: f32,
    time_sec: f32,
    locales_dir: &Path,
    i18n: &mut I18nService,
    guard: &mut VelorAppState,
    theme: &mut ThemeConfig,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) -> (bool, bool) {
    let mut exit_req = false;
    if let Some(ref mut pop) = surfaces.popup {
        let (chosen, closed) = pop.update_and_render(dt, time_sec, theme, guard, rctx);
        if let Some(action) = chosen {
            exit_req |= apply_popup_action(action, guard, theme);
        }
        if closed {
            surfaces.popup = None;
        }
    }
    if let Some(ref mut cc) = surfaces.control_center
        && cc.update_and_render(dt, time_sec, i18n, guard, theme, rctx)
    {
        surfaces.control_center = None;
    }
    if let Some(ref mut sp) = surfaces.spotlight
        && sp.update_and_render(dt, time_sec, i18n, guard, theme, rctx)
    {
        surfaces.spotlight = None;
    }
    if let Some(ref mut cal) = surfaces.calendar
        && cal.update_and_render(dt, time_sec, i18n, guard, theme, rctx)
    {
        surfaces.calendar = None;
    }
    if let Some(ref mut win) = surfaces.settings
        && win.update_and_render(dt, time_sec, locales_dir, i18n, guard, theme, rctx)
    {
        surfaces.settings = None;
    }
    if let Some(ref mut pop) = surfaces.tray_popover
        && pop.update_and_render(
            dt,
            time_sec,
            i18n,
            &surfaces.tray_bridge,
            guard,
            theme,
            rctx,
        )
    {
        surfaces.tray_popover = None;
    }
    let any = surfaces.popup.is_some()
        || surfaces.control_center.is_some()
        || surfaces.spotlight.is_some()
        || surfaces.calendar.is_some()
        || surfaces.settings.is_some()
        || surfaces.tray_popover.is_some();
    (any, exit_req)
}

#[allow(clippy::too_many_arguments)]
pub fn update_bounds_and_capture(
    smoke_test: bool,
    host: &HostWindow,
    material: MaterialKind,
    next_bounds: PhysicalRect,
    mon_bounds: PhysicalRect,
    current_bounds: &mut PhysicalRect,
    guard: &mut VelorAppState,
    rctx: &mut RenderContext,
) {
    let bounds_changed = next_bounds != *current_bounds;
    let force_bg = guard.backdrop_refresh_requested;
    if bounds_changed {
        *current_bounds = next_bounds;
        host.set_bounds(next_bounds);
        let w = next_bounds.width().max(1) as u32;
        let h = next_bounds.height().max(1) as u32;
        let _ = rctx.dcomp.resize(&rctx.gpu.device, w, h);
        if let Some(ref mut cap) = rctx.capture {
            let _ = cap.resize(&rctx.gpu.device, w, h);
        }
        rctx.scheduler.request_redraw();
    }
    if (bounds_changed || force_bg)
        && !rctx.use_capture
        && !smoke_test
        && is_optical(material)
        && let Some(ref mut cap) = rctx.capture
    {
        capture_static_roi(*current_bounds, mon_bounds, cap, &rctx.gpu, guard);
        rctx.scheduler.request_redraw();
    }
    if rctx.use_capture
        && !guard.game_guard_paused
        && let Some(ref mut cap) = rctx.capture
        && cap.try_acquire_roi(&rctx.gpu.device, &rctx.gpu.context, *current_bounds)
    {
        rctx.scheduler.request_redraw();
    }
}
