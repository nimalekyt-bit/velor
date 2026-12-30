use super::*;
use render_engine::{OverlayDrawCmd as Cmd, OverlayTextAlign as Align, glass::Pill};
mod content;
type Color = [f32; 4];
struct Painter<'a> {
    out: Vec<Cmd>,
    locale: &'a I18nService,
    s: f32,
    x: f32,
    y: f32,
    alpha: f32,
    accent: [f32; 3],
    width: f32,
}
impl IslandPopup {
    pub(super) fn render(
        &mut self,
        island: &Island,
        now: Instant,
        g: &VelorAppState,
        rctx: &mut RenderContext,
        locale: &I18nService,
    ) {
        let rect = self.body();
        let s = self.scale;
        let accent = self.motion.accent();
        let alpha = ((self.motion.height.value - 22.) / 32.).clamp(0., 1.);
        self.surface.clear(&rctx.gpu);
        self.render_material(now, g, rctx, rect, accent, alpha);
        self.ambient(rctx, rect, accent, alpha);
        let mut p = Painter {
            out: vec![],
            locale,
            s,
            x: rect[0],
            y: rect[1],
            alpha: self.motion.header_alpha() * alpha,
            accent,
            width: rect[2] / s,
        };
        if self.timer_page {
            p.timer(island.timer_view());
        } else {
            p.player(island);
        }
        let header = p.alpha;
        if !self.timer_page && header > 0.001 {
            let size = 62. * s * self.motion.art.value;
            let cover = [
                rect[0] + (18. + 31.) * s - size * 0.5,
                rect[1] + (16. + 31.) * s - size * 0.5,
                size,
                size,
            ];
            if let Some(art) = island.art_for(cover, header) {
                rctx.render_engine.draw_cover(
                    &rctx.gpu.context,
                    self.surface.rtv(),
                    art.srv,
                    cover,
                    11. * s,
                    header,
                );
            }
        }
        p.alpha = self.motion.controls_alpha(layout::height(self.timer_page)) * alpha;
        p.buttons(self, island);
        if !self.timer_page {
            p.timeline(island, now);
        }
        if let Some(overlay) = &rctx.overlay
            && let Ok(surface) = self.surface.backbuffer_surface()
        {
            overlay.draw_on_surface(&surface, &p.out);
        }
        #[cfg(all(test, debug_assertions))]
        crate::popup_frames::capture(&self.surface, rctx);
        let _ = self.surface.present_immediate();
    }
    fn ambient(&self, rctx: &RenderContext, rect: [f32; 4], accent: [f32; 3], alpha: f32) {
        let s = self.scale;
        if let Some(overlay) = &rctx.overlay
            && let Ok(surface) = self.surface.backbuffer_surface()
        {
            overlay.draw_on_surface(
                &surface,
                &[
                    Cmd::PushClipRounded {
                        x: rect[0],
                        y: rect[1],
                        w: rect[2],
                        h: rect[3],
                        radius: self.motion.radius.value * self.scale,
                    },
                    Cmd::RadialGlow {
                        cx: rect[0] + 52. * s,
                        cy: rect[1] + 48. * s,
                        r: 108. * s,
                        color: [accent[0], accent[1], accent[2], 0.24 * alpha],
                    },
                    Cmd::PopClip,
                ],
            );
        }
    }
    fn render_material(
        &self,
        now: Instant,
        g: &VelorAppState,
        rctx: &mut RenderContext,
        rect: [f32; 4],
        accent: [f32; 3],
        alpha: f32,
    ) {
        let material = Pill {
            shadow: true,
            rect,
            effect: [5., self.motion.energy(), 0., 0.],
            time_sec: now.saturating_duration_since(self.opened_at).as_secs_f32(),
            accent,
            opacity: alpha,
            radius: self.motion.radius.value * self.scale,
            frost: 0.95,
            reduced: g.config.animation_preset == config::AnimationPreset::ReduceMotion,
            on_battery: g.on_battery,
            ..Default::default()
        };
        rctx.render_engine.draw_pill_glass(
            &rctx.gpu,
            self.surface.rtv(),
            self.capture.as_ref(),
            &material,
        );
    }
}
impl Painter<'_> {
    fn color(&self, color: Color) -> Color {
        [color[0], color[1], color[2], color[3] * self.alpha]
    }
    fn text(&mut self, text: String, r: [f32; 4], size: f32, bold: bool, dim: bool) {
        self.out.push(Cmd::Text {
            text,
            x: self.x + r[0] * self.s,
            y: self.y + r[1] * self.s,
            w: r[2] * self.s,
            h: r[3] * self.s,
            color: self.color([0.98, 0.99, 1., if dim { 0.68 } else { 1. }]),
            size_px: size * self.s,
            bold,
            align: Align::Left,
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
        }) = self.out.last().cloned()
            && text
                .bytes()
                .all(|b| b.is_ascii_digit() || b":%".contains(&b))
        {
            self.out.pop();
            self.out.push(Cmd::TabularText {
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
    fn pill(&mut self, r: [f32; 4], radius: f32, color: Color) {
        self.out.push(Cmd::RoundedPill {
            x: self.x + r[0] * self.s,
            y: self.y + r[1] * self.s,
            w: r[2] * self.s,
            h: r[3] * self.s,
            radius: radius * self.s,
            fill: self.color(color),
            border: [0.; 4],
        });
    }
    fn line(&mut self, a: [f32; 2], b: [f32; 2], color: Color, width: f32) {
        self.out.push(Cmd::Line {
            x1: self.x + a[0] * self.s,
            y1: self.y + a[1] * self.s,
            x2: self.x + b[0] * self.s,
            y2: self.y + b[1] * self.s,
            width: width * self.s,
            color: self.color(color),
        });
    }
    fn player(&mut self, island: &Island) {
        let Some(media) = island.media() else {
            return;
        };
        if island.art_icon().is_none() {
            self.pill(
                [18., 16., 62., 62.],
                11.,
                [self.accent[0], self.accent[1], self.accent[2], 0.7],
            );
        }
        self.text(media.title.clone(), [96., 19., 194., 26.], 15., true, false);
        self.text(
            media.artist.clone(),
            [96., 46., 190., 22.],
            12.,
            false,
            true,
        );
        if self.width < 326. {
            return;
        }
        for (i, level) in island.equalizer().into_iter().enumerate() {
            let idle_wave = [4., 8., 11., 7., 4.][i];
            let h = if media.is_playing {
                if island.equalizer() == [0; 5] {
                    idle_wave
                } else {
                    4. + f32::from(level).min(12.)
                }
            } else {
                [3., 4., 5., 4., 3.][i]
            };
            self.pill(
                [306. + i as f32 * 4., 54. - h * 0.5, 2.2, h],
                1.1,
                [
                    self.accent[0],
                    self.accent[1],
                    self.accent[2],
                    if media.is_playing { 0.92 } else { 0.35 },
                ],
            );
        }
    }
    fn timeline(&mut self, island: &Island, now: Instant) {
        let Some(media) = island.media() else {
            return;
        };
        let Some(t) = &media.timeline else {
            return;
        };
        let position = t.position_at(now, media.is_playing);
        let ratio = (position.as_secs_f32() / t.duration.as_secs_f32()).clamp(0., 1.);
        self.pill([18., 86., WIDTH - 36., 3.], 1.5, [1., 1., 1., 0.16]);
        let fill_w = (WIDTH - 36.) * ratio;
        self.pill(
            [18., 86., fill_w, 3.],
            1.5,
            [self.accent[0], self.accent[1], self.accent[2], 0.9],
        );
        self.out.push(Cmd::Circle {
            cx: self.x + (18. + fill_w).clamp(18., WIDTH - 18.) * self.s,
            cy: self.y + 87.5 * self.s,
            r: 4.1 * self.s,
            fill: self.color([1., 1., 1., 0.96]),
        });
        for (x, align, seconds) in [
            (18., Align::Left, position.as_secs()),
            (WIDTH - 58., Align::Right, t.duration.as_secs()),
        ] {
            self.text(
                format!("{:02}:{:02}", seconds / 60, seconds % 60),
                [x, 91., 40., 15.],
                10.,
                false,
                true,
            );
            if let Some(Cmd::Text { align: a, .. } | Cmd::TabularText { align: a, .. }) =
                self.out.last_mut()
            {
                *a = align;
            }
        }
    }
}
