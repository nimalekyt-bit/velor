use config::profiles::resolve_render_profile;
use config::{ThemeConfig, VelorConfig, VelorPaths};
use core_types::{MaterialKind, MonitorInfo, PhysicalRect, TaskbarMode};
use diagnostics::SafeModeTracker;
use game_guard::{ProcessRules, detect_fullscreen_signal};
use i18n::I18nService;
use ipc::server::LocalIpcServer;
use ipc::{IpcCommand, IpcResponse};
use physics::layout::{LayoutFrame, LayoutInput, compute_layout};
use plugins_api::UiNode;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::icon_atlas::IconGpuCache;
use render_engine::materials::IconDrawItem;
use render_engine::{
    DCompSurface, GpuDevice, MaterialFrameParams, MaterialUniforms, PanelRenderEngine,
    RenderFrameRequest, RenderScheduler,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use win_platform::icons::extract_app_icon;
use win_platform::power_monitor::query_power_state;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::actions::handle_left_click;
use crate::autostart::build_autostart_command;
use crate::cli::CliArgs;
use crate::onboarding::should_show_onboarding;
use crate::state::VelorAppState;

struct RenderContext {
    gpu: GpuDevice,
    dcomp: DCompSurface,
    render_engine: PanelRenderEngine,
    capture: Option<DesktopCaptureRoi>,
    icon_cache: IconGpuCache,
    scheduler: RenderScheduler,
    use_capture: bool,
}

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
    let state = Arc::new(Mutex::new(VelorAppState::new(cfg, safe_mode.is_safe_mode)));

    let (primary_monitor, initial_bounds, initial_frame) = compute_initial_geometry(&state);
    let use_capture = should_use_capture(&theme, render_profile.allow_desktop_duplication, &state);
    let (ev_tx, ev_rx) = std::sync::mpsc::channel();
    let Ok(host) = HostWindow::create(initial_bounds, use_capture, ev_tx) else {
        tracing::error!("failed to create HostWindow");
        safe_mode.mark_clean_shutdown();
        return 1;
    };

    let Ok(mut rctx) =
        init_render_context(gpu, &host, &primary_monitor, initial_bounds, use_capture)
    else {
        tracing::error!("failed to initialize GPU render context");
        safe_mode.mark_clean_shutdown();
        return 1;
    };

    let endpoint_file = paths.data_dir.join("ipc.endpoint");
    let ipc_state = Arc::clone(&state);
    let mut ipc_server = LocalIpcServer::bind_and_spawn(&endpoint_file, move |cmd| {
        handle_ipc_command(&ipc_state, cmd)
    })
    .ok();

    log_startup_info(&args, &host, &state, &i18n);
    run_event_loop(
        &args,
        &host,
        &ev_rx,
        &primary_monitor,
        &initial_frame,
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
    let capture =
        DesktopCaptureRoi::new(&gpu.device, bounds.width() as u32, bounds.height() as u32).ok();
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
    let phys = frame.surface_bounds.to_physical(mon.scale_factor());
    let abs_rect = PhysicalRect {
        left: mon.bounds.left + phys.left,
        top: mon.bounds.top + phys.top,
        right: mon.bounds.left + phys.right,
        bottom: mon.bounds.top + phys.bottom,
    };
    (mon, abs_rect, frame)
}

fn build_layout_frame(mon: &MonitorInfo, guard: &VelorAppState) -> LayoutFrame {
    compute_layout(LayoutInput {
        monitor: mon,
        mode: guard.config.layout,
        position: guard.config.position,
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
    state: &Arc<Mutex<VelorAppState>>,
    i18n: &I18nService,
) {
    let clock = tray_widgets::clock::read_local_clock();
    let battery = tray_widgets::battery::read_battery_widget();
    let status_node = UiNode::Text(clock.formatted_hm);
    let autostart_cmd = std::env::current_exe()
        .map(|p| build_autostart_command(&p))
        .unwrap_or_default();
    tracing::debug!(
        ?status_node,
        battery_pct = ?battery.and_then(|b| b.battery_percent),
        %autostart_cmd,
        "tray & autostart initialized"
    );
    if !args.smoke_test {
        host.show();
        if should_show_onboarding(&state.lock().expect("lock").config) {
            tracing::info!(title = %i18n.text("onboarding-title"), "first launch ready");
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_event_loop(
    args: &CliArgs,
    host: &HostWindow,
    ev_rx: &std::sync::mpsc::Receiver<HostWindowEvent>,
    primary_monitor: &MonitorInfo,
    initial_frame: &LayoutFrame,
    initial_bounds: PhysicalRect,
    state: &Arc<Mutex<VelorAppState>>,
    theme: &mut ThemeConfig,
    rctx: &mut RenderContext,
) {
    let rules = ProcessRules::default();
    let start_time = Instant::now();
    let mut last_tick = Instant::now();
    let mut frame_counter = 0_u32;

    loop {
        if !host.pump_messages() {
            break;
        }
        if drain_host_events(
            ev_rx,
            host,
            primary_monitor,
            initial_frame,
            state,
            theme,
            rctx,
        ) {
            break;
        }

        let now = Instant::now();
        let dt = now
            .duration_since(last_tick)
            .as_secs_f32()
            .clamp(0.001, 0.05);
        last_tick = now;

        let signal = detect_fullscreen_signal(&rules);
        let mut guard = state.lock().expect("lock");
        guard.game_guard_paused = signal.active;
        if guard.game_guard_paused
            && let Some(ref mut cap) = rctx.capture
        {
            cap.release_for_game_mode();
        }
        if frame_counter.is_multiple_of(30) {
            guard.apps = win_platform::window_tracker::enumerate_real_windows();
        }
        let spring_active = guard.tick_hide_spring(dt);
        let cur_frame = build_layout_frame(primary_monitor, &guard);

        let dirty = rctx.capture.as_ref().map_or(0, |c| c.last_dirty_rects);
        let should_draw = args.smoke_test
            || rctx.scheduler.update_activity(
                spring_active || guard.cursor_local_dip.is_some(),
                dirty,
                guard.cursor_local_dip.is_some(),
                guard.game_guard_paused,
            );

        if should_draw {
            render_single_frame(
                primary_monitor,
                initial_bounds,
                &cur_frame,
                theme,
                start_time.elapsed().as_secs_f32(),
                dt,
                &mut guard,
                rctx,
            );
        } else {
            std::thread::sleep(std::time::Duration::from_millis(16));
        }

        frame_counter += 1;
        if args.smoke_test && frame_counter >= 3 {
            let summary = guard.perf_metrics(dirty).format_summary();
            tracing::info!(%summary, "smoke-test completed");
            break;
        }
    }
}

fn drain_host_events(
    ev_rx: &std::sync::mpsc::Receiver<HostWindowEvent>,
    host: &HostWindow,
    primary_monitor: &MonitorInfo,
    initial_frame: &LayoutFrame,
    state: &Arc<Mutex<VelorAppState>>,
    theme: &mut ThemeConfig,
    rctx: &mut RenderContext,
) -> bool {
    while let Ok(ev) = ev_rx.try_recv() {
        let mut guard = state.lock().expect("lock");
        let s = primary_monitor.scale_factor().factor();
        match ev {
            HostWindowEvent::CursorMoved(px, py) => {
                guard.cursor_local_dip = Some((
                    initial_frame.surface_bounds.x + px as f32 / s,
                    initial_frame.surface_bounds.y + py as f32 / s,
                ));
            }
            HostWindowEvent::CursorLeft => guard.cursor_local_dip = None,
            HostWindowEvent::LeftClick(px, py) => {
                let lx = initial_frame.surface_bounds.x + px as f32 / s;
                let ly = initial_frame.surface_bounds.y + py as f32 / s;
                handle_left_click(&mut guard, initial_frame, lx, ly);
            }
            HostWindowEvent::RightClick(_, _) => {
                let next_mat = guard.cycle_material();
                *theme = load_active_theme(&guard.config, guard.safe_mode);
                rctx.use_capture = is_optical(next_mat) && !guard.config.screenshot_friendly;
                host.set_exclude_from_capture(rctx.use_capture);
            }
            HostWindowEvent::DpiChanged(_) => {}
            HostWindowEvent::Closed => return true,
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn render_single_frame(
    mon: &MonitorInfo,
    bounds: PhysicalRect,
    cur_frame: &LayoutFrame,
    theme: &ThemeConfig,
    time_sec: f32,
    dt: f32,
    guard: &mut VelorAppState,
    rctx: &mut RenderContext,
) {
    if let Some(ref mut cap) = rctx.capture
        && rctx.use_capture
    {
        cap.try_acquire_roi(&rctx.gpu.device, &rctx.gpu.context, bounds);
    }

    let scale = mon.scale_factor().factor();
    let draw_icons = collect_draw_icons(cur_frame, scale, guard, rctx);
    let srv_items: Vec<IconDrawItem<'_>> = draw_icons
        .iter()
        .filter_map(|(k, pos, size, hl)| {
            rctx.icon_cache.get(k).map(|srv| IconDrawItem {
                rect_pos: *pos,
                rect_size: *size,
                highlight: *hl,
                srv,
            })
        })
        .collect();

    let (sw, sh) = rctx.dcomp.size();
    let uniforms = build_uniforms(cur_frame, theme, scale, sw, sh, time_sec, guard);
    let bg_srv = rctx.capture.as_ref().map(|c| c.srv());
    let frame_params = MaterialFrameParams {
        theme: theme.clone(),
        uniforms,
    };
    rctx.render_engine.render_frame(&RenderFrameRequest {
        context: &rctx.gpu.context,
        rtv: rctx.dcomp.rtv(),
        width: sw,
        height: sh,
        bg_srv,
        frame: &frame_params,
        icons: &srv_items,
    });
    let _ = rctx.dcomp.present();
    guard.fps_estimate = 1.0 / dt;
    guard.gpu_frame_ms = dt * 1000.0;
}

fn collect_draw_icons(
    cur_frame: &LayoutFrame,
    scale: f32,
    guard: &VelorAppState,
    rctx: &mut RenderContext,
) -> Vec<(String, [f32; 2], [f32; 2], f32)> {
    let mut draw_icons = Vec::with_capacity(cur_frame.items.len());
    for (idx, item) in cur_frame.items.iter().enumerate() {
        if let Some(app) = guard.apps.get(idx) {
            if rctx.icon_cache.get(&app.exe_path).is_none()
                && let Some(extracted) = extract_app_icon(&app.exe_path, 64)
            {
                let _ = rctx.icon_cache.get_or_upload(
                    &rctx.gpu.device,
                    &app.exe_path,
                    extracted.width,
                    extracted.height,
                    &extracted.pixels_rgba,
                );
            }
            let rx = (item.rect.x - cur_frame.surface_bounds.x) * scale;
            let ry = (item.rect.y - cur_frame.surface_bounds.y) * scale;
            draw_icons.push((
                app.exe_path.clone(),
                [rx, ry],
                [item.rect.width * scale, item.rect.height * scale],
                item.scale - 1.0,
            ));
        }
    }
    draw_icons
}

fn build_uniforms(
    cur_frame: &LayoutFrame,
    theme: &ThemeConfig,
    scale: f32,
    sw: u32,
    sh: u32,
    time_sec: f32,
    guard: &VelorAppState,
) -> MaterialUniforms {
    let island = cur_frame
        .islands
        .first()
        .copied()
        .unwrap_or(cur_frame.surface_bounds);
    MaterialUniforms {
        surface_size: [sw as f32, sh as f32],
        panel_center: [sw as f32 * 0.5, sh as f32 * 0.5],
        panel_half_size: [
            (island.width * scale) * 0.48,
            (island.height * scale) * 0.46,
        ],
        cursor_pos: guard
            .cursor_local_dip
            .map(|(cx, cy)| {
                [
                    (cx - cur_frame.surface_bounds.x) * scale,
                    (cy - cur_frame.surface_bounds.y) * scale,
                ]
            })
            .unwrap_or([sw as f32 * 0.5, sh as f32 * 0.5]),
        tint_color: theme.tint_color,
        rim_color: theme.rim_color,
        accent_color: theme.accent_color,
        corner_radius: theme.corner_radius * scale,
        squircle_power: theme.squircle_power,
        refraction_ior: theme.refraction_ior,
        chromatic_aberration: theme.chromatic_aberration,
        specular_strength: theme.specular_strength,
        background_luma: 0.25,
        dim_factor: guard.hide_spring.value.clamp(0.0, 1.0),
        time_sec,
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

const fn is_optical(material: MaterialKind) -> bool {
    matches!(
        material,
        MaterialKind::LiquidGlass | MaterialKind::FrostedGlass | MaterialKind::AuraGlow
    )
}

fn should_use_capture(
    theme: &ThemeConfig,
    allow_duplication: bool,
    state: &Arc<Mutex<VelorAppState>>,
) -> bool {
    is_optical(theme.material)
        && allow_duplication
        && !state.lock().expect("lock").config.screenshot_friendly
}

fn load_active_theme(cfg: &VelorConfig, safe_mode: bool) -> ThemeConfig {
    if safe_mode {
        return ThemeConfig::builtin("hypr_minimal").unwrap_or_default();
    }
    ThemeConfig::builtin(&cfg.active_theme).unwrap_or_default()
}

fn handle_ipc_command(state: &Arc<Mutex<VelorAppState>>, cmd: IpcCommand) -> IpcResponse {
    let Ok(mut guard) = state.lock() else {
        return IpcResponse::Error("state lock poisoned".to_owned());
    };
    match cmd {
        IpcCommand::Ping => IpcResponse::Pong {
            version: env!("CARGO_PKG_VERSION").to_owned(),
        },
        IpcCommand::SetTheme(t) => {
            guard.config.active_theme = t;
            IpcResponse::Ok
        }
        IpcCommand::SetLayout(l) => {
            guard.set_layout(l);
            IpcResponse::Ok
        }
        IpcCommand::ToggleHide => {
            guard.hidden_by_user = !guard.hidden_by_user;
            IpcResponse::Ok
        }
        IpcCommand::ToggleWireframe => {
            guard.wireframe.enabled = !guard.wireframe.enabled;
            IpcResponse::Ok
        }
        IpcCommand::TogglePerfHud => {
            guard.perf_hud_visible = !guard.perf_hud_visible;
            IpcResponse::Ok
        }
        IpcCommand::SetLogFilter(spec) => {
            match diagnostics::dynamic_filter::set_dynamic_log_filter(&spec) {
                Ok(()) => IpcResponse::Ok,
                Err(e) => IpcResponse::Error(e),
            }
        }
        IpcCommand::GetStats => IpcResponse::Stats(guard.snapshot(MaterialKind::LiquidGlass)),
        _ => IpcResponse::Ok,
    }
}
