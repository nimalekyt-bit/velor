use config::ThemeConfig;
use config::schema::GlowEffect;
use core_types::{LayoutMode, TaskbarMode};
use physics::{Spring, SpringParams};
use tray_widgets::media_smtc::{send_media_next, send_media_play_pause, send_media_prev};

use crate::ipc_handler::load_active_theme;
use crate::state::VelorAppState;

pub const CC_BUBBLE_COUNT: usize = 14;

pub use crate::popup_host::{new_bloom_spring, step_popup_bloom};
pub struct CcAnimState {
    pub hover: [Spring; CC_BUBBLE_COUNT],
    pub press: [Spring; CC_BUBBLE_COUNT],
    pub mixer: Spring,
}

impl CcAnimState {
    pub fn animating(&self) -> bool {
        self.hover
            .iter()
            .chain(self.press.iter())
            .chain(std::iter::once(&self.mixer))
            .any(|s| !s.is_settled())
    }
    pub fn new() -> Self {
        Self {
            hover: [Spring::new(0.0); CC_BUBBLE_COUNT],
            press: [Spring::new(0.0); CC_BUBBLE_COUNT],
            mixer: Spring::new(0.0),
        }
    }

    pub fn step(
        &mut self,
        dt: f32,
        hover_idx: Option<usize>,
        press_idx: Option<usize>,
        mixer_open: bool,
        reduced: bool,
    ) -> bool {
        if reduced {
            let before = (self.hover_vals(), self.press_vals(), self.mixer.value);
            self.hover = std::array::from_fn(|i| Spring::new(f32::from(hover_idx == Some(i))));
            self.press = std::array::from_fn(|i| Spring::new(f32::from(press_idx == Some(i))));
            self.mixer = Spring::new(f32::from(mixer_open));
            return before != (self.hover_vals(), self.press_vals(), self.mixer.value);
        }
        let mut active = false;
        let hov_p = SpringParams {
            stiffness: 360.0,
            damping: 28.0,
        };
        let prs_p = SpringParams {
            stiffness: 520.0,
            damping: 30.0,
        };
        for i in 0..CC_BUBBLE_COUNT {
            self.hover[i].set_target(if hover_idx == Some(i) { 1.0 } else { 0.0 });
            self.press[i].set_target(if press_idx == Some(i) { 1.0 } else { 0.0 });
            active |= self.hover[i].step(dt, hov_p);
            active |= self.press[i].step(dt, prs_p);
        }
        self.mixer.set_target(if mixer_open { 1.0 } else { 0.0 });
        active |= self.mixer.step(
            dt,
            SpringParams {
                stiffness: 320.0,
                damping: 26.0,
            },
        );
        active
    }

    #[must_use]
    pub fn hover_vals(&self) -> [f32; CC_BUBBLE_COUNT] {
        std::array::from_fn(|i| self.hover[i].value.clamp(0.0, 1.0))
    }

    #[must_use]
    pub fn press_vals(&self) -> [f32; CC_BUBBLE_COUNT] {
        std::array::from_fn(|i| self.press[i].value.clamp(0.0, 1.0))
    }
}

pub fn toggle_replace_taskbar(guard: &mut VelorAppState) {
    guard.config.taskbar_mode = if guard.config.taskbar_mode == TaskbarMode::ReplaceWindows {
        TaskbarMode::KeepWindows
    } else {
        guard.config.layout = LayoutMode::DualBar;
        TaskbarMode::ReplaceWindows
    };
    guard.config_dirty = true;
}

pub fn handle_studio_click(
    lx: f32,
    ly: f32,
    has_media: bool,
    guard: &mut VelorAppState,
    theme: &mut ThemeConfig,
) {
    if has_media && ly >= 114.0 {
        if lx < 242.0 {
            send_media_prev();
        } else if lx < 292.0 {
            send_media_play_pause();
        } else {
            send_media_next();
        }
        return;
    }
    if ly < 114.0 {
        shift_theme(1, guard, theme);
        return;
    }
    if lx < 242.0 {
        shift_theme(-1, guard, theme);
    } else if lx < 292.0 {
        guard.config.glow_effect = match guard.config.glow_effect {
            GlowEffect::Auto => GlowEffect::SoftBloom,
            GlowEffect::SoftBloom => GlowEffect::LiquidFlow,
            GlowEffect::LiquidFlow => GlowEffect::NeonRing,
            GlowEffect::NeonRing => GlowEffect::AuroraPrism,
            GlowEffect::AuroraPrism => GlowEffect::PulseWave,
            GlowEffect::PulseWave => GlowEffect::Off,
            GlowEffect::Off => GlowEffect::Auto,
        };
        guard.config_dirty = true;
    } else {
        shift_theme(1, guard, theme);
    }
}

fn shift_theme(delta: isize, guard: &mut VelorAppState, theme: &mut ThemeConfig) {
    let ids = ThemeConfig::builtin_ids();
    let len = ids.len() as isize;
    let cur = ids
        .iter()
        .position(|&id| id == guard.config.active_theme)
        .unwrap_or(0) as isize;
    let next = (cur + delta).rem_euclid(len) as usize;
    guard.config.active_theme = ids[next].to_owned();
    *theme = load_active_theme(&guard.config, guard.safe_mode);
    guard.backdrop_refresh_requested = true;
    guard.config_dirty = true;
}

pub fn hit_circle(lx: f32, ly: f32, cx: f32, cy: f32, r: f32) -> bool {
    let (dx, dy) = (lx - cx, ly - cy);
    dx * dx + dy * dy <= r * r
}

pub fn is_dark_tint(tint: [f32; 4]) -> bool {
    0.2126 * tint[0] + 0.7152 * tint[1] + 0.0722 * tint[2] < 0.46
}

#[allow(clippy::too_many_arguments)]
pub fn build_spot_icon_draws<'a>(
    paths: &[(usize, String)],
    icon_cache: &'a render_engine::icon_atlas::IconGpuCache,
    pad_px: f32,
    s: f32,
    base_y: f32,
    row_h: f32,
    slide_y: f32,
    alpha: f32,
) -> (Vec<render_engine::materials::IconDrawItem<'a>>, Vec<usize>) {
    let mut draws = Vec::with_capacity(paths.len());
    let mut rows = Vec::with_capacity(paths.len());
    for (r, p) in paths {
        if let Some(srv) = icon_cache.get(p) {
            let y = base_y + *r as f32 * row_h;
            draws.push(render_engine::materials::IconDrawItem::plain(
                [pad_px + 24.0 * s, pad_px + (y + 7.0) * s + slide_y],
                [28.0 * s, 28.0 * s],
                0.0,
                alpha,
                srv,
            ));
            rows.push(*r);
        }
    }
    (draws, rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reduced_motion_settles_controls_and_does_not_queue_more_frames() {
        let mut a = CcAnimState::new();
        assert!(a.step(0.016, Some(7), Some(7), true, true));
        assert_eq!(a.mixer.value, 1.);
        assert_eq!(a.hover_vals()[7], 1.);
        assert_eq!(a.press_vals()[7], 1.);
        assert!(!a.step(0.016, Some(7), Some(7), true, true));
        assert!(a.step(0.016, None, None, false, true));
        assert_eq!(a.mixer.value, 0.);
        assert!(!a.step(0.016, None, None, false, true));
    }
}
