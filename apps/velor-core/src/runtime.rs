use config::profiles::resolve_render_profile;
use config::watcher::ConfigWatcher;
use config::{ThemeConfig, VelorConfig, VelorPaths};
use core_types::{LayoutMode, MonitorInfo, PhysicalRect};
use diagnostics::SafeModeTracker;
use game_guard::ProcessRules;
use i18n::I18nService;
use ipc::server::LocalIpcServer;
use physics::layout::LayoutFrame;
use render_engine::GpuDevice;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use win_platform::power_monitor::query_power_state;
use win_platform::win_event_hook::WinEventWatcher;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::cli::CliArgs;
use crate::dock_model::build_layout_frame;
use crate::event_dispatch::{drain_host_events, flush_config_and_hot_reload, is_optical};
use crate::frame_render::{RenderContext, capture_static_roi, render_single_frame};
use crate::intellihide::IntelliHideController;
use crate::ipc_handler::load_active_theme;
use crate::state::VelorAppState;
use crate::top_bar::TopBarController;
use crate::ui_surfaces::{
    UiSurfaces, ensure_watchdog_spawned, init_render_context, log_startup_info,
    shutdown_surfaces_and_restore, step_secondary_surfaces, sync_work_area,
};

#[allow(clippy::too_many_lines)]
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
    let exclude = crate::event_dispatch::should_use_capture(
        theme.material,
        args.live_backdrop,
        cfg.screenshot_friendly,
        render_profile.allow_desktop_duplication,
    );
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
    rctx.capture_allowed = render_profile.allow_desktop_duplication;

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
    let endpoint_file = crate::single_instance::endpoint(&paths.data_dir, args.smoke_test);
    let ipc_state = Arc::clone(&state);
    let mut ipc_server = LocalIpcServer::bind_and_spawn(&endpoint_file, move |cmd| {
        crate::ipc_handler::handle_ipc_command(&ipc_state, cmd)
    })
    .ok();

    if !args.smoke_test {
        host.show();
        host.register_global_hotkeys();
    }
    let kbd_hook = crate::device_recovery::start_dock_hotkey_hook(args.smoke_test, &state);
    run_event_loop(
        &args,
        &paths,
        &mut i18n,
        &host,
        &ev_rx,
        Some(&cfg_rx),
        kbd_hook.as_ref(),
        &win_events,
        mon,
        initial_frame,
        initial_bounds,
        &state,
        &mut theme,
        &mut rctx,
        &mut surfaces,
    );
    drop(kbd_hook);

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
    let rules = guard.process_rules();
    guard.update_fullscreen(args.smoke_test, &rules, Instant::now());
    if !guard.game_guard_paused
        && is_optical(theme.material)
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
    ensure_watchdog_spawned(args.smoke_test, &mut guard, surfaces);
    sync_work_area(args.smoke_test, &guard, surfaces);
    log_startup_info(args, mon, &guard, theme, i18n);
}

mod geometry;
use geometry::compute_initial_geometry;

#[allow(clippy::too_many_arguments)]
fn run_event_loop(
    args: &CliArgs,
    paths: &VelorPaths,
    i18n: &mut I18nService,
    host: &HostWindow,
    ev_rx: &Receiver<HostWindowEvent>,
    cfg_rx: Option<&Receiver<()>>,
    kbd_hook: Option<&(win_platform::keyboard_hook::DockHotkeyHook, Receiver<u8>)>,
    win_events: &WinEventWatcher,
    mut mon: MonitorInfo,
    mut latest_frame: LayoutFrame,
    mut current_bounds: PhysicalRect,
    state: &Arc<Mutex<VelorAppState>>,
    theme: &mut ThemeConfig,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) {
    let mut rules = state.lock().expect("lock").process_rules();
    let start_time = Instant::now();
    let mut last_tick = Instant::now();
    let mut last_win_poll = Instant::now();
    let mut last_idle_glow = Instant::now();
    let mut pending_reload: Option<Instant> = None;
    let mut frame_counter = 0_u32;
    let mut intellihide = IntelliHideController::new();
    let mut switcher = crate::switcher::Controller::default();

    loop {
        if win_platform::taskbar_hider::is_shutdown_requested()
            || !host.pump_messages()
            || drain_host_events(
                ev_rx,
                host,
                i18n,
                &mon,
                &latest_frame,
                state,
                theme,
                rctx,
                &mut surfaces.popup,
            )
        {
            break;
        }
        win_platform::window_activate::finish_restore();
        let now = Instant::now();
        let dt = now
            .duration_since(last_tick)
            .as_secs_f32()
            .clamp(0.001, 0.05);
        last_tick = now;

        let mut guard = state.lock().expect("lock");
        if !args.smoke_test && win_platform::watchdog::revoked() {
            surfaces.work_area.disarm();
            guard.replacement_ready = false;
            break;
        }
        crate::device_recovery::poll_dock_hotkeys(kbd_hook, &mut guard, rctx);
        flush_config_and_hot_reload(
            args.live_backdrop,
            paths,
            cfg_rx,
            &mut pending_reload,
            host,
            i18n,
            &mut guard,
            theme,
            &mut rules,
            rctx,
        );
        if guard.shutdown_requested {
            break;
        }
        crate::device_recovery::sync_shortcut(args.smoke_test, host, &mut guard);
        switcher.tick(&mut guard, &mon, theme, rctx, dt);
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
            &mut mon,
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

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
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
    mon: &mut MonitorInfo,
    latest_frame: &mut LayoutFrame,
    current_bounds: &mut PhysicalRect,
    guard: &mut VelorAppState,
    theme: &mut ThemeConfig,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
    frame_counter: &mut u32,
) -> bool {
    let time_sec = start_time.elapsed().as_secs_f32();
    crate::device_recovery::check_and_recover_gpu(
        args,
        host,
        mon,
        *current_bounds,
        guard,
        rctx,
        surfaces,
    );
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
    crate::device_recovery::sync_primary_monitor(mon, guard, rctx, surfaces);
    let (spring_active, icon_spring_active) = crate::device_recovery::update_frame_geometry(
        args.smoke_test,
        now,
        dt,
        host,
        mon,
        theme,
        intellihide,
        latest_frame,
        current_bounds,
        guard,
        rctx,
        surfaces,
    );

    crate::frame_render::check_dock_cover(guard, mon, latest_frame, rctx, now);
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

    let (morphed_ref, theme_morphing) = surfaces.theme_morph.step(theme, dt);
    let morphed_theme = morphed_ref;
    let paused_frozen =
        crate::device_recovery::sync_game_guard_visibility(args.smoke_test, host, guard, rctx);
    let dirty = rctx.capture.as_ref().map_or(0, |c| c.last_dirty_rects);
    let fx_active =
        crate::dock_fx::step_click_ripples(guard, dt) || crate::sound::dock_active(guard);
    if fx_active {
        rctx.scheduler.request_redraw();
    }
    let active = spring_active || icon_spring_active || overlay_anim || theme_morphing || fx_active;
    tick_render_or_sleep(
        args.smoke_test,
        paused_frozen,
        surfaces
            .live_bg
            .next_frame()
            .into_iter()
            .chain(surfaces.multi_mon.next_dock_frame())
            .min(),
        active || guard.cursor_local_dip.is_some(),
        dirty,
        now,
        dt,
        time_sec,
        last_idle_glow,
        mon,
        latest_frame,
        guard,
        morphed_theme,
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
    next_wallpaper: Option<Instant>,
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
    let wait = |ms| idle::wait(next_wallpaper, ms);
    if paused_frozen {
        wait(50);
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
        wait(
            if (guard.config.audio_reactive_dock || guard.config.audio_header)
                && guard.config.sound_surface != "off"
                && guard.config.spectrum_strength > 0.
                && guard.audio_peak > 0.015
            {
                6
            } else {
                12
            },
        );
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
    let previous_fullscreen = (guard.fullscreen_monitor, guard.monitor_guard.any_paused());
    let guard_changed = guard.update_fullscreen(smoke_test, rules, now);
    if guard_changed
        || previous_fullscreen != (guard.fullscreen_monitor, guard.monitor_guard.any_paused())
    {
        surfaces.work_schedule.settle(now);
        rctx.scheduler.request_redraw();
    }
    if guard.display_changed {
        guard.display_changed = false;
        surfaces.work_schedule.invalidate(now);
        let monitors = win_platform::display_topology::enumerate_monitors();
        if !monitors.is_empty() {
            guard.monitors = monitors;
        }
        rctx.hdr_info = render_engine::hdr_tonemap::query_primary_hdr_info(&rctx.gpu.device);
        guard.backdrop_refresh_requested = true;
    }
    if guard_changed
        && guard.game_guard_paused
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
    let work_sig = crate::autostart::WorkAreaSignature::new(guard);
    let mode_changed = !smoke_test
        && !guard.session_locked
        && !guard.game_guard_paused
        && surfaces.prev_work_sig.as_ref() != Some(&work_sig);
    // A watchdog pulse or a window-title change must not reposition other
    // applications. Remember the last attempted layout, even if no monitor changed.
    let awaiting_ready = surfaces.watchdog.is_some() && !guard.replacement_ready;
    let revealed = win_events.take_taskbar_shown() && guard.replacement_ready;
    if revealed {
        surfaces.work_schedule.invalidate(now);
    }
    if fallback_due || mode_changed || awaiting_ready || guard_changed || revealed {
        if fallback_due {
            *last_win_poll = now;
            if guard.poll_recycle_bin() {
                rctx.scheduler.request_redraw();
            }
        }
        let was_ready = guard.replacement_ready;
        ensure_watchdog_spawned(smoke_test, guard, surfaces);
        if mode_changed || was_ready != guard.replacement_ready {
            sync_work_area(smoke_test, guard, surfaces);
        } else if fallback_due && surfaces.retry_work_area {
            surfaces.work_schedule.retry();
        }
    }
    let blocked = smoke_test
        || guard.session_locked
        || guard.game_guard_paused
        || (guard.config.taskbar_mode == core_types::TaskbarMode::ReplaceWindows
            && !guard.replacement_ready);
    if surfaces.work_schedule.due(now, blocked) {
        sync_work_area(smoke_test, guard, surfaces);
    }
}

mod idle;
