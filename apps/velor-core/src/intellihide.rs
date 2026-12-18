use core_types::{DockPosition, MonitorInfo};
use physics::layout::LayoutFrame;
use std::time::Instant;
use win_platform::window_tracker::{cursor_screen_pos, is_foreground_overlapping_rect};

use crate::frame_render::main_dock_island;
use crate::state::VelorAppState;

pub struct IntelliHideController {
    last_reveal: Instant,
    pub is_auto_hidden: bool,
}

impl IntelliHideController {
    pub fn new() -> Self {
        Self {
            last_reveal: Instant::now(),
            is_auto_hidden: false,
        }
    }

    pub fn update(
        &mut self,
        now: Instant,
        mon: &MonitorInfo,
        frame: &LayoutFrame,
        guard: &VelorAppState,
        velor_hwnds: &[isize],
        overlay_open: bool,
    ) -> bool {
        let should_suppress = !guard.config.smart_autohide
            || guard.external_drag_active
            || guard.dragging_index.is_some()
            || overlay_open
            || guard.game_guard_paused;
        if should_suppress {
            self.last_reveal = now;
            let changed = self.is_auto_hidden;
            self.is_auto_hidden = false;
            return changed;
        }

        let s = mon.scale_factor().factor();
        let island = main_dock_island(frame, guard.config.layout);
        let dock_px = (
            mon.bounds.left + (island.x * s).round() as i32,
            mon.bounds.top + (island.y * s).round() as i32,
            mon.bounds.left + ((island.x + island.width) * s).round() as i32,
            mon.bounds.top + ((island.y + island.height) * s).round() as i32,
        );

        let edge_pad = 10;
        let in_edge_band =
            cursor_screen_pos().is_some_and(|(cx, cy)| match guard.config.position {
                DockPosition::Bottom => {
                    cy >= mon.bounds.bottom - edge_pad
                        && cx >= dock_px.0 - 48
                        && cx <= dock_px.2 + 48
                }
                DockPosition::Top => {
                    cy <= mon.bounds.top + edge_pad && cx >= dock_px.0 - 48 && cx <= dock_px.2 + 48
                }
                DockPosition::Left => {
                    cx <= mon.bounds.left + edge_pad && cy >= dock_px.1 - 48 && cy <= dock_px.3 + 48
                }
                DockPosition::Right => {
                    cx >= mon.bounds.right - edge_pad
                        && cy >= dock_px.1 - 48
                        && cy <= dock_px.3 + 48
                }
            });
        let hovered_dock = guard.cursor_local_dip.is_some() && !self.is_auto_hidden;
        if in_edge_band || hovered_dock {
            self.last_reveal = now;
            let changed = self.is_auto_hidden;
            self.is_auto_hidden = false;
            return changed;
        }

        let overlapping = is_foreground_overlapping_rect(dock_px, velor_hwnds);
        let prev = self.is_auto_hidden;
        if !overlapping {
            self.last_reveal = now;
            self.is_auto_hidden = false;
        } else if now.duration_since(self.last_reveal).as_millis() >= 350 {
            self.is_auto_hidden = true;
        }
        prev != self.is_auto_hidden
    }
}
