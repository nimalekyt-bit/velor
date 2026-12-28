use config::atomic_io::{load_config_with_recovery, save_config_atomic};
use config::{ThemeConfig, VelorPaths};
use core_types::{DockPosition, MaterialKind, MonitorInfo};
use game_guard::ProcessRules;
use i18n::I18nService;
use physics::Spring;
use physics::layout::LayoutFrame;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::actions::{
    compute_drop_slot, handle_drag_move, handle_files_dropped, handle_left_click, handle_left_down,
    handle_middle_click, hit_test_dock_visual,
};
use crate::context_menus::build_context_popup_items;
use crate::frame_render::{RenderContext, main_dock_island};
use crate::glass_popup::GlassPopupMenu;
use crate::ipc_handler::load_active_theme;
use crate::state::VelorAppState;

pub const fn is_optical(material: MaterialKind) -> bool {
    matches!(
        material,
        MaterialKind::LiquidGlass
            | MaterialKind::FrostedGlass
            | MaterialKind::NativeBackdrop
            | MaterialKind::AuraGlow
    )
}

pub fn is_cursor_in_dock_zone(
    lx: f32,
    ly: f32,
    frame: &LayoutFrame,
    guard: &VelorAppState,
) -> bool {
    let island = main_dock_island(frame, guard.config.layout);
    let horizontal = matches!(
        guard.config.position,
        DockPosition::Bottom | DockPosition::Top
    );
    let span = guard.island_width_spring.value.max(if horizontal {
        island.width
    } else {
        island.height
    });
    let cx = island.x + island.width * 0.5;
    let cy = island.y + island.height * 0.5;
    let lift_pad = if guard.cursor_local_dip.is_some() {
        34.0
    } else {
        12.0
    };
    match guard.config.position {
        DockPosition::Bottom => {
            lx >= cx - span * 0.5 - 18.0
                && lx <= cx + span * 0.5 + 18.0
                && ly >= island.y - lift_pad
                && ly <= frame.surface_bounds.y + frame.surface_bounds.height
        }
        DockPosition::Top => {
            lx >= cx - span * 0.5 - 18.0
                && lx <= cx + span * 0.5 + 18.0
                && ly >= frame.surface_bounds.y
                && ly <= island.y + island.height + lift_pad
        }
        DockPosition::Left => {
            ly >= cy - span * 0.5 - 18.0
                && ly <= cy + span * 0.5 + 18.0
                && lx >= frame.surface_bounds.x
                && lx <= island.x + island.width + lift_pad
        }
        DockPosition::Right => {
            ly >= cy - span * 0.5 - 18.0
                && ly <= cy + span * 0.5 + 18.0
                && lx >= island.x - lift_pad
                && lx <= frame.surface_bounds.x + frame.surface_bounds.width
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn drain_host_events(
    ev_rx: &Receiver<HostWindowEvent>,
    host: &HostWindow,
    i18n: &I18nService,
    primary_monitor: &MonitorInfo,
    current_frame: &LayoutFrame,
    state: &Arc<Mutex<VelorAppState>>,
    theme: &ThemeConfig,
    rctx: &mut RenderContext,
    popup: &mut Option<GlassPopupMenu>,
) -> bool {
    while let Ok(ev) = ev_rx.try_recv() {
        let mut guard = state.lock().expect("lock");
        let s = primary_monitor.scale_factor().factor();
        let to_dip = |px: i32, py: i32| {
            (
                current_frame.surface_bounds.x + px as f32 / s,
                current_frame.surface_bounds.y + py as f32 / s,
            )
        };
        match ev {
            HostWindowEvent::CursorMoved(px, py) => {
                let (lx, ly) = to_dip(px, py);
                handle_cursor_moved(&mut guard, host, current_frame, lx, ly, rctx);
            }
            HostWindowEvent::CursorLeft => {
                if guard.dragging_index.is_none() {
                    guard.cursor_local_dip = None;
                    guard.hovered_index = None;
                    guard.pressed_index = None;
                    rctx.scheduler.request_redraw();
                }
            }
            HostWindowEvent::LeftDown(px, py) => {
                guard.dismiss_popups_requested = true;
                let (lx, ly) = to_dip(px, py);
                handle_left_down(&mut guard, current_frame, lx, ly);
                rctx.scheduler.request_redraw();
            }
            HostWindowEvent::LeftClick(px, py) => {
                let (lx, ly) = to_dip(px, py);
                handle_left_click(&mut guard, host, current_frame, lx, ly);
                rctx.scheduler.request_redraw();
            }
            HostWindowEvent::MiddleClick(px, py) => {
                let (lx, ly) = to_dip(px, py);
                handle_middle_click(&mut guard, current_frame, lx, ly);
                rctx.scheduler.request_redraw();
            }
            HostWindowEvent::MouseWheel { x, y, delta } => {
                let (lx, ly) = to_dip(x, y);
                on_dock_wheel(&mut guard, current_frame, lx, ly, delta, rctx);
            }
            HostWindowEvent::KeyDown(0x1B) => {
                guard.dismiss_popups_requested = true;
            }
            HostWindowEvent::RightClick {
                local_x,
                local_y,
                screen_x,
                screen_y,
            } => {
                guard.dismiss_transient_requested = true;
                open_dock_right_click(
                    i18n,
                    primary_monitor,
                    current_frame,
                    &mut guard,
                    theme,
                    rctx,
                    popup,
                    to_dip(local_x, local_y),
                    (screen_x, screen_y),
                );
            }
            HostWindowEvent::ExternalDragOver(px, py) => {
                let (lx, ly) = to_dip(px, py);
                on_external_drag_over(&mut guard, current_frame, lx, ly, rctx);
            }
            HostWindowEvent::ExternalDragLeave => on_external_drag_leave(&mut guard, rctx),
            HostWindowEvent::ExternalDrop { paths, x, y } => {
                let (lx, ly) = to_dip(x, y);
                on_external_drop(&mut guard, current_frame, &paths, lx, ly, rctx);
            }
            HostWindowEvent::FilesDropped(paths) => on_files_dropped(&mut guard, &paths, rctx),
            HostWindowEvent::Closed => return true,
            other => handle_sys_host_event(other, &mut guard, rctx),
        }
    }
    false
}

fn handle_sys_host_event(ev: HostWindowEvent, guard: &mut VelorAppState, rctx: &mut RenderContext) {
    match ev {
        HostWindowEvent::DpiChanged(_) | HostWindowEvent::DisplayChanged => {
            guard.display_changed = true;
            rctx.scheduler.request_redraw();
        }
        HostWindowEvent::Hotkey(1) => guard.toggle_spotlight_requested = true,
        HostWindowEvent::Hotkey(2) => {
            guard.config.perf_hud_enabled = !guard.config.perf_hud_enabled;
            guard.config_dirty = true;
        }
        HostWindowEvent::Hotkey(3) => {
            guard.wireframe.enabled = !guard.wireframe.enabled;
            rctx.scheduler.request_redraw();
        }
        HostWindowEvent::TouchReveal => {
            guard.auto_hidden = false;
            guard.hide_spring.set_target(1.0);
            rctx.scheduler.request_redraw();
        }
        HostWindowEvent::SessionLocked(locked) => {
            guard.session_locked = locked;
            if locked && let Some(ref mut cap) = rctx.capture {
                cap.release_for_game_mode();
            } else if !locked {
                guard.backdrop_refresh_requested = true;
                rctx.scheduler.request_redraw();
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn open_dock_right_click(
    i18n: &I18nService,
    mon: &MonitorInfo,
    frame: &LayoutFrame,
    guard: &mut VelorAppState,
    theme: &ThemeConfig,
    rctx: &mut RenderContext,
    popup: &mut Option<GlassPopupMenu>,
    local_dip: (f32, f32),
    screen_px: (i32, i32),
) {
    let items = build_context_popup_items(i18n, local_dip.0, local_dip.1, frame, guard);
    *popup = GlassPopupMenu::open(mon, screen_px.0, screen_px.1, items, theme, guard, rctx).ok();
    rctx.scheduler.request_redraw();
}

fn handle_cursor_moved(
    guard: &mut VelorAppState,
    host: &HostWindow,
    current_frame: &LayoutFrame,
    lx: f32,
    ly: f32,
    rctx: &mut RenderContext,
) {
    if handle_drag_move(guard, host, current_frame, lx, ly) {
        guard.cursor_local_dip = Some((lx, ly));
        guard.hovered_index = None;
        rctx.scheduler.request_redraw();
    } else if is_cursor_in_dock_zone(lx, ly, current_frame, guard) {
        guard.cursor_local_dip = Some((lx, ly));
        guard.hovered_index = hit_test_dock_visual(guard, current_frame, lx, ly);
        rctx.scheduler.request_redraw();
    } else if guard.cursor_local_dip.take().is_some() || guard.hovered_index.take().is_some() {
        rctx.scheduler.request_redraw();
    }
}

fn on_dock_wheel(
    guard: &mut VelorAppState,
    current_frame: &LayoutFrame,
    lx: f32,
    ly: f32,
    delta: i16,
    rctx: &mut RenderContext,
) {
    if let Some(idx) = hit_test_dock_visual(guard, current_frame, lx, ly)
        && let Some(app) = guard.apps.get(idx)
        && app.window_count > 0
    {
        let _ = win_platform::window_tracker::cycle_app_windows(&app.exe_path, delta < 0);
        if let Some(b) = guard.icon_bounce_y.get_mut(idx) {
            b.velocity = 95.0;
        }
        rctx.scheduler.request_redraw();
    }
}

fn on_external_drag_over(
    guard: &mut VelorAppState,
    current_frame: &LayoutFrame,
    lx: f32,
    ly: f32,
    rctx: &mut RenderContext,
) {
    guard.cursor_local_dip = Some((lx, ly));
    guard.external_drag_active = true;
    guard.external_drag_slot = Some(compute_drop_slot(guard, current_frame, lx, ly));
    guard.hovered_index = None;
    rctx.scheduler.request_redraw();
}

fn on_external_drag_leave(guard: &mut VelorAppState, rctx: &mut RenderContext) {
    guard.external_drag_active = false;
    guard.cursor_local_dip = None;
    rctx.scheduler.request_redraw();
}

fn on_files_dropped(guard: &mut VelorAppState, paths: &[String], rctx: &mut RenderContext) {
    let slot = guard.pinned_count;
    if handle_files_dropped(guard, paths, slot) {
        rctx.scheduler.request_redraw();
    }
}

fn on_external_drop(
    guard: &mut VelorAppState,
    current_frame: &LayoutFrame,
    paths: &[String],
    lx: f32,
    ly: f32,
    rctx: &mut RenderContext,
) {
    let slot = compute_drop_slot(guard, current_frame, lx, ly);
    guard.external_drag_active = false;
    guard.external_drag_slot = None;
    guard.external_drag_gap = Spring::new(0.0);
    guard.cursor_local_dip = None;
    if handle_files_dropped(guard, paths, slot) {
        rctx.scheduler.request_redraw();
    }
}

#[allow(clippy::too_many_arguments)]
pub fn flush_config_and_hot_reload(
    live_backdrop: bool,
    paths: &VelorPaths,
    cfg_rx: Option<&Receiver<()>>,
    last_self_save: &mut Option<Instant>,
    host: &HostWindow,
    i18n: &mut I18nService,
    guard: &mut VelorAppState,
    theme: &mut ThemeConfig,
    rules: &mut ProcessRules,
    rctx: &mut RenderContext,
) {
    if guard.config_dirty {
        guard.config_dirty = false;
        let _ = save_config_atomic(&paths.config_file(), &guard.config);
        *last_self_save = Some(Instant::now());
    }

    let Some(rx) = cfg_rx else {
        return;
    };
    let mut external_change = false;
    while rx.try_recv().is_ok() {
        external_change = true;
    }
    if external_change
        && last_self_save.is_none_or(|t| t.elapsed().as_millis() >= 300)
        && let Ok(new_cfg) = load_config_with_recovery(&paths.config_file())
    {
        guard.config = new_cfg;
        *i18n = I18nService::new(&guard.config.locale, Some(&paths.locales_dir));
        guard.recycle_bin_title = i18n.text("tray-recycle-bin");
        guard.drop_hint_label = i18n.text("dock-drop-add");
        *theme = load_active_theme(&guard.config, guard.safe_mode);
        *rules = ProcessRules {
            force_pause: guard.config.game_guard.force_game_processes.clone(),
            force_ignore: guard.config.game_guard.ignore_processes.clone(),
        };
        guard.island_width_spring = Spring::new(0.0);
        guard.refresh_apps();
        rctx.use_capture =
            is_optical(theme.material) && (live_backdrop || !guard.config.screenshot_friendly);
        host.set_exclude_from_capture(rctx.use_capture);
        rctx.scheduler.request_redraw();
    }
}
