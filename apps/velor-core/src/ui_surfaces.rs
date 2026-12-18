use config::ThemeConfig;
use core_types::{LayoutMode, MonitorInfo, PhysicalRect, TaskbarMode};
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
use crate::cli::CliArgs;
use crate::context_menus::{
    apply_popup_action, build_dock_items, build_file_popup_items, build_system_popup_items,
    build_view_popup_items, build_windows_popup_items,
};
use crate::control_center::ControlCenterPopup;
use crate::frame_render::RenderContext;
use crate::glass_popup::GlassPopupMenu;
use crate::onboarding::should_show_onboarding;
use crate::settings_window::SettingsWindow;
use crate::state::VelorAppState;
use crate::top_bar::{TopBarAction, TopBarController, TopZone};
use crate::tray_popover::TrayPopover;

pub struct UiSurfaces {
    pub top_bar: Option<TopBarController>,
    pub popup: Option<GlassPopupMenu>,
    pub control_center: Option<ControlCenterPopup>,
    pub settings: Option<SettingsWindow>,
    pub tray_popover: Option<TrayPopover>,
    pub tray_bridge: SystemTrayBridge,
    pub work_area: WorkAreaReservation,
    pub watchdog_spawned: bool,
}

impl UiSurfaces {
    pub fn new(smoke_test: bool) -> Self {
        Self {
            top_bar: None,
            popup: None,
            control_center: None,
            settings: None,
            tray_popover: None,
            tray_bridge: SystemTrayBridge::start(!smoke_test),
            work_area: WorkAreaReservation::default(),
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

pub fn sync_work_area(
    smoke_test: bool,
    mon: &MonitorInfo,
    guard: &VelorAppState,
    surfaces: &mut UiSurfaces,
) {
    if smoke_test || guard.game_guard_paused {
        return;
    }
    let top_bar_px = if guard.config.layout == LayoutMode::DualBar && !guard.hidden_by_user {
        (30.0 * mon.scale_factor().factor()).round() as i32
    } else {
        0
    };
    let replace = guard.config.taskbar_mode == TaskbarMode::ReplaceWindows;
    if surfaces.work_area.sync(mon.bounds, top_bar_px, replace)
        && let Some(work) = surfaces.work_area.active_rect()
    {
        win_platform::window_tracker::clamp_windows_to_work_area(work, mon.bounds);
    }
}

pub fn cleanup_runtime_files(endpoint_file: &Path, replace_taskbar: bool) {
    let _ = std::fs::remove_file(endpoint_file);
    if replace_taskbar {
        let _ = win_platform::taskbar_hider::restore_explorer_taskbar();
    }
    win_platform::appbar::restore_default_work_area();
}

pub fn ensure_watchdog_spawned(spawned: &mut bool) {
    if *spawned {
        return;
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let wd = dir.join("velor-watchdog.exe");
        if wd.exists()
            && std::process::Command::new(wd)
                .arg("--parent-pid")
                .arg(std::process::id().to_string())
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

    if let Some(ref mut bar) = surfaces.top_bar {
        for act in bar.tick(i18n, time_sec, theme, guard, rctx, smoke_test) {
            match act {
                TopBarAction::OpenMenu(zone, sx, sy) => {
                    let items = match zone {
                        TopZone::File => build_file_popup_items(i18n),
                        TopZone::View => build_view_popup_items(i18n, guard),
                        TopZone::Windows => build_windows_popup_items(i18n, guard),
                        _ => build_system_popup_items(i18n, guard),
                    };
                    surfaces.popup =
                        GlassPopupMenu::open(mon, sx, sy, items, theme, guard, rctx).ok();
                }
                TopBarAction::OpenDockMenu(sx, sy) => {
                    let items = build_dock_items(i18n, guard);
                    surfaces.popup =
                        GlassPopupMenu::open(mon, sx, sy, items, theme, guard, rctx).ok();
                }
                TopBarAction::ToggleControlCenter => {
                    guard.toggle_control_center_requested = true;
                }
                TopBarAction::ToggleTray(anchor_x) => {
                    guard.toggle_tray_requested = Some(anchor_x);
                }
            }
        }
    }

    handle_open_requests(mon, guard, theme, rctx, surfaces);
    step_open_popups(
        dt,
        time_sec,
        locales_dir,
        i18n,
        guard,
        theme,
        rctx,
        surfaces,
    )
}

fn handle_open_requests(
    mon: &MonitorInfo,
    guard: &mut VelorAppState,
    theme: &ThemeConfig,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) {
    if guard.toggle_control_center_requested {
        guard.toggle_control_center_requested = false;
        surfaces.tray_popover = None;
        if surfaces.control_center.is_some() {
            surfaces.control_center = None;
        } else {
            surfaces.control_center = ControlCenterPopup::open(mon, theme, guard, rctx).ok();
        }
    }
    if let Some(anchor_raw) = guard.toggle_tray_requested.take() {
        surfaces.control_center = None;
        if surfaces.tray_popover.is_some() {
            surfaces.tray_popover = None;
        } else {
            let anchor_x = if anchor_raw < 0 {
                mon.bounds.right - (180.0 * mon.scale_factor().factor()) as i32
            } else {
                anchor_raw
            };
            surfaces.tray_popover =
                TrayPopover::open(mon, anchor_x, &surfaces.tray_bridge, guard, rctx).ok();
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
        || surfaces.settings.is_some()
        || surfaces.tray_popover.is_some();
    (any, exit_req)
}
