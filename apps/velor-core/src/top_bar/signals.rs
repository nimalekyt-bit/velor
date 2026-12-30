use super::*;
use tray_widgets::keyboard_layout::read_keyboard_layout_cached;
use tray_widgets::media_smtc::media_change;
use win_platform::keyboard_hook::caps_lock;
use win_platform::power_monitor::{BrightnessWatch, brightness_percent};

pub(super) struct Feed {
    _brightness: Option<BrightnessWatch>,
    level: Option<u8>,
    caps: bool,
    last_hkl: isize,
    layout_checked: Instant,
    on_battery: Option<bool>,
    warned_low: bool,
    revision: u64,
}
impl Feed {
    pub fn new(watch: bool) -> Self {
        Self {
            _brightness: watch.then(BrightnessWatch::subscribe).flatten(),
            level: brightness_percent(),
            caps: caps_lock(),
            last_hkl: 0,
            layout_checked: Instant::now(),
            on_battery: None,
            warned_low: false,
            revision: 0,
        }
    }
}
impl TopBarController {
    pub(super) fn poll_on_event(&mut self, i18n: &I18nService, hud: bool) {
        let now = Instant::now();
        let fg = win_platform::win_event_hook::foreground_revision();
        let power = win_platform::power_monitor::state_watch::revision();
        let language = win_platform::input_locale::revision();
        if now >= self.widget_deadline
            || self.foreground_revision != fg
            || self.power_revision != power
            || self.language_revision != language
        {
            self.foreground_revision = fg;
            self.power_revision = power;
            self.language_revision = language;
            self.last_poll = now;
            self.widget_deadline = now
                + if hud {
                    std::time::Duration::from_millis(500)
                } else {
                    crate::runtime::idle::minute_delay()
                };
            self.needs_redraw |= hud;
            self.poll_widgets(i18n);
        }
    }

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
        // HSHELL_LANGUAGE does not fire reliably for Alt+Shift / Win+Space in
        // Electron/Chrome/UWP apps, so run a zero-alloc HKL poll every 300ms.
        if now.saturating_duration_since(self.feed.layout_checked)
            >= std::time::Duration::from_millis(300)
        {
            self.feed.layout_checked = now;
            let was_init = self.feed.last_hkl != 0;
            if let Some(snap) = read_keyboard_layout_cached(&mut self.feed.last_hkl)
                && snap.short_tag != self.layout_tag
            {
                let tag = snap.short_tag;
                if was_init && !self.layout_tag.is_empty() {
                    self.island.notify(Notice::Layout(tag.clone()), now);
                }
                self.layout_tag = tag;
                self.compute_zones();
                self.needs_redraw = true;
            }
        }
    }
    pub fn island_deadline(&self) -> Option<Instant> {
        self.island
            .deadline()
            .into_iter()
            .chain(self.popup.as_ref().and_then(|p| p.deadline()))
            .chain(Some(self.widget_deadline))
            .chain(Some(
                self.feed.layout_checked + std::time::Duration::from_millis(350),
            ))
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
        self.island
            .set_privacy(g.privacy.camera, g.privacy.microphone);
        if let Some(pct) = self.battery_pct {
            let prev = self.feed.on_battery.replace(g.on_battery);
            if prev.is_some() && prev != Some(g.on_battery) && !g.on_battery {
                self.island.notify(
                    Notice::Battery {
                        pct,
                        charging: true,
                    },
                    now,
                );
                self.feed.warned_low = false;
            } else if g.on_battery && pct <= 20 && !self.feed.warned_low {
                self.island.notify(
                    Notice::Battery {
                        pct,
                        charging: false,
                    },
                    now,
                );
                self.feed.warned_low = true;
            } else if !g.on_battery || pct > 25 {
                self.feed.warned_low = false;
            }
        }
        self.island.set_battery(g.on_battery);
        let slot = self.island_slot(g.config.perf_hud_enabled);
        self.needs_redraw |= self
            .island
            .tick(now, dt, reduced, slot, self.scale, &g.audio_bands);
        if self.island.take_chime() {
            win_platform::live_desktop::play_alert_chime();
        }
    }
}
