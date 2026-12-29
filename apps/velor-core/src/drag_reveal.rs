use crate::state::VelorAppState;
use core_types::WindowId;
use std::time::{Duration, Instant};
#[derive(Default)]
pub struct Dwell {
    candidate: Option<(WindowId, u32, Instant)>,
    revealed: bool,
}
impl Dwell {
    pub fn arm(&mut self, target: Option<(WindowId, u32)>, now: Instant) {
        if self.candidate.map(|(w, p, _)| (w, p)) != target {
            self.candidate = target.map(|(w, p)| (w, p, now));
            self.revealed = false;
        }
    }
    pub fn over_window(&self) -> bool {
        self.candidate.is_some()
    }
    pub(crate) fn due(&mut self, now: Instant) -> Option<(WindowId, u32)> {
        let (w, p, since) = self.candidate?;
        if self.revealed || now.saturating_duration_since(since) < Duration::from_millis(520) {
            return None;
        }
        self.revealed = true;
        Some((w, p))
    }
}
pub fn tick(g: &mut VelorAppState) {
    if !g.external_drag_active
        || g.game_guard_paused
        || g.session_locked
        || g.hidden_by_user
        || g.display_changed
    {
        g.drag_reveal = Dwell::default();
        return;
    }
    if let Some((id, pid)) = g.drag_reveal.due(Instant::now()) {
        win_platform::window_tracker::activate_if_current(id, pid);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reveal_only_once_after_stable_hover() {
        let mut d = Dwell::default();
        let t = Instant::now();
        let ms = Duration::from_millis;
        let a = Some((WindowId(1), 3));
        let b = Some((WindowId(2), 4));
        d.arm(a, t);
        d.arm(a, t + ms(350));
        assert_eq!(d.due(t + ms(510)), None);
        d.arm(b, t + ms(515));
        assert_eq!(d.due(t + ms(530)), None);
        assert_eq!(d.due(t + ms(1035)), b);
        assert_eq!(d.due(t + ms(1800)), None);
        d.arm(None, t + ms(1900));
        assert!(!d.over_window());
    }
    #[test]
    fn reused_handle_restarts_dwell() {
        let mut d = Dwell::default();
        let t = Instant::now();
        d.arm(Some((WindowId(3), 12)), t);
        d.arm(Some((WindowId(3), 13)), t + Duration::from_millis(500));
        assert_eq!(d.due(t + Duration::from_millis(700)), None);
    }
}
