use super::{Action, Island, Notice, Page, timer::Timer};
use std::time::Instant;

impl Island {
    pub fn set_pointer_hover(&mut self, x: f32, y: f32) {
        let on_orb = self.hit_orb(x, y);
        let hovered = on_orb || self.hit_main(x, y);
        if self.orb_hover != on_orb || self.hovered != hovered {
            self.orb_hover = on_orb;
            self.hovered = hovered;
            self.dirty = true;
        }
    }

    pub fn is_timer_at(&self, x: f32, y: f32) -> bool {
        (self.hit_orb(x, y) && self.secondary().0 == 3)
            || (self.hit_main(x, y) && self.page() == Page::Timer)
    }

    pub fn right_click(&mut self, x: f32, y: f32) -> Option<Action> {
        if !self.hit(x, y) {
            return None;
        }
        if self.swap_activities() {
            return None;
        }
        if self.page() == Page::Player && self.media().is_some() {
            self.effects.kick();
            self.dirty = true;
            return Some(Action::PlayPause);
        }
        None
    }

    pub fn swap_activities(&mut self) -> bool {
        if self.media_live() && self.timer.active() {
            self.swap_primary = !self.swap_primary;
            self.effects.kick();
            self.dirty = true;
            return true;
        }
        false
    }

    pub fn click(&mut self, x: f32, y: f32, _now: Instant) -> Option<Action> {
        let on_orb = self.hit_orb(x, y);
        let on_main = self.hit_main(x, y);
        if !on_orb && !on_main {
            return None;
        }
        self.dirty = true;
        if let Some((notice, _)) = self.osd.take() {
            if matches!(notice, Notice::TimerDone { is_break: false })
                && self.timer.seconds == 0
                && !self.timer.running()
            {
                self.timer = Timer::default();
            }
            return None;
        }
        if on_orb {
            match self.secondary().0 {
                3 => {
                    if self.expanded && self.presets {
                        self.set_expanded(false);
                    } else {
                        self.presets = true;
                        self.expanded = true;
                    }
                }
                1 => {
                    if self.expanded && !self.presets {
                        self.set_expanded(false);
                    } else {
                        self.presets = false;
                        self.expanded = true;
                    }
                }
                _ => {
                    self.effects.kick();
                }
            }
            return None;
        }
        match self.page() {
            Page::Timer => {
                if self.expanded && self.presets {
                    self.set_expanded(false);
                } else {
                    self.presets = true;
                    self.expanded = true;
                }
            }
            Page::Player => {
                if self.expanded && !self.presets {
                    self.set_expanded(false);
                } else {
                    self.presets = false;
                    self.expanded = true;
                }
            }
            _ => {
                self.set_expanded(!self.expanded);
            }
        }
        None
    }
}
