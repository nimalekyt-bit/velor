use config::ThemeConfig;
use core_types::{MonitorInfo, PhysicalRect, TaskbarMode};
use physics::layout::LayoutFrame;
use render_engine::GpuDevice;
use std::sync::PoisonError;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use win_platform::keyboard_hook::DockHotkeyHook;
use win_platform::power_monitor::query_power_state;
use win_platform::window_host::HostWindow;

use crate::cli::CliArgs;
use crate::dock_model::build_layout_frame;
use crate::frame_render::RenderContext;
use crate::intellihide::IntelliHideController;
use crate::state::VelorAppState;
use crate::ui_surfaces::{UiSurfaces, init_render_context, update_bounds_and_capture};

/// Display notifications and the periodic topology poll can both replace the
/// monitor list. Use the same primary output for layout, hit testing and rendering.
pub fn sync_primary_monitor(
    current: &mut MonitorInfo,
    guard: &mut VelorAppState,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) {
    let Some(next) = guard
        .monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| guard.monitors.first())
    else {
        return;
    };
    if next.id == current.id
        && next.bounds == current.bounds
        && next.dpi == current.dpi
        && next.refresh_hz == current.refresh_hz
    {
        current.work_area = next.work_area;
        return;
    }
    current.clone_from(next);
    surfaces.top_bar = None;
    surfaces.previews.clear();
    guard.cursor_local_dip = None;
    guard.backdrop_refresh_requested = true;
    guard.icon_cache_dirty = true;
    rctx.scheduler.target_hz = current.refresh_hz.max(1);
    rctx.scheduler.request_redraw();
    if let Some(cap) = &mut rctx.capture {
        cap.invalidate();
    }
}

#[must_use]
pub fn frame_to_abs_rect(mon: &MonitorInfo, frame: &LayoutFrame) -> PhysicalRect {
    let phys = frame.surface_bounds.to_physical(mon.scale_factor());
    PhysicalRect {
        left: mon.bounds.left + phys.left,
        top: mon.bounds.top + phys.top,
        right: mon.bounds.left + phys.right,
        bottom: mon.bounds.top + phys.bottom,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn update_frame_geometry(
    smoke_test: bool,
    now: Instant,
    dt: f32,
    host: &HostWindow,
    mon: &MonitorInfo,
    theme: &ThemeConfig,
    intellihide: &mut IntelliHideController,
    latest_frame: &mut LayoutFrame,
    current_bounds: &mut PhysicalRect,
    guard: &mut VelorAppState,
    rctx: &mut RenderContext,
    surfaces: &UiSurfaces,
) -> (bool, bool) {
    if !smoke_test {
        let overlay_open = surfaces.has_open_overlay();
        let velor_hwnds = [host.hwnd().0 as isize];
        if intellihide.update(now, mon, latest_frame, guard, &velor_hwnds, overlay_open) {
            rctx.scheduler.request_redraw();
        }
        guard.auto_hidden = intellihide.is_auto_hidden;
        guard.autohide_deadline = intellihide.deadline();
    }
    let spring_active = guard.tick_hide_spring(dt);
    *latest_frame = build_layout_frame(mon, guard);
    let icon_spring_active = guard.sync_icon_springs(latest_frame, dt);
    let next_bounds = frame_to_abs_rect(mon, latest_frame);
    update_bounds_and_capture(
        smoke_test,
        host,
        theme.material,
        next_bounds,
        mon.bounds,
        current_bounds,
        guard,
        rctx,
    );
    (spring_active, icon_spring_active)
}

pub fn start_dock_hotkey_hook(
    smoke_test: bool,
    state: &std::sync::Arc<std::sync::Mutex<VelorAppState>>,
) -> Option<(DockHotkeyHook, Receiver<u8>)> {
    if smoke_test {
        return None;
    }
    let enabled = state
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .replacement_ready;
    Some(DockHotkeyHook::start(enabled))
}

pub fn poll_dock_hotkeys(
    kbd_hook: Option<&(DockHotkeyHook, Receiver<u8>)>,
    guard: &mut VelorAppState,
    rctx: &mut RenderContext,
) {
    let Some((hook, slot_rx)) = kbd_hook else {
        return;
    };
    let enabled = guard.replacement_ready
        && guard.config.taskbar_mode == TaskbarMode::ReplaceWindows
        && guard.fullscreen_monitor.is_none()
        && !guard.session_locked
        && !guard.safe_mode;
    let launcher =
        enabled && guard.config.win_key_action == core_types::WinKeyAction::VelorLauncher;
    let slots = if enabled {
        guard
            .apps
            .iter()
            .filter(|app| {
                !matches!(
                    app.id.as_str(),
                    "velor:recycle_bin" | "velor:stack_downloads"
                )
            })
            .take(9)
            .count() as u8
    } else {
        0
    };
    let fresh = hook.configure(slots, launcher);
    let history = fresh
        && rctx.overlay.is_some()
        && guard.config.clipboard_history
        && guard.history.available()
        && !guard.session_locked
        && !guard.game_guard_paused
        && !guard.safe_mode
        && guard.fullscreen_monitor.is_none();
    win_platform::keyboard_hook::history::enable(history);
    let switching = fresh && rctx.overlay.is_some() && crate::switcher::available(guard);
    win_platform::keyboard_hook::switch::enable(switching);
    while let Ok(slot) = slot_rx.try_recv() {
        if slot == win_platform::keyboard_hook::history::OPEN {
            if history {
                guard.show_history_requested = true;
                rctx.scheduler.request_redraw();
            }
            continue;
        }
        if slot >= win_platform::keyboard_hook::switch::NEXT {
            if switching {
                guard.switch_commands.push(slot);
            }
            continue;
        }
        if !fresh || !enabled {
            continue;
        }
        if slot == win_platform::keyboard_hook::LAUNCHER && launcher {
            guard.toggle_spotlight_requested = true;
            rctx.scheduler.request_redraw();
        } else if slot > 0
            && slot <= slots
            && crate::actions::activate_dock_slot(guard, slot as usize)
        {
            rctx.scheduler.request_redraw();
        }
    }
}

pub fn sync_game_guard_visibility(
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
        if (guard.game_guard_paused || guard.session_locked || guard.hide_spring.value <= 0.008)
            && guard.host_visible
        {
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

pub fn check_and_recover_gpu(
    args: &CliArgs,
    host: &HostWindow,
    mon: &MonitorInfo,
    current_bounds: PhysicalRect,
    guard: &mut VelorAppState,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) -> bool {
    if !guard.gpu_recovery_needed && !rctx.gpu.is_device_lost() {
        return false;
    }
    tracing::warn!("GPU device lost detected; rebuilding D3D11/DComp/D2D context");
    guard.flight.record("gpu", "device lost — recovering");
    surfaces.drop_all_gpu_surfaces();

    let power = query_power_state();
    let mut rebuilt = None;
    for attempt in 0..3 {
        if let Ok(gpu) = GpuDevice::create_hardware_preferred(args.gpu_debug, power.on_battery)
            && let Ok(ctx) = init_render_context(gpu, host, mon, current_bounds, rctx.use_capture)
        {
            rebuilt = Some(ctx);
            break;
        }
        tracing::warn!(attempt, "hardware GPU recovery retry failed");
        std::thread::sleep(Duration::from_millis(120));
    }
    if rebuilt.is_none()
        && let Ok(gpu) = GpuDevice::create_warp(false)
        && let Ok(ctx) = init_render_context(gpu, host, mon, current_bounds, false)
    {
        tracing::warn!("fell back to WARP software GPU after device-lost");
        rebuilt = Some(ctx);
    }

    guard.gpu_recovery_needed = false;
    if let Some(mut new_ctx) = rebuilt {
        guard.software_renderer = new_ctx.gpu.probe.snapshot.is_software_adapter;
        new_ctx.capture_allowed = rctx.capture_allowed;
        *rctx = new_ctx;
        guard.icon_cache_dirty = true;
        guard.backdrop_refresh_requested = true;
        rctx.scheduler.request_redraw();
        guard.flight.record("gpu", "device recovery succeeded");
        true
    } else {
        tracing::error!("GPU device recovery failed on all attempts");
        false
    }
}

pub fn sync_shortcut(
    smoke_test: bool,
    host: &win_platform::window_host::HostWindow,
    guard: &mut crate::state::VelorAppState,
) {
    let shortcut = guard.config.spotlight_shortcut;
    if !smoke_test && guard.spotlight_shortcut != Some(shortcut) {
        guard.spotlight_registered =
            host.set_spotlight_shortcut(shortcut, guard.spotlight_registered);
        guard.spotlight_shortcut = Some(shortcut);
        if !guard.spotlight_registered && shortcut != core_types::SpotlightShortcut::Disabled {
            tracing::warn!(?shortcut, "Spotlight shortcut unavailable");
        }
    }
}
