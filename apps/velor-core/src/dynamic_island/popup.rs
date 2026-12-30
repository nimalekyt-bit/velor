use super::*;
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TimerView {
    pub seconds: u64,
    pub preset_seconds: u64,
    pub fraction: f32,
    pub running: bool,
    pub active: bool,
    pub label: &'static str,
}
impl Island {
    pub(super) fn frame_interval(&self) -> Duration {
        if self.battery {
            Duration::from_millis(33)
        } else {
            FRAME
        }
    }
    pub fn equalizer(&self) -> [u8; 5] {
        self.levels
    }
    pub fn set_battery(&mut self, battery: bool) {
        self.battery = battery;
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn player_page(&mut self) {
        self.presets = false;
        self.dirty = true;
    }
    pub fn expanded(&self) -> bool {
        self.expanded
    }
    pub fn set_hovered(&mut self, hovered: bool) {
        self.hovered = hovered;
        if !hovered {
            self.orb_hover = false;
        }
    }
    pub fn timer_page(&self) -> bool {
        self.presets || self.media.is_none()
    }
    pub fn show_timer(&mut self) {
        self.presets = true;
        self.expanded = true;
        self.dirty = true;
    }
    pub fn start_timer(&mut self, preset: Preset, now: Instant) {
        self.effects.kick();
        self.timer.start(preset, now);
        self.presets = true;
        self.dirty = true;
    }
    pub fn toggle_timer(&mut self, now: Instant) {
        self.timer.toggle(now);
        self.dirty = true;
    }
    pub fn adjust_timer(&mut self, delta_seconds: i64, now: Instant) {
        self.timer.adjust_seconds(delta_seconds, now);
        self.presets = true;
        self.dirty = true;
    }
    pub fn reset_timer(&mut self) {
        self.timer = Timer::default();
        self.presets = true;
        self.dirty = true;
    }
    pub fn timer_view(&self) -> TimerView {
        TimerView {
            seconds: self.timer.seconds,
            preset_seconds: self.timer.preset_seconds(),
            fraction: self.timer.fraction(),
            running: self.timer.running(),
            active: self.timer.active(),
            label: self.timer.mode.map_or("island-timer", |mode| mode.label()),
        }
    }
}
