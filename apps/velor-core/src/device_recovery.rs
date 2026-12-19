use config::ThemeConfig;
use core_types::{MonitorInfo, PhysicalRect, TaskbarMode};
use physics::layout::LayoutFrame;
use render_engine::GpuDevice;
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
    let enabled = state.lock().expect("lock").config.taskbar_mode == TaskbarMode::ReplaceWindows;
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
    hook.set_enabled(
        guard.config.taskbar_mode == TaskbarMode::ReplaceWindows && !guard.game_guard_paused,
    );
    while let Ok(slot) = slot_rx.try_recv() {
        if crate::actions::activate_dock_slot(guard, slot as usize) {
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
    if let Some(new_ctx) = rebuilt {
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
