use config::profiles::resolve_render_profile;
use config::watcher::ConfigWatcher;
use config::{ThemeConfig, VelorConfig, VelorPaths};
use core_types::{LayoutMode, MonitorInfo, PhysicalRect, TaskbarMode};
use diagnostics::SafeModeTracker;
use game_guard::{ProcessRules, detect_fullscreen_signal};
use i18n::I18nService;
use ipc::server::LocalIpcServer;
use physics::layout::{LayoutFrame, LayoutInput, compute_layout};
use render_engine::GpuDevice;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use win_platform::power_monitor::query_power_state;
use win_platform::win_event_hook::WinEventWatcher;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::cli::CliArgs;
use crate::event_dispatch::{drain_host_events, flush_config_and_hot_reload, is_optical};
use crate::frame_render::{RenderContext, capture_static_roi, render_single_frame};
use crate::intellihide::IntelliHideController;
use crate::ipc_handler::load_active_theme;
use crate::state::VelorAppState;
use crate::top_bar::TopBarController;
use crate::ui_surfaces::{
    UiSurfaces, clamp_all_active_monitors, ensure_watchdog_spawned, init_render_context,
    log_startup_info, shutdown_surfaces_and_restore, step_secondary_surfaces, sync_work_area,
    update_bounds_and_capture,
};

pub fn run(
    args: CliArgs,
    mut cfg: VelorConfig,
    paths: VelorPaths,
    mut i18n: I18nService,
    safe_mode: SafeModeTracker,
) -> i32 {
    if !args.smoke_test {
        win_platform::taskbar_hider::install_shutdown_guard();
    }
    args.apply_to_config(&mut cfg);
    let power = query_power_state();
    let Ok(gpu) = GpuDevice::create_hardware_preferred(args.gpu_debug, power.on_battery) else {
        safe_mode.mark_clean_shutdown();
        return 1;
    };
    let render_profile = resolve_render_profile(cfg.quality_tier, &gpu.probe.snapshot);
    let mut theme = load_active_theme(&cfg, safe_mode.is_safe_mode);
    let exclude = (args.live_backdrop || !cfg.screenshot_friendly)
        && render_profile.allow_desktop_duplication
        && is_optical(theme.material);
    let mut app_state = VelorAppState::new(cfg, safe_mode.is_safe_mode, &i18n);
    app_state.open_settings_requested = args.settings;
    let state = Arc::new(Mutex::new(app_state));

    let (mon, initial_bounds, initial_frame) = compute_initial_geometry(&state);
    let (ev_tx, ev_rx) = std::sync::mpsc::channel();
    let Ok(host) = HostWindow::create(initial_bounds, exclude, ev_tx) else {
        safe_mode.mark_clean_shutdown();
        return 1;
    };
    let Ok(mut rctx) = init_render_context(gpu, &host, &mon, initial_bounds, exclude) else {
        safe_mode.mark_clean_shutdown();
        return 1;
    };

    let mut surfaces = UiSurfaces::new(args.smoke_test);
    prepare_startup(
        &args,
        render_profile.allow_desktop_duplication,
        &mon,
        &i18n,
        &theme,
        initial_bounds,
        &state,
        &mut rctx,
        &mut surfaces,
    );
    let (cfg_tx, cfg_rx) = std::sync::mpsc::channel();
    let _cfg_watcher = ConfigWatcher::watch_dir(&paths.config_dir, cfg_tx).ok();
    let win_events = WinEventWatcher::install();
    let endpoint_file = paths.data_dir.join("ipc.endpoint");
    let ipc_state = Arc::clone(&state);
    let mut ipc_server = LocalIpcServer::bind_and_spawn(&endpoint_file, move |cmd| {
        crate::ipc_handler::handle_ipc_command(&ipc_state, cmd)
    })
    .ok();

    if !args.smoke_test {
        host.show();
        host.register_global_hotkeys();
    }
    run_event_loop(
        &args,
        &paths,
        &mut i18n,
        &host,
        &ev_rx,
        Some(&cfg_rx),
        &win_events,
        &mon,
        initial_frame,
        initial_bounds,
        &state,
        &mut theme,
        &mut rctx,
        &mut surfaces,
    );

    if let Some(ref mut srv) = ipc_server {
        srv.shutdown();
    }
    shutdown_surfaces_and_restore(args.smoke_test, &state, surfaces, &endpoint_file);
    safe_mode.mark_clean_shutdown();
    rctx.gpu.report_live_objects_if_debug();
    0
}

#[allow(clippy::too_many_arguments)]
fn prepare_startup(
    args: &CliArgs,
    allow_dupl: bool,
    mon: &MonitorInfo,
    i18n: &I18nService,
    theme: &ThemeConfig,
    bounds: PhysicalRect,
    state: &Arc<Mutex<VelorAppState>>,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) {
    let mut guard = state.lock().expect("lock");
    if is_optical(theme.material)
        && allow_dupl
        && let Some(ref mut cap) = rctx.capture
    {
        let _ = cap.try_acquire_roi(&rctx.gpu.device, &rctx.gpu.context, bounds);
        if !cap.has_valid_frame {
            capture_static_roi(bounds, mon.bounds, cap, &rctx.gpu, &mut guard);
        }
    }
    if guard.config.layout == LayoutMode::DualBar {
        surfaces.top_bar =
            TopBarController::create(mon, i18n, args.smoke_test, &mut guard, rctx).ok();
    }
    if !args.smoke_test && guard.config.taskbar_mode == TaskbarMode::ReplaceWindows {
        let _ = win_platform::taskbar_hider::hide_explorer_taskbar();
        ensure_watchdog_spawned(&mut surfaces.watchdog_spawned);
    }
    sync_work_area(args.smoke_test, &guard, surfaces);
    log_startup_info(args, mon, &guard, theme, i18n);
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

#[allow(clippy::too_many_arguments)]
fn run_event_loop(
    args: &CliArgs,
    paths: &VelorPaths,
    i18n: &mut I18nService,
    host: &HostWindow,
    ev_rx: &Receiver<HostWindowEvent>,
    cfg_rx: Option<&Receiver<()>>,
    win_events: &WinEventWatcher,
    mon: &MonitorInfo,
    mut latest_frame: LayoutFrame,
    mut current_bounds: PhysicalRect,
    state: &Arc<Mutex<VelorAppState>>,
    theme: &mut ThemeConfig,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) {
    let mut rules = {
        let locked = state.lock().expect("lock");
        ProcessRules {
            force_pause: locked.config.game_guard.force_game_processes.clone(),
            force_ignore: locked.config.game_guard.ignore_processes.clone(),
        }
    };
    let start_time = Instant::now();
    let mut last_tick = Instant::now();
    let mut last_win_poll = Instant::now();
    let mut last_idle_glow = Instant::now();
    let mut last_self_save: Option<Instant> = None;
    let mut frame_counter = 0_u32;
    let mut intellihide = IntelliHideController::new();

    loop {
        if win_platform::taskbar_hider::is_shutdown_requested()
            || !host.pump_messages()
            || drain_host_events(
                ev_rx,
                host,
                i18n,
                mon,
                &latest_frame,
                state,
                theme,
                rctx,
                &mut surfaces.popup,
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
            i18n,
            &mut guard,
            theme,
            &mut rules,
            rctx,
        );
        if step_frame_and_surfaces(
            args,
            paths,
            i18n,
            &rules,
            now,
            dt,
            start_time,
            &mut last_win_poll,
            &mut last_idle_glow,
            win_events,
            &mut intellihide,
            host,
            mon,
            &mut latest_frame,
            &mut current_bounds,
            &mut guard,
            theme,
            rctx,
            surfaces,
            &mut frame_counter,
        ) {
            break;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn step_frame_and_surfaces(
    args: &CliArgs,
    paths: &VelorPaths,
    i18n: &mut I18nService,
    rules: &ProcessRules,
    now: Instant,
    dt: f32,
    start_time: Instant,
    last_win_poll: &mut Instant,
    last_idle_glow: &mut Instant,
    win_events: &WinEventWatcher,
    intellihide: &mut IntelliHideController,
    host: &HostWindow,
    mon: &MonitorInfo,
    latest_frame: &mut LayoutFrame,
    current_bounds: &mut PhysicalRect,
    guard: &mut VelorAppState,
    theme: &mut ThemeConfig,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
    frame_counter: &mut u32,
) -> bool {
    let time_sec = start_time.elapsed().as_secs_f32();
    poll_runtime_signals(
        args.smoke_test,
        rules,
        now,
        last_win_poll,
        win_events,
        guard,
        rctx,
        surfaces,
    );
    if !args.smoke_test {
        let overlay_open = surfaces.has_open_overlay();
        let velor_hwnds = [host.hwnd().0 as isize];
        if intellihide.update(now, mon, latest_frame, guard, &velor_hwnds, overlay_open) {
            rctx.scheduler.request_redraw();
        }
        guard.auto_hidden = intellihide.is_auto_hidden;
    }
    let spring_active = guard.tick_hide_spring(dt);
    *latest_frame = build_layout_frame(mon, guard);
    let icon_spring_active = guard.sync_icon_springs(latest_frame, dt);
    let next_bounds = frame_to_abs_rect(mon, latest_frame);
    update_bounds_and_capture(
        args.smoke_test,
        host,
        theme.material,
        next_bounds,
        mon.bounds,
        current_bounds,
        guard,
        rctx,
    );

    let (overlay_anim, exit_req) = step_secondary_surfaces(
        args.smoke_test,
        &paths.locales_dir,
        i18n,
        dt,
        time_sec,
        mon,
        guard,
        theme,
        rctx,
        surfaces,
    );
    if exit_req {
        return true;
    }

    let paused_frozen = sync_game_guard_visibility(args.smoke_test, host, guard, rctx);
    let dirty = rctx.capture.as_ref().map_or(0, |c| c.last_dirty_rects);
    let interactive_active =
        spring_active || icon_spring_active || overlay_anim || guard.cursor_local_dip.is_some();
    tick_render_or_sleep(
        args.smoke_test,
        paused_frozen,
        interactive_active,
        dirty,
        now,
        dt,
        time_sec,
        last_idle_glow,
        mon,
        latest_frame,
        guard,
        theme,
        rctx,
    );
    *frame_counter += 1;
    if args.smoke_test && *frame_counter >= 3 {
        let summary = guard.perf_metrics(dirty).format_summary();
        tracing::info!(%summary, "smoke-test completed");
        return true;
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn tick_render_or_sleep(
    smoke_test: bool,
    paused_frozen: bool,
    interactive_active: bool,
    dirty: usize,
    now: Instant,
    dt: f32,
    time_sec: f32,
    last_idle_glow: &mut Instant,
    mon: &MonitorInfo,
    latest_frame: &LayoutFrame,
    guard: &mut VelorAppState,
    theme: &ThemeConfig,
    rctx: &mut RenderContext,
) {
    let idle_glow_due = !guard.hidden_by_user
        && !guard.auto_hidden
        && crate::glow_style::is_animated_glow(&guard.config, theme)
        && now.duration_since(*last_idle_glow).as_millis() >= 33;
    let active = !smoke_test && !guard.game_guard_paused && (interactive_active || idle_glow_due);
    if paused_frozen {
        std::thread::sleep(Duration::from_millis(50));
    } else if smoke_test
        || rctx.scheduler.update_activity(
            active,
            dirty,
            guard.cursor_local_dip.is_some(),
            guard.game_guard_paused,
        )
    {
        if idle_glow_due && !interactive_active {
            *last_idle_glow = now;
        }
        render_single_frame(mon, latest_frame, theme, time_sec, dt, guard, rctx);
    } else {
        std::thread::sleep(Duration::from_millis(12));
    }
}

#[allow(clippy::too_many_arguments)]
fn poll_runtime_signals(
    smoke_test: bool,
    rules: &ProcessRules,
    now: Instant,
    last_win_poll: &mut Instant,
    win_events: &WinEventWatcher,
    guard: &mut VelorAppState,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) {
    guard.game_guard_paused =
        guard.config.game_guard.enabled && detect_fullscreen_signal(rules).active;
    if guard.display_changed {
        guard.display_changed = false;
        guard.monitors = win_platform::display_topology::enumerate_monitors();
        guard.backdrop_refresh_requested = true;
        sync_work_area(smoke_test, guard, surfaces);
    }
    if guard.game_guard_paused
        && let Some(ref mut cap) = rctx.capture
    {
        cap.release_for_game_mode();
    }
    guard.tray_icon_count = surfaces.tray_bridge.active_count();
    let events_dirty = win_events.take_dirty();
    let fallback_due = now.duration_since(*last_win_poll).as_millis() >= 2000;
    if (events_dirty || fallback_due) && guard.refresh_apps() {
        rctx.scheduler.request_redraw();
    }
    let work_sig = (
        guard.config.layout,
        guard.config.taskbar_mode,
        guard.hidden_by_user,
        guard.config.display.multi_monitor_bars,
    );
    let mode_changed = surfaces.prev_work_sig != Some(work_sig);
    if mode_changed {
        surfaces.prev_work_sig = Some(work_sig);
    }
    if fallback_due || mode_changed {
        if fallback_due {
            *last_win_poll = now;
            if guard.poll_recycle_bin() {
                rctx.scheduler.request_redraw();
            }
        }
        if !smoke_test
            && !guard.game_guard_paused
            && guard.config.taskbar_mode == TaskbarMode::ReplaceWindows
        {
            let _ = win_platform::taskbar_hider::hide_explorer_taskbar();
            ensure_watchdog_spawned(&mut surfaces.watchdog_spawned);
        }
        sync_work_area(smoke_test, guard, surfaces);
    }
    if (events_dirty || fallback_due) && !smoke_test && !guard.game_guard_paused {
        clamp_all_active_monitors(&surfaces.work_area);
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
    if guard.game_guard_paused || guard.session_locked || guard.hidden_by_user || guard.auto_hidden
    {
        if guard.hide_spring.value <= 0.008 && guard.host_visible {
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
