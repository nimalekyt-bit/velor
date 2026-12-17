use config::atomic_io::{load_config_with_recovery, save_config_atomic};
use config::{ThemeConfig, VelorPaths};
use core_types::{DockPosition, MaterialKind, MonitorInfo, Point};
use game_guard::ProcessRules;
use i18n::I18nService;
use physics::layout::LayoutFrame;
use physics::{Spring, hit_test_items};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::actions::{
    handle_drag_move, handle_files_dropped, handle_left_click, handle_left_down,
    handle_middle_click,
};
use crate::context_menus::build_context_popup_items;
use crate::frame_render::{RenderContext, main_dock_island};
use crate::glass_popup::GlassPopupMenu;
use crate::ipc_handler::load_active_theme;
use crate::state::VelorAppState;

pub const fn is_optical(material: MaterialKind) -> bool {
    matches!(
        material,
        MaterialKind::LiquidGlass | MaterialKind::FrostedGlass | MaterialKind::AuraGlow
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
            lx >= cx - span * 0.5 - 14.0
                && lx <= cx + span * 0.5 + 14.0
                && ly >= island.y - lift_pad
                && ly <= island.y + island.height + 8.0
        }
        DockPosition::Top => {
            lx >= cx - span * 0.5 - 14.0
                && lx <= cx + span * 0.5 + 14.0
                && ly >= island.y - 8.0
                && ly <= island.y + island.height + lift_pad
        }
        DockPosition::Left => {
            ly >= cy - span * 0.5 - 14.0
                && ly <= cy + span * 0.5 + 14.0
                && lx >= island.x - 8.0
                && lx <= island.x + island.width + lift_pad
        }
        DockPosition::Right => {
            ly >= cy - span * 0.5 - 14.0
                && ly <= cy + span * 0.5 + 14.0
                && lx >= island.x - lift_pad
                && lx <= island.x + island.width + 8.0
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
                if handle_drag_move(&mut guard, host, current_frame, lx, ly) {
                    guard.cursor_local_dip = Some((lx, ly));
                    guard.hovered_index = None;
                    rctx.scheduler.request_redraw();
                } else if is_cursor_in_dock_zone(lx, ly, current_frame, &guard) {
                    guard.cursor_local_dip = Some((lx, ly));
                    guard.hovered_index = hit_test_items(&current_frame.items, Point::new(lx, ly));
                    rctx.scheduler.request_redraw();
                } else if guard.cursor_local_dip.take().is_some()
                    || guard.hovered_index.take().is_some()
                {
                    rctx.scheduler.request_redraw();
                }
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
            HostWindowEvent::RightClick {
                local_x,
                local_y,
                screen_x,
                screen_y,
            } => {
                let (lx, ly) = to_dip(local_x, local_y);
                let items = build_context_popup_items(i18n, lx, ly, current_frame, &guard);
                *popup = GlassPopupMenu::open(
                    primary_monitor,
                    screen_x,
                    screen_y,
                    items,
                    theme,
                    &mut guard,
                    rctx,
                )
                .ok();
                rctx.scheduler.request_redraw();
            }
            HostWindowEvent::FilesDropped(paths) => {
                if handle_files_dropped(&mut guard, &paths) {
                    rctx.scheduler.request_redraw();
                }
            }
            HostWindowEvent::DpiChanged(_) => rctx.scheduler.request_redraw(),
            HostWindowEvent::Closed => return true,
            _ => {}
        }
    }
    false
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
