use config::profiles::resolve_render_profile;
use config::watcher::ConfigWatcher;
use config::{ThemeConfig, VelorConfig, VelorPaths};
use core_types::{MaterialKind, MonitorInfo, PhysicalRect, TaskbarMode};
use diagnostics::SafeModeTracker;
use game_guard::{ProcessRules, detect_fullscreen_signal};
use i18n::I18nService;
use ipc::server::LocalIpcServer;
use physics::layout::{LayoutFrame, LayoutInput, compute_layout};
use plugins_api::UiNode;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::icon_atlas::IconGpuCache;
use render_engine::{DCompSurface, GpuDevice, PanelRenderEngine, RenderScheduler};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use win_platform::power_monitor::query_power_state;
use win_platform::win_event_hook::WinEventWatcher;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::autostart::build_autostart_command;
use crate::cli::CliArgs;
use crate::event_dispatch::{drain_host_events, flush_config_and_hot_reload, is_optical};
use crate::frame_render::{RenderContext, capture_static_roi, render_single_frame};
use crate::ipc_handler::load_active_theme;
use crate::onboarding::should_show_onboarding;
use crate::state::VelorAppState;

pub fn run(
    args: CliArgs,
    mut cfg: VelorConfig,
    paths: VelorPaths,
    i18n: I18nService,
    safe_mode: SafeModeTracker,
) -> i32 {
    if let Some(ref theme) = args.theme {
        cfg.active_theme = theme.clone();
    }
    let power = query_power_state();
    let Ok(gpu) = GpuDevice::create_hardware_preferred(args.gpu_debug, power.on_battery) else {
        tracing::error!("failed to create D3D11 device");
        safe_mode.mark_clean_shutdown();
        return 1;
    };

    let render_profile = resolve_render_profile(cfg.quality_tier, &gpu.probe.snapshot);
    let mut theme = load_active_theme(&cfg, safe_mode.is_safe_mode);
    let exclude_from_capture = (args.live_backdrop || !cfg.screenshot_friendly)
        && render_profile.allow_desktop_duplication
        && is_optical(theme.material);
    let state = Arc::new(Mutex::new(VelorAppState::new(cfg, safe_mode.is_safe_mode)));

    let (primary_monitor, initial_bounds, initial_frame) = compute_initial_geometry(&state);
    let (ev_tx, ev_rx) = std::sync::mpsc::channel();
    let Ok(host) = HostWindow::create(initial_bounds, exclude_from_capture, ev_tx) else {
        tracing::error!("failed to create HostWindow");
        safe_mode.mark_clean_shutdown();
        return 1;
    };

    let Ok(mut rctx) = init_render_context(
        gpu,
        &host,
        &primary_monitor,
        initial_bounds,
        exclude_from_capture,
    ) else {
        tracing::error!("failed to initialize GPU render context");
        safe_mode.mark_clean_shutdown();
        return 1;
    };

    prepare_startup_backdrop(
        args.smoke_test,
        render_profile.allow_desktop_duplication,
        &theme,
        initial_bounds,
        &state,
        &mut rctx,
    );

    let (cfg_tx, cfg_rx) = std::sync::mpsc::channel();
    let _cfg_watcher = ConfigWatcher::watch_dir(&paths.config_dir, cfg_tx).ok();
    let _win_events = WinEventWatcher::install();
    let endpoint_file = paths.data_dir.join("ipc.endpoint");
    let ipc_state = Arc::clone(&state);
    let mut ipc_server = LocalIpcServer::bind_and_spawn(&endpoint_file, move |cmd| {
        crate::ipc_handler::handle_ipc_command(&ipc_state, cmd)
    })
    .ok();

    log_startup_info(&args, &host, &primary_monitor, &state, &theme, &i18n);
    run_event_loop(
        &args,
        &paths,
        &i18n,
        &host,
        &ev_rx,
        Some(&cfg_rx),
        &_win_events,
        &primary_monitor,
        initial_frame,
        initial_bounds,
        &state,
        &mut theme,
        &mut rctx,
    );

    cleanup_on_exit(
        &state,
        &mut ipc_server,
        &endpoint_file,
        &safe_mode,
        &rctx.gpu,
    );
    0
}

fn prepare_startup_backdrop(
    smoke_test: bool,
    allow_dupl: bool,
    theme: &ThemeConfig,
    bounds: PhysicalRect,
    state: &Arc<Mutex<VelorAppState>>,
    rctx: &mut RenderContext,
) {
    if is_optical(theme.material)
        && allow_dupl
        && let Some(ref mut cap) = rctx.capture
        && let Ok(mut guard) = state.lock()
    {
        let _ = cap.try_acquire_roi(&rctx.gpu.device, &rctx.gpu.context, bounds);
        if !cap.has_valid_frame {
            capture_static_roi(bounds, cap, &rctx.gpu, &mut guard);
        }
    }
    if !smoke_test && state.lock().expect("lock").config.taskbar_mode == TaskbarMode::ReplaceWindows
    {
        let _ = win_platform::taskbar_hider::hide_explorer_taskbar();
    }
}

fn init_render_context(
    gpu: GpuDevice,
    host: &HostWindow,
    monitor: &MonitorInfo,
    bounds: PhysicalRect,
    use_capture: bool,
) -> Result<RenderContext, String> {
    let shader_dir = PathBuf::from("assets/shaders");
    let shader_dir_opt = shader_dir.exists().then_some(shader_dir.as_path());
    let render_engine = PanelRenderEngine::new(&gpu.device, shader_dir_opt)?;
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
        capture,
        icon_cache: IconGpuCache::new(128),
        scheduler: RenderScheduler::new(monitor.refresh_hz),
        use_capture,
    })
}

fn compute_initial_geometry(
    state: &Arc<Mutex<VelorAppState>>,
) -> (MonitorInfo, PhysicalRect, LayoutFrame) {
    let guard = state.lock().expect("state lock");
    let mon = guard
        .monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| guard.monitors.first())
        .cloned()
        .expect("at least one monitor present");
    let frame = build_layout_frame(&mon, &guard);
    let abs_rect = frame_to_abs_rect(&mon, &frame);
    (mon, abs_rect, frame)
}

fn frame_to_abs_rect(mon: &MonitorInfo, frame: &LayoutFrame) -> PhysicalRect {
    let phys = frame.surface_bounds.to_physical(mon.scale_factor());
    PhysicalRect {
        left: mon.bounds.left + phys.left,
        top: mon.bounds.top + phys.top,
        right: mon.bounds.left + phys.right,
        bottom: mon.bounds.top + phys.bottom,
    }
}

fn build_layout_frame(mon: &MonitorInfo, guard: &VelorAppState) -> LayoutFrame {
    compute_layout(LayoutInput {
        monitor: mon,
        mode: guard.config.layout,
        position: guard.config.position,
        use_work_area: guard.config.taskbar_mode == TaskbarMode::KeepWindows,
        item_count: guard.apps.len().max(1),
        icon_size_dip: guard.config.icon_size_dip,
        spacing_dip: guard.config.icon_spacing_dip,
        max_content_width_ultrawide: guard.config.display.max_content_width_ultrawide,
        cursor_local_dip: guard.cursor_local_dip,
        magnification_scale: guard.config.magnification_scale,
        magnification_radius_dip: guard.config.magnification_radius_dip,
    })
}

fn log_startup_info(
    args: &CliArgs,
    host: &HostWindow,
    mon: &MonitorInfo,
    state: &Arc<Mutex<VelorAppState>>,
    theme: &ThemeConfig,
    i18n: &I18nService,
) {
    let clock = tray_widgets::clock::read_local_clock();
    let battery = tray_widgets::battery::read_battery_widget();
    let status_node = UiNode::Text(clock.formatted_hm);
    let autostart_cmd = std::env::current_exe()
        .map(|p| build_autostart_command(&p))
        .unwrap_or_default();
    let guard = state.lock().expect("lock");
    tracing::debug!(
        ?status_node,
        battery_pct = ?battery.and_then(|b| b.battery_percent),
        %autostart_cmd,
        "tray & autostart initialized"
    );
    if !args.smoke_test {
        host.show();
        let shot_mode = if args.live_backdrop || !guard.config.screenshot_friendly {
            "live-backdrop"
        } else {
            "screenshot-visible"
        };
        println!(
            "Velor active | {}x{} @ {}Hz (DPI {}) | items: {} (pinned: {}) | theme: {} | {} | RMB: menu | LMB: focus/launch | MMB: new instance | Drop .exe/.lnk to pin | Esc: exit",
            mon.bounds.width(),
            mon.bounds.height(),
            mon.refresh_hz,
            mon.dpi,
            guard.apps.len(),
            guard.pinned_count,
            theme.name,
            shot_mode
        );
        if should_show_onboarding(&guard.config) {
            tracing::info!(title = %i18n.text("onboarding-title"), "first launch ready");
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_event_loop(
    args: &CliArgs,
    paths: &VelorPaths,
    i18n: &I18nService,
    host: &HostWindow,
    ev_rx: &Receiver<HostWindowEvent>,
    cfg_rx: Option<&Receiver<()>>,
    win_events: &WinEventWatcher,
    primary_monitor: &MonitorInfo,
    mut latest_frame: LayoutFrame,
    mut current_bounds: PhysicalRect,
    state: &Arc<Mutex<VelorAppState>>,
    theme: &mut ThemeConfig,
    rctx: &mut RenderContext,
) {
    let mut rules = {
        let gg = &state.lock().expect("lock").config.game_guard;
        ProcessRules {
            force_pause: gg.force_game_processes.clone(),
            force_ignore: gg.ignore_processes.clone(),
        }
    };
    let start_time = Instant::now();
    let mut last_tick = Instant::now();
    let mut last_win_poll = Instant::now();
    let mut last_self_save: Option<Instant> = None;
    let mut frame_counter = 0_u32;

    loop {
        if !host.pump_messages()
            || drain_host_events(
                args.live_backdrop,
                ev_rx,
                host,
                i18n,
                primary_monitor,
                &latest_frame,
                state,
                theme,
                rctx,
            )
        {
            break;
        }

        let now = Instant::now();
        let dt = now
            .duration_since(last_tick)
            .as_secs_f32()
            .clamp(0.001, 0.05);
        last_tick = now;

        let mut guard = state.lock().expect("lock");
        flush_config_and_hot_reload(
            args.live_backdrop,
            paths,
            cfg_rx,
            &mut last_self_save,
            host,
            &mut guard,
            theme,
            &mut rules,
            rctx,
        );
        if step_frame_and_render(
            args,
            &rules,
            now,
            dt,
            start_time,
            &mut last_win_poll,
            win_events,
            host,
            primary_monitor,
            &mut latest_frame,
            &mut current_bounds,
            &mut guard,
            theme,
            rctx,
            &mut frame_counter,
        ) {
            break;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn step_frame_and_render(
    args: &CliArgs,
    rules: &ProcessRules,
    now: Instant,
    dt: f32,
    start_time: Instant,
    last_win_poll: &mut Instant,
    win_events: &WinEventWatcher,
    host: &HostWindow,
    primary_monitor: &MonitorInfo,
    latest_frame: &mut LayoutFrame,
    current_bounds: &mut PhysicalRect,
    guard: &mut VelorAppState,
    theme: &ThemeConfig,
    rctx: &mut RenderContext,
    frame_counter: &mut u32,
) -> bool {
    poll_runtime_signals(rules, now, last_win_poll, win_events, guard, rctx);
    let spring_active = guard.tick_hide_spring(dt);
    *latest_frame = build_layout_frame(primary_monitor, guard);
    let icon_spring_active = guard.sync_icon_springs(latest_frame, dt);
    let next_bounds = frame_to_abs_rect(primary_monitor, latest_frame);
    update_bounds_and_capture(
        args,
        host,
        theme.material,
        next_bounds,
        current_bounds,
        guard,
        rctx,
    );

    let paused_frozen = sync_game_guard_visibility(args.smoke_test, host, guard, rctx);
    let dirty = rctx.capture.as_ref().map_or(0, |c| c.last_dirty_rects);
    if paused_frozen {
        std::thread::sleep(Duration::from_millis(50));
    } else if args.smoke_test
        || rctx.scheduler.update_activity(
            spring_active || icon_spring_active || guard.cursor_local_dip.is_some(),
            dirty,
            guard.cursor_local_dip.is_some(),
            guard.game_guard_paused,
        )
    {
        render_single_frame(
            primary_monitor,
            latest_frame,
            theme,
            start_time.elapsed().as_secs_f32(),
            dt,
            guard,
            rctx,
        );
    } else {
        std::thread::sleep(Duration::from_millis(12));
    }

    *frame_counter += 1;
    if args.smoke_test && *frame_counter >= 3 {
        let summary = guard.perf_metrics(dirty).format_summary();
        tracing::info!(%summary, "smoke-test completed");
        return true;
    }
    false
}

fn poll_runtime_signals(
    rules: &ProcessRules,
    now: Instant,
    last_win_poll: &mut Instant,
    win_events: &WinEventWatcher,
    guard: &mut VelorAppState,
    rctx: &mut RenderContext,
) {
    guard.game_guard_paused =
        guard.config.game_guard.enabled && detect_fullscreen_signal(rules).active;
    if guard.game_guard_paused
        && let Some(ref mut cap) = rctx.capture
    {
        cap.release_for_game_mode();
    }
    let fallback_due = now.duration_since(*last_win_poll).as_millis() >= 2000;
    if (win_events.take_dirty() || fallback_due) && guard.refresh_apps() {
        *last_win_poll = now;
        rctx.scheduler.request_redraw();
    } else if fallback_due {
        *last_win_poll = now;
    }
}

fn sync_game_guard_visibility(
    smoke_test: bool,
    host: &HostWindow,
    guard: &mut VelorAppState,
    rctx: &mut RenderContext,
) -> bool {
    if smoke_test {
        return false;
    }
    if guard.game_guard_paused || guard.hidden_by_user {
        if guard.hide_spring.value <= 0.02 && guard.host_visible {
            host.hide();
            guard.host_visible = false;
        }
        return !guard.host_visible;
    }
    if !guard.host_visible {
        host.show();
        guard.host_visible = true;
        rctx.scheduler.request_redraw();
    }
    false
}

fn sync_surface_bounds(
    host: &HostWindow,
    next_bounds: PhysicalRect,
    current_bounds: &mut PhysicalRect,
    rctx: &mut RenderContext,
) {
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

fn update_bounds_and_capture(
    args: &CliArgs,
    host: &HostWindow,
    material: MaterialKind,
    next_bounds: PhysicalRect,
    current_bounds: &mut PhysicalRect,
    guard: &mut VelorAppState,
    rctx: &mut RenderContext,
) {
    if next_bounds != *current_bounds {
        sync_surface_bounds(host, next_bounds, current_bounds, rctx);
        if !rctx.use_capture
            && !args.smoke_test
            && is_optical(material)
            && let Some(ref mut cap) = rctx.capture
        {
            host.set_exclude_from_capture(true);
            std::thread::sleep(Duration::from_millis(20));
            capture_static_roi(*current_bounds, cap, &rctx.gpu, guard);
            host.set_exclude_from_capture(false);
        }
    }

    if rctx.use_capture
        && !guard.game_guard_paused
        && let Some(ref mut cap) = rctx.capture
        && cap.try_acquire_roi(&rctx.gpu.device, &rctx.gpu.context, *current_bounds)
    {
        rctx.scheduler.request_redraw();
    }
}

fn cleanup_on_exit(
    state: &Arc<Mutex<VelorAppState>>,
    ipc_server: &mut Option<LocalIpcServer>,
    endpoint_file: &PathBuf,
    safe_mode: &SafeModeTracker,
    gpu: &GpuDevice,
) {
    if let Some(srv) = ipc_server {
        srv.shutdown();
    }
    let _ = std::fs::remove_file(endpoint_file);
    if state.lock().expect("lock").config.taskbar_mode == TaskbarMode::ReplaceWindows {
        let _ = win_platform::taskbar_hider::restore_explorer_taskbar();
    }
    safe_mode.mark_clean_shutdown();
    gpu.report_live_objects_if_debug();
}
