use super::*;
use std::time::Instant;

impl WindowPreviewPopup {
    pub(super) fn handle_drag(&mut self, ev: &HostWindowEvent, guard: &VelorAppState) -> bool {
        match *ev {
            HostWindowEvent::ExternalDragOver(px, py) => {
                self.cursor_inside = true;
                let x = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                let y = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                let next = self.slots.iter().position(|s| point_in(x, y, s.card_dip));
                let target = next
                    .and_then(|i| {
                        guard
                            .windows
                            .iter()
                            .find(|w| w.id == self.slots[i].entry.id)
                    })
                    .map(|w| (w.id, w.pid));
                self.drag_dwell.arm(target, Instant::now());
                if self.hovered_card != next {
                    self.hovered_card = next;
                    self.needs_redraw = true;
                }
                true
            }
            HostWindowEvent::ExternalDragLeave => {
                self.cursor_inside = false;
                self.drag_dwell = Default::default();
                true
            }
            _ => false,
        }
    }
    pub(super) fn tick_drag(&mut self, guard: &VelorAppState) {
        if guard.game_guard_paused || guard.session_locked {
            self.drag_dwell = Default::default();
            return;
        }
        if let Some((id, pid)) = self.drag_dwell.due(Instant::now()) {
            win_platform::window_tracker::activate_if_current(id, pid);
            self.closing = true;
        }
    }
}
