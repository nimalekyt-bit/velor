//! A persistent caption follows the physical icon anchor. Text layout is
//! measured once per title/DPI change, independently of spring updates.
use super::{
    DockPosition, OverlayDrawCmd as Cmd, OverlayTextAlign, RenderContext, ThemeConfig,
    VelorAppState,
};
use config::schema::AnimationPreset;
use physics::{Spring, SpringParams};

const FONT: f32 = 13.5;
const HEIGHT: f32 = 34.0;
const CHANGE_SEC: f32 = 0.135;

// Use the title segment containing the executable name, keeping the original
// spacing and capitalization. If there is no reliable match, preserve the
// caption (e.g. documents, packaged apps and virtual dock items).
fn short_title<'a>(title: &'a str, path: &str) -> &'a str {
    let title = title.trim();
    if title.len() < 16 || !title.contains(['—', '–', '-', '|', '·']) {
        return title;
    }
    let Some(stem) = std::path::Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
    else {
        return title;
    };
    let key = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let app = key(stem);
    if app.chars().count() < 3 {
        return title;
    }
    for separator in [" — ", " – ", " - ", " | ", " · "] {
        if !title.contains(separator) {
            continue;
        }
        if let Some(name) = title.split(separator).map(str::trim).find(|name| {
            let candidate = key(name);
            candidate == app
                || (candidate.ends_with(&app)
                    && app.chars().count() >= 4
                    && name
                        .split_whitespace()
                        .last()
                        .is_some_and(|last| key(last) == app))
        }) {
            return name;
        }
    }
    title
}

pub struct DockTooltip {
    label: String,
    running: bool,
    previous: String,
    scale: f32,
    x: Spring,
    y: Spring,
    width: Spring,
    visibility: Spring,
    progress: f32,
}

impl Default for DockTooltip {
    fn default() -> Self {
        Self {
            label: String::new(),
            running: false,
            previous: String::new(),
            scale: 0.,
            x: Spring::new(0.),
            y: Spring::new(0.),
            width: Spring::new(0.),
            visibility: Spring::new(0.),
            progress: 1.,
        }
    }
}

impl DockTooltip {
    pub fn tick(&mut self, dt: f32, show: bool, reduced: bool) -> bool {
        let target = f32::from(show);
        if reduced {
            let changed = self.visibility.value != target || self.progress < 1.;
            self.visibility = Spring::new(target);
            self.progress = 1.;
            self.previous.clear();
            if !show {
                self.label.clear();
            }
            return changed;
        }
        self.visibility.set_target(target);
        let mut active = self.visibility.step(
            dt,
            SpringParams {
                stiffness: if show { 620. } else { 450. },
                damping: if show { 45. } else { 42. },
            },
        );
        if self.visibility.value < 0.01 && !show {
            self.label.clear();
            self.previous.clear();
            self.progress = 1.;
            return active;
        }
        let glide = SpringParams {
            stiffness: 1060.,
            damping: 61.,
        };
        active |= self.x.step(dt, glide);
        active |= self.y.step(dt, glide);
        active |= self.width.step(
            dt,
            SpringParams {
                stiffness: 1650.,
                damping: 80.,
            },
        );
        if self.progress < 1. {
            self.progress = (self.progress + dt / CHANGE_SEC).min(1.);
            if self.progress >= 1. {
                self.previous.clear();
            }
            active = true;
        }
        active
    }

    fn follow(
        &mut self,
        label: &str,
        anchor: [f32; 2],
        scale: f32,
        reduced: bool,
        measure: impl FnOnce() -> f32,
    ) {
        let dpi_changed = (self.scale - scale).abs() > 0.001;
        let snap = reduced || self.label.is_empty() || self.visibility.value < 0.03 || dpi_changed;
        if self.label != label || dpi_changed {
            if snap {
                self.previous.clear();
                self.progress = 1.;
            } else if self.progress >= 0.5 {
                self.previous.clone_from(&self.label);
                self.progress = 0.;
            }
            self.label.clear();
            self.label.push_str(label);
            self.scale = scale;
            self.width
                .set_target((measure().ceil() + 42. * scale).clamp(78. * scale, 326. * scale));
        }
        if snap {
            self.x = Spring::new(anchor[0]);
            self.y = Spring::new(anchor[1]);
            self.width = Spring::new(self.width.target);
        } else {
            self.x.set_target(anchor[0]);
            self.y.set_target(anchor[1]);
        }
    }

    fn bounds(&self, position: DockPosition, size: (u32, u32), scale: f32, alpha: f32) -> [f32; 4] {
        let sw = size.0 as f32;
        let sh = size.1 as f32;
        let pad = (5. * scale).min(sw * 0.1).min(sh * 0.1);
        let gap = (5. + 6. * alpha) * scale;
        let ax = self.x.value;
        let ay = self.y.value;
        let room = match position {
            DockPosition::Left => sw - ax - gap - pad,
            DockPosition::Right => ax - gap - pad,
            _ => sw - 2. * pad,
        };
        let w = self
            .width
            .value
            .min(room.max(40. * scale))
            .min(sw - 2. * pad)
            .max(1.);
        let h = (HEIGHT * scale).min(sh - 2. * pad).max(1.);
        let (x, y) = match position {
            DockPosition::Bottom => (ax - w * 0.5, ay - h - gap),
            DockPosition::Top => (ax - w * 0.5, ay + gap),
            DockPosition::Left => (ax + gap, ay - h * 0.5),
            DockPosition::Right => (ax - w - gap, ay - h * 0.5),
        };
        [
            x.clamp(pad, (sw - w - pad).max(pad)),
            y.clamp(pad, (sh - h - pad).max(pad)),
            w,
            h,
        ]
    }
}

pub fn sync_tooltip_target(
    guard: &mut VelorAppState,
    hovered_tip: &Option<(String, [f32; 2])>,
    scale: f32,
    overlay: Option<&render_engine::D2DOverlayRenderer>,
) {
    let Some((label, anchor)) = hovered_tip else {
        return;
    };
    let reduced = guard.config.animation_preset == AnimationPreset::ReduceMotion;
    let app = guard.hovered_index.and_then(|i| guard.apps.get(i));
    let label = app.map_or(label.as_str(), |a| short_title(label, &a.exe_path));
    guard.tooltip.running = app.is_some_and(|a| a.window_count > 0);
    guard.tooltip.follow(label, *anchor, scale, reduced, || {
        overlay
            .and_then(|o| o.measure_text_width(label, FONT * scale, true))
            .unwrap_or_else(|| label.chars().take(40).count() as f32 * 7.8 * scale)
    });
}

pub fn draw_dock_tooltip(
    theme: &ThemeConfig,
    scale: f32,
    guard: &VelorAppState,
    rctx: &RenderContext,
) {
    let tip = &guard.tooltip;
    let alpha = tip.visibility.value.clamp(0., 1.);
    if tip.label.is_empty() || alpha < 0.025 {
        return;
    }
    let Some(overlay) = &rctx.overlay else {
        return;
    };
    let Ok(surface) = rctx.dcomp.backbuffer_surface() else {
        return;
    };
    let rect = tip.bounds(guard.config.position, rctx.dcomp.size(), scale, alpha);
    overlay.draw_on_surface(&surface, &commands(tip, theme, rect, scale, alpha));
}

fn commands(tip: &DockTooltip, theme: &ThemeConfig, rect: [f32; 4], s: f32, a: f32) -> Vec<Cmd> {
    let [x, y, w, h] = rect;
    let dark = crate::control_center_anim::is_dark_tint(theme.tint_color);
    let c = theme.accent_color;
    let mut cmds = Vec::with_capacity(14);
    // Diffuse contact shadow below the tinted lens.
    for (spread, dy, weight) in [
        (4., 3., 0.036),
        (2.5, 2.5, 0.055),
        (1., 1.5, 0.10),
        (0., 1., 0.13),
    ] {
        let d = spread * s;
        cmds.push(Cmd::RoundedPill {
            x: x - d,
            y: y + dy * s - d,
            w: w + 2. * d,
            h: h + 2. * d,
            radius: h * 0.5 + d,
            fill: [0.008, 0.014, 0.026, weight * a],
            border: [0.; 4],
        });
    }
    let (top, bottom, ink) = if dark {
        (
            [
                0.12 + c[0] * 0.15,
                0.16 + c[1] * 0.15,
                0.22 + c[2] * 0.15,
                0.85 * a,
            ],
            [0.039, 0.055, 0.092, 0.92 * a],
            [0.985, 0.99, 1.],
        )
    } else {
        (
            [1., 1., 1., 0.94 * a],
            [
                0.885 + 0.035 * c[0],
                0.90 + 0.035 * c[1],
                0.92 + 0.035 * c[2],
                0.96 * a,
            ],
            [0.045, 0.052, 0.082],
        )
    };
    cmds.push(Cmd::GradientPill {
        x,
        y,
        w,
        h,
        radius: h * 0.5,
        top,
        bottom,
        border: [1., 1., 1., if dark { 0.31 * a } else { 0.74 * a }],
    });
    push_rim(&mut cmds, rect, s, a, c, tip.running);
    push_labels(&mut cmds, tip, rect, s, a, ink);
    cmds
}

fn push_rim(
    cmds: &mut Vec<Cmd>,
    [x, y, w, h]: [f32; 4],
    s: f32,
    a: f32,
    c: [f32; 4],
    running: bool,
) {
    if w < 46. * s || h < 18. * s {
        return;
    }
    // Keep the catchlight and the tint entirely inside the capsule.
    cmds.push(Cmd::GradientPill {
        x: x + s,
        y: y + s,
        w: w - 2. * s,
        h: h - 2. * s,
        radius: h * 0.5 - s,
        top: [1., 1., 1., 0.09 * a],
        bottom: [c[0], c[1], c[2], 0.025 * a],
        border: [0.84, 0.93, 1., 0.11 * a],
    });
    cmds.push(Cmd::Line {
        x1: x + h * 0.5,
        y1: y + s,
        x2: x + w - h * 0.5,
        y2: y + s,
        width: 0.9 * s,
        color: [1., 1., 1., 0.40 * a],
    });
    let cx = x + 16. * s;
    let cy = y + h * 0.5;
    for (radius, brightness) in [(7., 0.10), (5., 0.20), (3.3, 0.92)] {
        let fill = if running {
            [c[0], c[1], c[2], a * brightness]
        } else {
            [0.55, 0.62, 0.73, a * brightness * 0.78]
        };
        cmds.push(Cmd::Circle {
            cx,
            cy,
            r: radius * s,
            fill,
        });
    }
    cmds.push(Cmd::Circle {
        cx: cx - s * 0.6,
        cy: cy - s * 0.95,
        r: 1.15 * s,
        fill: [1., 1., 1., 0.8 * a],
    });
}

fn push_labels(
    cmds: &mut Vec<Cmd>,
    tip: &DockTooltip,
    rect: [f32; 4],
    s: f32,
    a: f32,
    ink: [f32; 3],
) {
    let [x, y, w, h] = rect;
    let lead = if w >= 46. * s && h >= 18. * s {
        26.
    } else {
        6.
    };
    let text = |title: &str, dy: f32, opacity: f32| Cmd::Text {
        text: title.to_owned(),
        x: (x + lead * s).round(),
        y: (y + dy * s - 0.35 * s).round(),
        w: (w - (lead + 12.) * s).max(1.).round(),
        h: h.round(),
        color: [ink[0], ink[1], ink[2], a * opacity],
        size_px: FONT * s,
        bold: true,
        align: OverlayTextAlign::Center,
    };
    let fade = |x: f32| {
        let t = x.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let old = 1. - fade(tip.progress / 0.64);
    let new = fade((tip.progress - 0.17) / 0.83);
    if old > 0.005 && !tip.previous.is_empty() {
        cmds.push(text(&tip.previous, -3. * (1. - old), old));
    }
    if new > 0.005 {
        cmds.push(text(&tip.label, 3. * (1. - new), new));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_the_application_without_guessing_document_names() {
        assert_eq!(
            short_title(
                "Яндекс Музыка — собираем музыку",
                r"C:\Player\Яндекс Музыка.exe"
            ),
            "Яндекс Музыка"
        );
        assert_eq!(
            short_title("Задача — Visual Studio Code", "Code.exe"),
            "Visual Studio Code"
        );
        assert_eq!(
            short_title("PulseProxy - Connected", "pulse-proxy.exe"),
            "PulseProxy"
        );
        assert_eq!(
            short_title("проект — документ", "writer.exe"),
            "проект — документ"
        );
        assert_eq!(short_title("Загрузки", ""), "Загрузки");
    }
    #[test]
    fn measures_once_and_crossfades_titles() {
        let mut tip = DockTooltip::default();
        tip.follow("ChatGPT", [120., 90.], 1., false, || 50.);
        tip.tick(0.05, true, false);
        tip.follow("ChatGPT", [128., 90.], 1., false, || {
            panic!("repeated measurement")
        });
        tip.follow("Телеграм", [200., 90.], 1., false, || 65.);
        assert_eq!(tip.previous, "ChatGPT");
        for _ in 0..12 {
            tip.tick(1. / 60., true, false);
        }
        assert!(tip.previous.is_empty());
        assert!((tip.width.value - 107.).abs() < 0.2);
    }
    #[test]
    fn reduced_motion_and_dpi_changes_snap_to_icon() {
        let mut tip = DockTooltip::default();
        tip.follow("Browser", [130., 60.], 1., false, || 76.);
        tip.tick(0.05, true, true);
        tip.follow("Browser", [230., 110.], 2., true, || 152.);
        assert_eq!(tip.width.value, 236.);
        assert_eq!(tip.x.value, 230.);
        assert_eq!(tip.visibility.value, 1.);
        assert!(tip.previous.is_empty());
    }
    #[test]
    fn interrupted_caption_swap_keeps_only_the_newest_target() {
        let mut tip = DockTooltip::default();
        tip.follow("First", [45., 60.], 1., false, || 60.);
        tip.tick(0.05, true, false);
        tip.follow("Second", [105., 60.], 1., false, || 70.);
        tip.tick(0.016, true, false);
        tip.follow("Third", [165., 60.], 1., false, || 80.);
        assert_eq!(tip.previous, "First");
        assert_eq!(tip.label, "Third");
        tip.tick(0.05, false, true);
        tip.follow("Fourth", [320., 60.], 1., false, || 90.);
        assert_eq!(tip.x.value, 320.);
        assert!(tip.previous.is_empty());
    }

    #[test]
    fn stays_in_bounds_at_every_edge() {
        for position in [
            DockPosition::Bottom,
            DockPosition::Top,
            DockPosition::Left,
            DockPosition::Right,
        ] {
            for scale in [1., 1.25, 1.5, 2.] {
                for anchor in [[5., 5.], [107., 47.], [238., 152.]] {
                    let mut tip = DockTooltip::default();
                    tip.follow("A long title", anchor, scale, false, || 900.);
                    let [x, y, w, h] = tip.bounds(position, (240, 160), scale, 1.);
                    assert!(x >= 0. && y >= 0. && x + w <= 240. && y + h <= 160.);
                }
            }
        }
    }
}
