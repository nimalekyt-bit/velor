//! Foreground artwork only. Glass and caustics are composited by the bar.
use super::{Island, Notice, Page, ROSE};
use crate::macos_icons::{push_speaker_icon, push_sun_icon};
use i18n::I18nService;
use render_engine::{OverlayDrawCmd as Cmd, OverlayTextAlign as Align};

type Color = [f32; 4];
struct Painter<'a> {
    commands: &'a mut Vec<Cmd>,
    locale: &'a I18nService,
    x: f32,
    cy: f32,
    width: f32,
    s: f32,
    fg: Color,
    accent: Color,
}
fn fade(mut color: Color, alpha: f32) -> Color {
    color[3] *= alpha;
    color
}
fn ink(accent: [f32; 3], fg: Color) -> Color {
    // Keep small symbols legible even when the art is nearly black or white.
    let [r, g, b] = std::array::from_fn(|i| accent[i] * 0.62 + fg[i] * 0.38);
    [r, g, b, fg[3]]
}
fn contrasting(color: Color) -> Color {
    if color[0] * 0.21 + color[1] * 0.72 + color[2] * 0.07 > 0.59 {
        [0.04, 0.06, 0.11, 1.]
    } else {
        [1., 1., 1., 1.]
    }
}

impl Island {
    pub fn draw(&self, commands: &mut Vec<Cmd>, fg: Color, locale: &I18nService) {
        let Some([x, y, w, h]) = self.rect() else {
            return;
        };
        let mut p = Painter {
            commands,
            locale,
            x,
            cy: y + h * 0.5,
            width: w / self.scale,
            s: self.scale,
            fg,
            accent: ink(self.accent(), fg),
        };
        let end = p.width - if self.secondary().0 > 0 { 28. } else { 6. };
        match self.page() {
            Page::Idle => p.idle(),
            Page::Player => p.player(self, end),
            Page::Osd => {
                if let Some((notice, _)) = &self.osd {
                    p.osd(notice);
                }
            }
            Page::Timer => p.timer(self, end),
            Page::Download => p.download(self.download.unwrap_or(0)),
            Page::Recording => p.recording(),
        }
        self.draw_secondary(p.commands);
        if self.recording && self.page() != Page::Recording && self.secondary().0 == 0 {
            p.dot(p.width - 4., -5., 2.1, [ROSE[0], ROSE[1], ROSE[2], 1.]);
        }
    }
}

impl Painter<'_> {
    fn dot(&mut self, x: f32, y: f32, r: f32, fill: Color) {
        self.commands.push(Cmd::Circle {
            cx: self.x + x * self.s,
            cy: self.cy + y * self.s,
            r: r * self.s,
            fill,
        });
    }
    fn pill(&mut self, x: f32, w: f32, h: f32, fill: Color) {
        if w <= 0. || h <= 0. {
            return;
        }
        self.commands.push(Cmd::RoundedPill {
            x: self.x + x * self.s,
            y: self.cy - h * 0.5 * self.s,
            w: w * self.s,
            h: h * self.s,
            radius: w.min(h) * 0.5 * self.s,
            fill,
            border: [0.; 4],
        });
    }
    fn text(&mut self, text: String, x: f32, w: f32, size: f32, align: Align, bold: bool) {
        if w < 5. {
            return;
        }
        self.commands.push(Cmd::Text {
            text,
            x: self.x + x * self.s,
            y: self.cy - 9. * self.s,
            w: w * self.s,
            h: 18. * self.s,
            color: if bold { self.fg } else { fade(self.fg, 0.83) },
            size_px: size * self.s,
            bold,
            align,
        });
        if let Some(Cmd::Text {
            text,
            x,
            y,
            w,
            h,
            color,
            size_px,
            bold,
            align,
        }) = self.commands.last().cloned()
            && text
                .bytes()
                .all(|b| b.is_ascii_digit() || b":%".contains(&b))
        {
            self.commands.pop();
            self.commands.push(Cmd::TabularText {
                text,
                x,
                y,
                w,
                h,
                color,
                size_px,
                bold,
                align,
            });
        }
    }
    fn clock(&mut self, x: f32, progress: Option<f32>, color: Color) {
        let cx = self.x + x * self.s;
        let cy = self.cy;
        let s = self.s;
        self.commands.push(Cmd::StrokeCircle {
            cx,
            cy,
            r: 5.4 * s,
            width: 1.4 * s,
            color: if progress.is_some() {
                fade(color, 0.28)
            } else {
                color
            },
        });
        if let Some(t) = progress {
            if t > 0. {
                self.commands.push(Cmd::Arc {
                    cx,
                    cy,
                    r: 5.4 * s,
                    start_deg: -90.,
                    sweep_deg: t * 359.8,
                    width: 1.65 * s,
                    color,
                });
            } else {
                self.dot(x, 0., 2., color);
            }
            return;
        }
        for (dx, dy) in [(0., -3.), (2.25, 1.2)] {
            self.commands.push(Cmd::Line {
                x1: cx,
                y1: cy,
                x2: cx + dx * s,
                y2: cy + dy * s,
                width: 1.25 * s,
                color,
            });
        }
    }
    fn idle(&mut self) {
        let middle = self.width * 0.5;
        self.pill(middle - 9., 18., 2.2, fade(self.accent, 0.45));
    }
    fn timer(&mut self, island: &Island, end: f32) {
        let clock = &island.timer;
        if end < 58. {
            self.clock(12., Some(clock.fraction()), self.accent);
            return;
        }
        self.clock(15., Some(clock.fraction()), self.accent);
        let seconds = clock.seconds;
        let time = format!("{:02}:{:02}", seconds / 60, seconds % 60);
        let finished = seconds == 0;
        if end >= 124.
            && let Some(mode) = clock.mode
        {
            let key = if finished {
                "island-finished"
            } else {
                mode.label()
            };
            self.text(
                self.locale.text(key),
                28.,
                end - 79.,
                11.,
                Align::Left,
                false,
            );
        }
        self.text(
            time,
            if end >= 124. { end - 47. } else { 23. },
            if end >= 124. { 44. } else { end - 25. },
            12.,
            Align::Center,
            true,
        );
        if !clock.running() && !island.expanded && !finished {
            self.pill(end - 5., 1.6, 7., self.accent);
            self.pill(end - 1., 1.6, 7., self.accent);
        }
    }

    fn download(&mut self, pct: u8) {
        self.clock(14., Some(f32::from(pct) * 0.01), self.accent);
        if self.width >= 126. {
            self.text(
                self.locale.text("island-download"),
                26.,
                self.width - 71.,
                11.,
                Align::Left,
                false,
            );
        }
        self.text(
            format!("{pct}%"),
            (self.width - 46.).max(22.),
            (self.width - 26.).min(40.),
            11.,
            Align::Center,
            true,
        );
    }
    fn recording(&mut self) {
        self.dot(14., 0., 5.8, fade(self.accent, 0.18));
        self.dot(14., 0., 3.3, [ROSE[0], ROSE[1], ROSE[2], 1.]);
        let label = if self.width > 80. {
            self.locale.text("island-recording")
        } else {
            "REC".into()
        };
        self.text(label, 25., self.width - 33., 11.5, Align::Center, true);
    }

    fn osd(&mut self, notice: &Notice) {
        let cx = self.x + 15. * self.s;
        match notice {
            Notice::Layout(layout) => self.text(
                layout.to_owned(),
                5.,
                self.width - 10.,
                12.,
                Align::Center,
                true,
            ),
            Notice::Caps(on) => {
                let state = self
                    .locale
                    .text(if *on { "island-on" } else { "island-off" });
                let label = if self.width >= 102. {
                    format!("Caps Lock  {state}")
                } else {
                    format!("⇪  {state}")
                };
                self.text(label, 5., self.width - 10., 11., Align::Center, true);
            }
            Notice::Volume { level, muted } => {
                push_speaker_icon(cx, self.cy, self.s, *level, *muted, self.fg, self.commands);
                if *muted {
                    self.text(
                        self.locale.text("island-muted"),
                        26.,
                        self.width - 35.,
                        11.,
                        Align::Center,
                        true,
                    );
                } else {
                    self.level(*level);
                }
            }
            Notice::Brightness(level) => {
                push_sun_icon(cx, self.cy, self.s, self.fg, self.commands);
                self.level(*level);
            }
        }
    }
    fn level(&mut self, level: f32) {
        let value = if level.is_finite() {
            level.clamp(0., 1.)
        } else {
            0.
        };
        let span = self.width - 77.;
        if span >= 12. {
            self.pill(29., span, 4., fade(self.fg, 0.22));
            self.pill(29., span * value, 4., self.accent);
        }
        self.text(
            format!("{}%", (value * 100.).round() as u8),
            (self.width - 47.).max(24.),
            (self.width - 28.).min(40.),
            11.,
            Align::Center,
            true,
        );
    }

    fn player(&mut self, island: &Island, end: f32) {
        let Some(media) = island.media() else {
            return;
        };
        if island.art_icon().is_none() {
            self.dot(13., 0., 6.5, self.accent);
            self.dot(13., 0., 4., fade(contrasting(self.accent), 0.76));
            self.dot(13., 0., 1.4, self.accent);
        }
        let room = end - 27.;
        if room < 25. {
            return;
        }
        let meter_left = end - 23.;
        if media.is_playing {
            for (i, value) in island.levels.iter().enumerate() {
                let base = [3., 6., 4., 7., 3.][i];
                let height = if island.levels == [0; 5] {
                    base
                } else {
                    2. + f32::from(*value)
                };
                self.pill(meter_left + i as f32 * 4., 2.35, height, self.accent);
            }
        } else {
            self.pill(meter_left + 5., 2.3, 9., self.accent);
            self.pill(meter_left + 10., 2.3, 9., self.accent);
        }
    }
}
