//! Per-bar state. No polling, animation thread or timer runs inside the pill.
//! The owner supplies event snapshots, local physical bounds and an absolute clock.
use physics::{Spring, SpringParams};
use std::time::{Duration, Instant};
use tray_widgets::media_smtc::MediaNowPlaying;

mod art;
mod draw;
mod effects;
mod input;
#[cfg(test)]
mod tests;
mod timer;
pub(crate) use timer::Preset;
mod popup;
pub(crate) use popup::TimerView;

use timer::Timer;
const SKY: [f32; 3] = [0.30, 0.74, 1.0];
const MINT: [f32; 3] = [0.19, 0.88, 0.71];
const ROSE: [f32; 3] = [1.0, 0.32, 0.41];
const OSD_HOLD: Duration = Duration::from_millis(1550);
const TIMER_DONE_HOLD: Duration = Duration::from_millis(5500);
const BREAK_HOLD: Duration = Duration::from_millis(4000);
const PAUSE_IDLE_DELAY: Duration = Duration::from_secs(6);
const FRAME: Duration = Duration::from_millis(8);

#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    Layout(String),
    Caps(bool),
    Volume { level: f32, muted: bool },
    Brightness(f32),
    TimerDone { is_break: bool },
    Battery { pct: u8, charging: bool },
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Action {
    Previous,
    PlayPause,
    Next,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Idle,
    Player,
    Timer,
    Recording,
    Download,
    Osd,
}

/// Input for download and recording providers. Only explicit recording
/// signals should light the indicator, regardless of which apps are running.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Activity {
    pub download_percent: Option<u8>,
    pub recording: bool,
}

pub struct Island {
    media: Option<MediaNowPlaying>,
    paused_since: Option<Instant>,
    media_dormant: bool,
    revision: u64,
    art: art::Cover,
    expanded: bool,
    presets: bool,
    swap_primary: bool,
    orb_hover: bool,
    chime_pending: bool,
    osd: Option<(Notice, Instant)>,
    download: Option<u8>,
    recording: bool,
    mic_active: bool,
    cam_active: bool,
    timer: Timer,
    width: Spring,
    hover: Spring,
    effects: effects::Effects,
    battery: bool,
    hovered: bool,
    bounds: Option<[f32; 4]>,
    scale: f32,
    color: [Spring; 3],
    levels: [u8; 5],
    dirty: bool,
    next: Option<Instant>,
}

impl Default for Island {
    fn default() -> Self {
        Self {
            media: None,
            paused_since: None,
            media_dormant: false,
            revision: 0,
            art: art::Cover::default(),
            expanded: false,
            presets: false,
            swap_primary: false,
            orb_hover: false,
            chime_pending: false,
            osd: None,
            download: None,
            recording: false,
            mic_active: false,
            cam_active: false,
            timer: Timer::default(),
            width: Spring::new(0.),
            hover: Spring::new(0.),
            effects: Default::default(),
            battery: false,
            hovered: false,
            bounds: None,
            scale: 1.,
            color: SKY.map(Spring::new),
            levels: [0; 5],
            dirty: true,
            next: None,
        }
    }
}

impl Island {
    pub fn media(&self) -> Option<&MediaNowPlaying> {
        self.media.as_ref()
    }

    /// Called on a new SMTC snapshot. Repeated snapshots leave the GPU cache alone.
    pub fn set_media(&mut self, mut media: Option<MediaNowPlaying>) {
        if let Some(track) = media.as_mut()
            && track.art_accent.is_none()
            && let Some((_, _, rgba)) = track.art_rgba.as_ref()
            && !rgba.is_empty()
        {
            track.art_accent = Some(win_platform::image_decode::dominant_vibrant_rgb(rgba));
        }
        if self.media != media {
            self.revision = self.revision.wrapping_add(1);
            if self
                .media
                .as_ref()
                .map(|m| (&m.title, &m.artist, m.is_playing, m.art_accent))
                != media
                    .as_ref()
                    .map(|m| (&m.title, &m.artist, m.is_playing, m.art_accent))
            {
                self.effects.kick();
            }
        }
        if let (Some(old), Some(new)) = (&self.media, &media) {
            if old.title == new.title
                && old.artist == new.artist
                && old.art_rgba == new.art_rgba
                && old.art_accent == new.art_accent
            {
                self.dirty |= old.is_playing != new.is_playing;
                self.media = media;
                return;
            }
        } else if self.media.is_none() && media.is_none() {
            return;
        }
        let lost = self.media.is_some() && media.is_none();
        self.media = media;
        self.art.invalidate();
        if lost && !self.presets && !self.timer.active() {
            self.expanded = false;
        }
        self.dirty = true;
    }

    pub fn notify(&mut self, notice: Notice, now: Instant) {
        self.effects.kick();
        self.osd = Some((notice, now + OSD_HOLD));
        self.dirty = true;
    }

    /// A producer publishes only changes. None means no download. Never infer
    /// recording from process names: a running OBS instance may be idle.
    pub fn set_activity(&mut self, download_percent: Option<u8>, recording: bool) {
        let value = download_percent.map(|n| n.min(100));
        let changed = self.download != value || self.recording != recording;
        self.dirty |= changed;
        if changed {
            self.effects.kick();
        }
        self.download = value;
        self.recording = recording;
    }

    pub fn set_privacy(&mut self, camera: bool, microphone: bool) {
        if self.cam_active != camera || self.mic_active != microphone {
            self.cam_active = camera;
            self.mic_active = microphone;
            self.dirty = true;
        }
    }

    pub fn set_expanded(&mut self, expanded: bool) {
        self.dirty |= self.expanded != expanded;
        self.expanded = expanded;
        if !expanded {
            self.presets = false;
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.next
    }

    pub fn rect(&self) -> Option<[f32; 4]> {
        self.bounds
    }

    pub fn accent(&self) -> [f32; 3] {
        self.color.map(|v| v.value.clamp(0., 1.))
    }

    pub fn hit_orb(&self, x: f32, y: f32) -> bool {
        let [ox, oy, r, _] = self.orb();
        r > 0. && (x - ox).powi(2) + (y - oy).powi(2) <= (r + 1.5 * self.scale).powi(2)
    }

    pub fn hit_main(&self, x: f32, y: f32) -> bool {
        self.bounds.is_some_and(|[l, t, w, h]| {
            let r = h * 0.5;
            let dx = x - x.clamp(l + r, l + w - r);
            let dy = y - (t + r);
            dx * dx + dy * dy <= r * r
        })
    }

    pub fn hit(&self, x: f32, y: f32) -> bool {
        self.hit_orb(x, y) || self.hit_main(x, y)
    }

    pub fn take_chime(&mut self) -> bool {
        std::mem::take(&mut self.chime_pending)
    }

    fn media_live(&self) -> bool {
        self.media.is_some() && !self.media_dormant
    }

    fn page(&self) -> Page {
        let media_live = self.media_live();
        if self.osd.is_some() {
            Page::Osd
        } else if media_live && self.timer.active() && self.swap_primary {
            Page::Timer
        } else if media_live {
            Page::Player
        } else if self.timer.active() {
            Page::Timer
        } else if self.recording && !self.expanded {
            Page::Recording
        } else if self.download.is_some() && !self.expanded {
            Page::Download
        } else {
            Page::Idle
        }
    }

    fn target(&self) -> (f32, [f32; 3]) {
        match self.page() {
            Page::Idle => (if self.hovered { 60. } else { 52. }, SKY),
            Page::Player => {
                let color = self.media().and_then(|m| m.art_accent).unwrap_or(SKY);
                (76., color)
            }
            Page::Recording => (108., ROSE),
            Page::Download => (130., SKY),
            Page::Timer => (96., MINT),
            Page::Osd => {
                let width = match self.osd.as_ref().map(|(n, _)| n) {
                    Some(Notice::Caps(_)) => 122.,
                    Some(Notice::Layout(_)) => 74.,
                    Some(Notice::TimerDone { .. }) => 176.,
                    Some(Notice::Battery { .. }) => 168.,
                    _ => 164.,
                };
                let alert_color = match self.osd.as_ref().map(|(n, _)| n) {
                    Some(Notice::TimerDone { .. }) => MINT,
                    Some(Notice::Battery { charging: true, .. }) => [0.22, 0.88, 0.44],
                    Some(Notice::Battery {
                        charging: false,
                        pct,
                    }) if *pct <= 20 => [1.0, 0.58, 0.14],
                    _ => SKY,
                };
                (width, alert_color)
            }
        }
    }

    /// bounds = [x, y, width, height] of the free interval between existing zones.
    /// Time is absolute for expirations, relative only for the interruptible springs.
    #[allow(clippy::too_many_lines)]
    pub fn tick(
        &mut self,
        now: Instant,
        dt: f32,
        reduced: bool,
        bounds: [f32; 4],
        scale: f32,
        bands: &[f32; 16],
    ) -> bool {
        let mut dirty = std::mem::take(&mut self.dirty);
        if self.osd.as_ref().is_some_and(|(_, until)| now >= *until) {
            let was_done = matches!(
                self.osd.as_ref().map(|(n, _)| n),
                Some(Notice::TimerDone { is_break: false })
            );
            self.osd = None;
            if was_done && self.timer.seconds == 0 && !self.timer.running() {
                self.timer = Timer::default();
            }
            dirty = true;
        }
        let (timer_dirty, timer_ev) = self.timer.update(now);
        dirty |= timer_dirty;
        match timer_ev {
            timer::TimerEvent::Finished => {
                self.swap_primary = false;
                self.effects.kick();
                self.osd = Some((Notice::TimerDone { is_break: false }, now + TIMER_DONE_HOLD));
                self.chime_pending = true;
                if !self.presets {
                    self.expanded = false;
                }
                dirty = true;
            }
            timer::TimerEvent::BreakStarted => {
                self.effects.kick();
                self.osd = Some((Notice::TimerDone { is_break: true }, now + BREAK_HOLD));
                self.chime_pending = true;
                dirty = true;
            }
            timer::TimerEvent::None => {}
        }
        if self.media.as_ref().is_some_and(|m| !m.is_playing) {
            self.paused_since.get_or_insert(now);
        } else {
            self.paused_since = None;
        }
        let dormant = self
            .paused_since
            .is_some_and(|t| now.saturating_duration_since(t) >= PAUSE_IDLE_DELAY);
        if dormant != self.media_dormant {
            self.media_dormant = dormant;
            dirty = true;
        }
        let [left, top, max_width, bar_h] = bounds;
        if !bounds.iter().all(|v| v.is_finite())
            || !scale.is_finite()
            || scale <= 0.
            || max_width < 60. * scale
            || bar_h < 18. * scale
        {
            self.next = None;
            return self.bounds.take().is_some();
        }
        let (width, accent) = self.target();
        let (mode, progress) = self.secondary();
        let allow = max_width / scale >= width + 28.;
        dirty |= self.effects.tick(
            mode,
            progress,
            allow,
            self.hovered,
            self.orb_hover,
            self.expanded,
            dt,
            reduced,
            self.battery,
        );
        let snap = reduced || self.bounds.is_none();
        let previous = self.accent();
        // A narrow gap can fit only the compact face, even if the logical
        // page expands. Settle against its visible width to avoid phantom frames.
        let reserve = 28. * self.effects.split.0.value.clamp(0., 1.);
        let width = width.min(max_width / scale - reserve);
        let mut moving = advance(&mut self.width, width, dt, snap, false);
        for (spring, channel) in self.color.iter_mut().zip(accent) {
            let value = if channel.is_finite() {
                channel.clamp(0., 1.)
            } else {
                0.5
            };
            moving |= advance(spring, value, dt, snap, true);
        }
        moving |= advance(&mut self.hover, f32::from(self.hovered), dt, snap, true);
        let w = (self.width.value * scale).clamp(52. * scale, max_width);
        let h = (20. * scale).min(bar_h);
        let rect = Some([
            left + (max_width - w - reserve * scale) * 0.5,
            top + (bar_h - h) * 0.5,
            w,
            h,
        ]);
        let levels = if !reduced
            && self.page() == Page::Player
            && self.media().is_some_and(|m| m.is_playing)
        {
            meter(bands)
        } else {
            [0; 5]
        };
        dirty |= self.bounds != rect
            || self.levels != levels
            || self.scale != scale
            || previous != self.accent();
        self.bounds = rect;
        self.scale = scale;
        self.levels = levels;
        moving |= self.effects.moving();
        self.next = [
            moving.then_some(now + self.frame_interval()),
            self.osd.as_ref().map(|(_, until)| *until),
            self.timer.deadline(now),
            self.paused_since
                .filter(|_| !self.media_dormant)
                .map(|t| t + PAUSE_IDLE_DELAY),
        ]
        .into_iter()
        .flatten()
        .min();
        dirty
    }
}

fn advance(spring: &mut Spring, target: f32, dt: f32, snap: bool, tint: bool) -> bool {
    if snap {
        *spring = Spring::new(target);
        return false;
    }
    spring.set_target(target);
    if spring.value == target && spring.velocity == 0. {
        return false;
    }
    let params = if tint {
        SpringParams {
            stiffness: 256.,
            damping: 32.,
        }
    } else {
        SpringParams {
            stiffness: crate::tokens::SPRING_K,
            damping: crate::tokens::SPRING_D,
        }
    };
    spring.step(dt, params)
}

fn meter(bands: &[f32; 16]) -> [u8; 5] {
    [(0, 2), (2, 5), (5, 8), (8, 12), (12, 16)].map(|(a, b)| {
        let peak = bands[a..b].iter().copied().fold(0f32, f32::max);
        (peak.clamp(0., 1.).sqrt() * 12.).round() as u8
    })
}
