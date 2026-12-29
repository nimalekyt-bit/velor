use super::*;
use tray_widgets::media_smtc::media_change;
use win_platform::keyboard_hook::caps_lock;
use win_platform::power_monitor::{BrightnessWatch, brightness_percent};

pub(super) struct Feed {
    _brightness: Option<BrightnessWatch>,
    level: Option<u8>,
    caps: bool,
    revision: u64,
}
impl Feed {
    pub fn new(watch: bool) -> Self {
        Self {
            _brightness: watch.then(BrightnessWatch::subscribe).flatten(),
            level: brightness_percent(),
            caps: caps_lock(),
            revision: 0,
        }
    }
}
impl TopBarController {
    pub fn volume_notice(&mut self, audio: AudioEndpointSnapshot) -> bool {
        if !self.visible || self.island.rect().is_none() {
            return false;
        }
        self.audio = Some(audio);
        self.island.notify(
            Notice::Volume {
                level: audio.volume_scalar,
                muted: audio.muted,
            },
            Instant::now(),
        );
        true
    }
    pub(super) fn observe_signals(&mut self, audio: Option<AudioEndpointSnapshot>) {
        if self.audio != audio {
            self.audio = audio;
            self.needs_redraw = true;
        }
        if let Some(media) = media_change(&mut self.feed.revision) {
            self.island.set_media(media);
        }
        let now = Instant::now();
        if let Some(level) = brightness_percent()
            && self.feed.level.replace(level).map_or_else(
                win_platform::power_monitor::brightness_was_adjusted,
                |prev| prev != level,
            )
        {
            self.island
                .notify(Notice::Brightness(f32::from(level) / 100.), now);
        }
        let caps = caps_lock();
        if caps != self.feed.caps {
            self.feed.caps = caps;
            self.island.notify(Notice::Caps(caps), now);
        }
    }
    pub fn island_deadline(&self) -> Option<Instant> {
        self.island
            .deadline()
            .into_iter()
            .chain(self.popup.as_ref().and_then(|p| p.deadline()))
            .min()
            .filter(|_| self.visible)
    }
    pub(super) fn step_island(&mut self, now: Instant, dt: f32, g: &VelorAppState) {
        self.needs_redraw |= self.net_connected != g.internet_connected;
        self.net_connected = g.internet_connected;
        self.needs_redraw |= self.privacy != g.privacy;
        self.privacy = g.privacy;
        let reduced = g.config.animation_preset == AnimationPreset::ReduceMotion;
        self.island.set_activity(
            g.island_activity.download_percent,
            g.island_activity.recording,
        );
        self.island.set_battery(g.on_battery);
        let slot = self.island_slot(g.config.perf_hud_enabled);
        self.needs_redraw |= self
            .island
            .tick(now, dt, reduced, slot, self.scale, &g.audio_bands);
    }
}
