use core_types::{DockPosition, MonitorInfo};
use physics::layout::LayoutFrame;
use std::time::Instant;
use win_platform::window_tracker::{cursor_screen_pos, is_foreground_overlapping_rect};

use crate::frame_render::main_dock_island;
use crate::state::VelorAppState;

pub struct IntelliHideController {
    overlap_since: Option<Instant>,
    pub is_auto_hidden: bool,
}

impl IntelliHideController {
    pub fn new() -> Self {
        Self {
            overlap_since: None,
            is_auto_hidden: false,
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.overlap_since
            .filter(|_| !self.is_auto_hidden)
            .map(|t| t + std::time::Duration::from_millis(280))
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
            self.overlap_since = None;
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

        let edge_pad = (14.0 * s).round() as i32;
        let in_edge_band = cursor_screen_pos().is_some_and(|(cx, cy)| {
            (mon.bounds.left..mon.bounds.right).contains(&cx)
                && (mon.bounds.top..mon.bounds.bottom).contains(&cy)
                && match guard.config.position {
                    DockPosition::Bottom => cy >= mon.bounds.bottom - edge_pad,
                    DockPosition::Top => cy <= mon.bounds.top + edge_pad,
                    DockPosition::Left => cx <= mon.bounds.left + edge_pad,
                    DockPosition::Right => cx >= mon.bounds.right - edge_pad,
                }
        });
        let hovered_dock =
            (guard.cursor_local_dip.is_some() || guard.preview_open) && !self.is_auto_hidden;
        if in_edge_band || hovered_dock {
            self.overlap_since = None;
            let changed = self.is_auto_hidden;
            self.is_auto_hidden = false;
            return changed;
        }

        self.observe_overlap(now, is_foreground_overlapping_rect(dock_px, velor_hwnds))
    }

    fn observe_overlap(&mut self, now: Instant, overlap: Option<bool>) -> bool {
        let prev = self.is_auto_hidden;
        match overlap {
            None => self.overlap_since = None,
            Some(false) => {
                self.overlap_since = None;
                self.is_auto_hidden = false;
            }
            Some(true) => {
                let since = *self.overlap_since.get_or_insert(now);
                if now.saturating_duration_since(since).as_millis() >= 280 {
                    self.is_auto_hidden = true;
                }
            }
        }
        prev != self.is_auto_hidden
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn transient_overlays_neither_hide_nor_reveal_and_do_not_count_as_dwell() {
        let mut hide = IntelliHideController::new();
        let t = Instant::now();
        for (ms, sample) in [
            (0, Some(false)),
            (5000, None),
            (6000, Some(true)),
            (6130, None),
            (6300, Some(true)),
        ] {
            assert!(!hide.observe_overlap(t + Duration::from_millis(ms), sample));
        }
        assert!(hide.observe_overlap(t + Duration::from_millis(6580), Some(true)));
        assert!(!hide.observe_overlap(t + Duration::from_secs(8), None));
        assert!(hide.is_auto_hidden);
        assert!(hide.observe_overlap(t + Duration::from_secs(9), Some(false)));
    }
}
