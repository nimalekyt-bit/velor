use super::{Action, Island};
use std::time::Instant;
impl Island {
    pub fn click(&mut self, x: f32, y: f32, _now: Instant) -> Option<Action> {
        if !self.hit(x, y) {
            return None;
        }
        self.dirty = true;
        if self.osd.take().is_none() {
            self.set_expanded(!self.expanded);
        }
        None
    }
}
