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
use std::sync::PoisonError;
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
    app_state.software_renderer = gpu.probe.snapshot.is_software_adapter;
    app_state.open_settings_requested = args.settings;
    let state = Arc::new(Mutex::new(app_state));

    let Some((mon, initial_bounds, initial_frame)) = compute_initial_geometry(&state) else {
        tracing::warn!("no monitor available during shell startup");
        safe_mode.mark_clean_shutdown();
        return 1;
    };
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
        &mon,
        &i18n,
        &theme,
        initial_bounds,
        &state,
        &mut rctx,
        &mut surfaces,
    );
    let (cfg_tx, cfg_rx) = std::sync::mpsc::channel();
    let _cfg_watcher =
        ConfigWatcher::watch_with_wake(&paths.config_dir, cfg_tx, win_platform::wake::signal).ok();
    let win_events = WinEventWatcher::install();
    let _desktop_watch = (!args.smoke_test)
        .then(win_platform::virtual_desktop::Watch::subscribe)
        .flatten();
    let endpoint_file = crate::single_instance::endpoint(&paths.data_dir, args.smoke_test);
    let ipc_state = Arc::clone(&state);
    let mut ipc_server = LocalIpcServer::bind_and_spawn(&endpoint_file, move |cmd| {
        use ipc::protocol::IpcCommand;
        let dirty = !matches!(cmd, IpcCommand::GetStats | IpcCommand::Ping);
        let result = crate::ipc_handler::handle_ipc_command(&ipc_state, cmd);
        if dirty {
            win_platform::wake::signal();
        }
        result
    })
    .ok();

    if !args.smoke_test {
        let mut guard = state.lock().unwrap_or_else(PoisonError::into_inner);
        guard.host_visible =
            !guard.game_guard_paused && !guard.session_locked && !guard.hidden_by_user;
        if guard.host_visible {
            host.show();
        }
        drop(guard);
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
    mon: &MonitorInfo,
    i18n: &I18nService,
    theme: &ThemeConfig,
    bounds: PhysicalRect,
    state: &Arc<Mutex<VelorAppState>>,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) {
    let mut guard = state.lock().unwrap_or_else(PoisonError::into_inner);
    let rules = guard.process_rules();
    guard.update_fullscreen(args.smoke_test, &rules, Instant::now());
    if !guard.game_guard_paused
        && is_optical(theme.material)
        && let Some(ref mut cap) = rctx.capture
    {
        // Capability alone must not allocate a full desktop duplication
        // for the static, screenshot-friendly glass path.
        if rctx.use_capture {
            let _ = cap.try_acquire_roi(&rctx.gpu.device, &rctx.gpu.context, bounds);
        }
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
    let mut rules = state
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .process_rules();
    let mut clock = idle::LoopClock::new();
    let mut intellihide = IntelliHideController::new();
    let mut switcher = crate::switcher::Controller::default();

    loop {
        if win_platform::taskbar_hider::is_shutdown_requested() || !host.pump_messages() {
            break;
        }
        if drain_host_events(
            ev_rx,
            host,
            i18n,
            &mon,
            &latest_frame,
            state,
            theme,
            rctx,
            &mut surfaces.popup,
        ) {
            break;
        }
        win_platform::window_activate::finish_restore();
        let now = Instant::now();
        let dt = clock.advance(now);
        let mut guard = state.lock().unwrap_or_else(PoisonError::into_inner);
        if idle::stop_if_revoked(args.smoke_test, &mut guard, surfaces) {
            break;
        }
        guard.on_battery = clock.battery;
        render_engine::capture_dxgi::begin_frame(
            clock.battery || guard.game_guard_paused || guard.hidden_by_user || guard.auto_hidden,
        );
        crate::device_recovery::poll_dock_hotkeys(kbd_hook, &mut guard, rctx);
        flush_config_and_hot_reload(
            args.live_backdrop,
            paths,
            cfg_rx,
            &mut clock.pending_reload,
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
        clock.sync_capture(args, now, host, theme, &mut guard, rctx);
        crate::device_recovery::sync_shortcut(args.smoke_test, host, &mut guard);
        switcher.tick(&mut guard, &mon, theme, rctx, dt);
        let Some(delay) = step_frame_and_surfaces(
            args,
            paths,
            i18n,
            &rules,
            now,
            dt,
            &mut clock,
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
        ) else {
            break;
        };
        guard.loop_iterations = clock.iterations;
        let delay = clock.schedule(now, delay, &guard, surfaces, switcher.is_active());
        drop(guard);
        clock.wait(now, delay, args.smoke_idle_seconds);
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
    clock: &mut idle::LoopClock,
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
) -> Option<std::time::Duration> {
    let time_sec = clock.start.elapsed().as_secs_f32();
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
        &mut clock.last_win_poll,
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
        return None;
    }

    let (morphed_ref, theme_morphing) = surfaces.theme_morph.step(theme, dt);
    let morphed_theme = morphed_ref;
    let paused_frozen =
        crate::device_recovery::sync_game_guard_visibility(args.smoke_test, host, guard, rctx);
    let dirty = rctx
        .capture
        .as_mut()
        .map_or(0, |c| std::mem::take(&mut c.last_dirty_rects));
    let fx_active =
        crate::dock_fx::step_click_ripples(guard, dt) || crate::sound::dock_active(guard);
    if fx_active {
        rctx.scheduler.request_redraw();
    }
    let active = spring_active || icon_spring_active || theme_morphing || fx_active;
    if dirty > 0 || active || guard.cursor_local_dip.is_some() {
        clock.last_capture_change = now;
    }
    let delay = tick_render_or_sleep(
        args.smoke_test && args.smoke_idle_seconds.is_none(),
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
        &mut clock.last_idle_glow,
        &mut clock.last_frame_at,
        clock.last_capture_change,
        mon,
        latest_frame,
        guard,
        morphed_theme,
        rctx,
    );
    clock.iterations += 1;
    if args.smoke_test
        && args
            .smoke_idle_seconds
            .map_or(clock.iterations >= 3, |secs| {
                clock.start.elapsed().as_secs() >= secs
            })
    {
        let summary = guard.perf_metrics(dirty).format_summary();
        tracing::info!(%summary, iterations=clock.iterations, elapsed_ms=clock.start.elapsed().as_millis(), "smoke-test completed");
        return None;
    }
    Some(if overlay_anim {
        delay.min(std::time::Duration::from_millis(8))
    } else {
        delay
    })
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
    last_frame_at: &mut Instant,
    last_capture_change: Instant,
    mon: &MonitorInfo,
    latest_frame: &LayoutFrame,
    guard: &mut VelorAppState,
    theme: &ThemeConfig,
    rctx: &mut RenderContext,
) -> std::time::Duration {
    use std::time::Duration;
    let animated = !paused_frozen
        && !guard.game_guard_paused
        && !guard.hidden_by_user
        && !guard.auto_hidden
        && crate::glow_style::is_animated_glow(&guard.config, theme);
    let glow = (*last_idle_glow + Duration::from_millis(33)).saturating_duration_since(now);
    let idle_glow_due = animated && glow.is_zero();
    let active = !smoke_test && !guard.game_guard_paused && (interactive_active || idle_glow_due);
    let hz = guard
        .config
        .display
        .fps_cap
        .unwrap_or(mon.refresh_hz)
        .min(mon.refresh_hz)
        .clamp(30, 144);
    let frame_interval = Duration::from_micros(1_000_000 / u64::from(hz));
    let since_frame = now.saturating_duration_since(*last_frame_at);
    let wants_render = !paused_frozen
        && (smoke_test
            || rctx.scheduler.update_activity(
                active,
                dirty,
                guard.cursor_local_dip.is_some(),
                guard.game_guard_paused,
            ));
    if wants_render {
        if !smoke_test && since_frame < frame_interval && dirty == 0 {
            // Pace continuous frames to the monitor's refresh rate instead of busy-spinning.
            rctx.scheduler.request_redraw();
            return frame_interval - since_frame;
        }
        if idle_glow_due && !interactive_active {
            *last_idle_glow = now;
        }
        render_single_frame(mon, latest_frame, theme, time_sec, dt, guard, rctx);
        *last_frame_at = now;
        return if smoke_test {
            Duration::ZERO
        } else {
            frame_interval
        };
    }
    let mut delay = Duration::from_secs(60);
    if !paused_frozen && rctx.use_capture && !guard.auto_hidden && !guard.hidden_by_user {
        // DXGI has no window message for a changed desktop image; keep 20 FPS
        // while the desktop is actively updating and back off gently when idle.
        let idle_for = now.saturating_duration_since(last_capture_change);
        let interval = if idle_for < Duration::from_millis(500) {
            Duration::from_millis(50)
        } else if idle_for < Duration::from_secs(2) {
            Duration::from_millis(100)
        } else {
            Duration::from_millis(160)
        };
        delay = delay.min(interval);
    }
    if animated {
        delay = delay.min(glow);
    }
    if let Some(next) = next_wallpaper {
        delay = delay.min(next.saturating_duration_since(now));
    }
    delay
}

pub(crate) mod idle;
mod signals;
use signals::poll_runtime_signals;
