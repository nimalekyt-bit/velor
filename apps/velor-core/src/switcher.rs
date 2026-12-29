//! The view never takes focus. Only committing a live target switches windows.
use crate::frame_render::RenderContext;
use crate::state::VelorAppState;
use config::ThemeConfig;
use core_types::{MonitorInfo, WindowState};
use std::time::{Duration, Instant};
use win_platform::keyboard_hook::switch::{self, ACCEPT, CANCEL, NEXT, PREV};
use win_platform::window_tracker::{
    TrackedWindow, activate_if_current, cursor_screen_pos, poll_global_mouse_and_fg,
    snapshot_windows,
};
mod panel;
use panel::Panel;
const CLOSE: u8 = 24;

pub fn available(g: &VelorAppState) -> bool {
    g.config.velor_alt_tab
        && !g.safe_mode
        && !g.session_locked
        && !g.gpu_recovery_needed
        && !g.display_changed
        && !g.switch_game_excluded
        && !switch::remote_session()
}

#[derive(Default)]
pub struct Controller {
    active: Option<Session>,
}
struct Session {
    entries: Vec<TrackedWindow>,
    selected: usize,
    started: Instant,
    last: Instant,
    panel: Option<Panel>,
    origin: (isize, u32),
    mouse_down: bool,
    inspected: Instant,
    visual_failed: bool,
}

fn targets(start: usize, len: usize) -> impl Iterator<Item = usize> {
    (start..len).chain(0..start)
}
fn advance(current: usize, n: usize, back: bool) -> usize {
    if back {
        (current + n - 1) % n
    } else {
        (current + 1) % n
    }
}
fn first(entries: &[TrackedWindow], back: bool) -> usize {
    entries
        .iter()
        .position(|w| w.state == WindowState::Focused)
        .map_or(if back { entries.len() - 1 } else { 0 }, |i| {
            advance(i, entries.len(), back)
        })
}

// A source can disappear or move to a different desktop while Alt is down.
// Freeze the original order, ignore newly created windows and follow HWND + PID,
// not a title or index. A vanished selection advances to its next survivor.
fn reconcile(
    entries: &mut Vec<TrackedWindow>,
    selected: &mut usize,
    live: &[TrackedWindow],
) -> bool {
    let current: std::collections::HashSet<_> = live.iter().map(|w| (w.id, w.pid)).collect();
    let surviving = |w: &TrackedWindow| current.contains(&(w.id, w.pid));
    let Some(next) = targets(*selected, entries.len()).find(|&idx| surviving(&entries[idx])) else {
        entries.clear();
        *selected = 0;
        return true;
    };
    let before = entries.len();
    *selected = entries[..next].iter().filter(|w| surviving(w)).count();
    entries.retain(surviving);
    entries.len() != before
}

fn focus_taken(origin: (isize, u32), current: (isize, u32), entries: &[TrackedWindow]) -> bool {
    if current.0 == 0 || current == origin {
        return false;
    }
    // If the original foreground disappeared, Windows activates a survivor
    // automatically. Preserve this gesture only for that known successor.
    entries.iter().any(|w| (w.id.0, w.pid) == origin)
        || !entries.iter().any(|w| (w.id.0, w.pid) == current)
}

impl Session {
    fn begin(
        entries: Vec<TrackedWindow>,
        back: bool,
        now: Instant,
        origin: (isize, u32),
        mouse_down: bool,
    ) -> Self {
        let selected = first(&entries, back);
        Self {
            entries,
            selected,
            started: now,
            last: now,
            panel: None,
            origin,
            mouse_down,
            inspected: now,
            visual_failed: false,
        }
    }

    fn refresh(&mut self, now: Instant) {
        if now.duration_since(self.inspected) < Duration::from_millis(300) {
            return;
        }
        self.inspected = now;
        let current = snapshot_windows(None, true).windows;
        if reconcile(&mut self.entries, &mut self.selected, &current) {
            // A pressed or hovered tile must never be rebound to an unrelated
            // window while its button-up is still queued.
            self.panel = None;
        }
    }

    fn interact(&mut self, now: Instant) -> Option<u8> {
        let (down, (x, y), fg, pid) = poll_global_mouse_and_fg();
        let pressed = down && !self.mouse_down;
        self.mouse_down = down;
        if focus_taken(self.origin, (fg, pid), &self.entries) {
            // The origin might just have closed. Reconcile once before deciding.
            let live = snapshot_windows(None, true).windows;
            if reconcile(&mut self.entries, &mut self.selected, &live) {
                self.panel = None;
            }
            if self.entries.is_empty() || focus_taken(self.origin, (fg, pid), &self.entries) {
                return Some(CANCEL);
            }
            self.origin = (fg, pid);
        }
        if let Some(panel) = self.panel.as_mut() {
            if pressed && !panel.contains(x, y) {
                return Some(CANCEL);
            }
            let before = self.selected;
            let action = panel.event(&mut self.selected, self.entries.len());
            if self.selected != before {
                self.last = now;
            }
            return action;
        }
        pressed.then_some(CANCEL)
    }

    fn draw(
        &mut self,
        g: &VelorAppState,
        primary: &MonitorInfo,
        theme: &ThemeConfig,
        r: &mut RenderContext,
        dt: f32,
    ) {
        if self.visual_failed {
            return;
        }
        if self.panel.is_none() {
            let pos = cursor_screen_pos();
            let mon = g
                .monitors
                .iter()
                .find(|m| {
                    pos.is_some_and(|(x, y)| {
                        (m.bounds.left..m.bounds.right).contains(&x)
                            && (m.bounds.top..m.bounds.bottom).contains(&y)
                    })
                })
                .unwrap_or(primary);
            match Panel::create(mon, self.entries.len(), r) {
                Ok(view) => self.panel = Some(view),
                Err(error) => {
                    tracing::warn!(%error,"switcher creation failed, retaining keyboard selection");
                    self.visual_failed = true;
                    return;
                }
            }
        }
        if let Some(panel) = &mut self.panel
            && let Err(error) = panel.paint(&self.entries, self.selected, g, theme, r, dt)
        {
            tracing::warn!(%error,"switcher paint failed, retaining keyboard selection");
            self.panel = None;
            self.visual_failed = true;
        }
    }
}

impl Controller {
    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub fn tick(
        &mut self,
        g: &mut VelorAppState,
        primary: &MonitorInfo,
        theme: &ThemeConfig,
        r: &mut RenderContext,
        dt: f32,
    ) {
        if !available(g) || r.overlay.is_none() {
            self.active = None;
            g.switch_commands.clear();
            switch::cancel();
            return;
        }
        let now = Instant::now();
        // Mouse actions are against the tiles that were actually visible,
        // including a wheel step queued in the same frame as Alt release.
        if let Some(session) = self.active.as_mut()
            && let Some(action) = session.interact(now)
        {
            self.command(action, now);
            switch::cancel();
            g.switch_commands.clear();
            return;
        }
        for cmd in g.switch_commands.drain(..) {
            self.command(cmd, now);
        }
        let Some(session) = self.active.as_mut() else {
            return;
        };
        if now.duration_since(session.last) > Duration::from_secs(15)
            || (!switch::held() && now.duration_since(session.last) > Duration::from_millis(180))
        {
            self.active = None;
            switch::cancel();
            return;
        }
        if now.duration_since(session.started) < Duration::from_millis(42) {
            return;
        }
        session.refresh(now);
        if session.entries.is_empty() {
            self.active = None;
            switch::cancel();
            return;
        }
        session.draw(g, primary, theme, r, dt);
    }

    fn command(&mut self, cmd: u8, now: Instant) {
        if matches!(cmd, NEXT | PREV) {
            if let Some(session) = &mut self.active {
                session.selected = advance(session.selected, session.entries.len(), cmd == PREV);
                session.last = now;
            } else {
                let (down, _, fg, pid) = poll_global_mouse_and_fg();
                let entries = snapshot_windows(None, true).windows;
                if !entries.is_empty() {
                    self.active = Some(Session::begin(entries, cmd == PREV, now, (fg, pid), down));
                }
            }
            return;
        }
        // The hook already ended its own keyboard gesture. Cancelling it here
        // could erase a newer Alt+Tab already waiting in the UI queue.
        let Some(mut session) = self.active.take() else {
            return;
        };
        drop(session.panel.take());
        match cmd {
            ACCEPT => {
                if now.duration_since(session.inspected) > Duration::from_millis(85) {
                    let live = snapshot_windows(None, true).windows;
                    reconcile(&mut session.entries, &mut session.selected, &live);
                }
                for index in targets(session.selected, session.entries.len()) {
                    let w = &session.entries[index];
                    if activate_if_current(w.id, w.pid) {
                        break;
                    }
                }
            }
            CLOSE => {
                let target = &session.entries[session.selected];
                if snapshot_windows(None, true)
                    .windows
                    .iter()
                    .any(|w| w.id == target.id && w.pid == target.pid)
                {
                    win_platform::window_tracker::close_window(target.id);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_types::WindowId;
    #[test]
    fn missing_selection_advances_without_relaunch() {
        assert_eq!(targets(3, 4).collect::<Vec<_>>(), [3, 0, 1, 2]);
        assert_eq!(targets(3, 4).find(|&i| i == 1), Some(1));
    }
    #[test]
    fn cycles_in_both_directions() {
        for count in 1..24 {
            for i in 0..count {
                assert_eq!(advance(advance(i, count, true), count, false), i);
            }
        }
    }
    #[test]
    fn same_title_different_target_and_desktop_start() {
        let mut rows: Vec<_> = (0..10)
            .map(|id| TrackedWindow {
                id: WindowId(id),
                pid: 4,
                title: "Browser".into(),
                exe_path: String::new(),
                state: WindowState::Normal,
            })
            .collect();
        assert_eq!(first(&rows, false), 0);
        rows[0].state = WindowState::Focused;
        assert_eq!(first(&rows, false), 1);
        assert_eq!(first(&rows, true), 9);
        let now = Instant::now();
        let mut controller = Controller {
            active: Some(Session::begin(rows, false, now, (0, 4), false)),
        };
        controller.command(NEXT, now);
        assert_eq!(controller.active.as_ref().unwrap().selected, 2);
        controller.command(CANCEL, now);
        assert!(controller.active.is_none());
    }

    fn windows(ids: &[isize]) -> Vec<TrackedWindow> {
        ids.iter()
            .map(|&id| TrackedWindow {
                id: WindowId(id),
                pid: 42,
                title: "Same".into(),
                exe_path: "same.exe".into(),
                state: WindowState::Normal,
            })
            .collect()
    }
    #[test]
    fn deleting_an_earlier_window_preserves_selection_and_order() {
        let mut rows = windows(&[1, 2, 3, 4]);
        let mut selected = 2;
        assert!(reconcile(&mut rows, &mut selected, &windows(&[4, 3, 9, 2])));
        assert_eq!(rows, windows(&[2, 3, 4]));
        assert_eq!(selected, 1);
        assert!(!reconcile(
            &mut rows,
            &mut selected,
            &windows(&[4, 3, 9, 2])
        ));
    }
    #[test]
    fn deleted_selection_wraps_and_pid_reuse_does_not_steal_selection() {
        let mut rows = windows(&[1, 2, 3, 4]);
        let mut selected = 2;
        let mut live = windows(&[1, 2, 3]);
        live[2].pid = 999;
        assert!(reconcile(&mut rows, &mut selected, &live));
        assert_eq!(rows, windows(&[1, 2]));
        assert_eq!(selected, 0);
        assert!(reconcile(&mut rows, &mut selected, &[]));
        assert!(rows.is_empty());
    }
    #[test]
    fn unrelated_focus_cancels_but_automatic_succession_is_allowed() {
        let rows = windows(&[1, 2]);
        assert!(!focus_taken((1, 42), (0, 0), &rows));
        assert!(!focus_taken((1, 42), (1, 42), &rows));
        assert!(focus_taken((1, 42), (2, 42), &rows));
        assert!(focus_taken((1, 42), (4, 42), &rows));
        assert!(!focus_taken((3, 42), (2, 42), &rows));
        assert!(focus_taken((3, 42), (2, 41), &rows));
    }
    #[test]
    fn empty_result_after_removal_has_no_activation_target() {
        let mut rows = windows(&[1]);
        let mut selected = 0;
        assert!(reconcile(&mut rows, &mut selected, &[]));
        assert_eq!(targets(selected, rows.len()).next(), None);
    }
    #[test]
    fn repeated_key_sequences_keep_selection_stable_on_cancel() {
        for n in [2, 6, 12] {
            let rows = windows(&(1..=n).collect::<Vec<_>>());
            let now = Instant::now();
            let mut controller = Controller {
                active: Some(Session::begin(rows, false, now, (0, 0), false)),
            };
            for _ in 0..100 {
                controller.command(NEXT, now);
                controller.command(PREV, now);
            }
            assert_eq!(controller.active.as_ref().map(|s| s.selected), Some(0));
            controller.command(CANCEL, now);
            assert!(controller.active.is_none());
        }
    }
}
