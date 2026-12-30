use super::*;
use render_engine::materials::IconDrawItem;

#[derive(Clone, Copy)]
struct Style {
    s: f32,
    alpha: f32,
    fg: [f32; 4],
    sub: [f32; 4],
}
impl StackPopover {
    fn paths(&self, guard: &VelorAppState, rctx: &mut RenderContext) -> Vec<String> {
        let paths: Vec<_> = self
            .entries
            .iter()
            .map(|e| e.path.to_string_lossy().into_owned())
            .collect();
        for path in &paths {
            crate::spotlight_catalog::ensure_spot_icon(
                path,
                guard.config.uniform_macos_icons,
                rctx,
            );
        }
        paths
    }
    pub(super) fn render(
        &self,
        time_sec: f32,
        i18n: &I18nService,
        guard: &VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) {
        let paths = self.paths(guard, rctx);
        let alpha = self.open_spring.value.clamp(0., 1.);
        let dark = is_dark_tint(theme.tint_color);
        let (sw, sh) = self.dcomp.size();
        let s = self.scale;
        let pad = FLOATING_SHADOW_PAD * s;
        let k = 0.89 + 0.11 * alpha;
        let slide = (1. - alpha) * 14. * s;
        let has_bg = self.capture.as_ref().is_some_and(|c| c.has_valid_frame);
        let mut rects = [[0.; 4]; MAX_GLASS_BUBBLES];
        let mut flags = [[0.; 4]; MAX_GLASS_BUBBLES];
        rects[0] = [
            pad + STACK_W * 0.5 * s,
            pad + self.inner_h * 0.5 * s + slide,
            STACK_W * 0.5 * s * k,
            self.inner_h * 0.5 * s * k,
        ];
        flags[0] = [20. * s * k, 0., 0., 0.];
        let icons: Vec<_> = paths
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let srv = rctx.icon_cache.get(p)?;
                let [x, y, w, _] = item_rect(self.view, i);
                let (x, y, size) = if self.view == StackView::Grid {
                    (x + (w - 48.) / 2., y + 10., 48.)
                } else {
                    (x + 10., y + 5., 28.)
                };
                Some(IconDrawItem::plain(
                    [pad + x * s, pad + y * s + slide],
                    [size * s; 2],
                    0.,
                    alpha,
                    srv,
                ))
            })
            .collect();
        rctx.render_engine.render_liquid_bubbles(
            &rctx.gpu.device,
            &rctx.gpu.context,
            &LiquidBubblesRequest {
                rtv: self.dcomp.rtv(),
                width: sw,
                height: sh,
                bg_srv: self.capture.as_ref().filter(|_| has_bg).map(|c| c.srv()),
                bg_generation: self.capture.as_ref().map_or(0, |c| c.generation),
                uniforms: LiquidBubblesUniforms {
                    sound: rctx.sound,
                    sound_glass: rctx.sound_glass,
                    surface_size: [sw as f32, sh as f32],
                    count: 1.,
                    alpha,
                    tint_color: if dark {
                        [0.08, 0.11, 0.16, 0.30]
                    } else {
                        [0.94, 0.96, 1., 0.46]
                    },
                    rim_color: [1., 1., 1., 0.78],
                    time_sec,
                    has_live_bg: if has_bg { 1. } else { 0. },
                    cursor_px: [sw as f32 * 0.5, sh as f32 * 0.5],
                    rects,
                    radii_flags: flags,
                },
                icons: &icons,
            },
        );
        self.draw_overlay(alpha, slide, dark, i18n, rctx);
        #[cfg(all(test, debug_assertions))]
        crate::popup_frames::capture(&self.dcomp, rctx);
        let _ = self.dcomp.present_immediate();
    }

    fn draw_overlay(
        &self,
        alpha: f32,
        slide: f32,
        dark: bool,
        i18n: &I18nService,
        rctx: &RenderContext,
    ) {
        let Some(overlay) = &rctx.overlay else {
            return;
        };
        let Ok(surface) = self.dcomp.backbuffer_surface() else {
            return;
        };
        let s = self.scale;
        let fg = if dark {
            [1., 1., 1., 0.96 * alpha]
        } else {
            [0.09, 0.11, 0.16, 0.96 * alpha]
        };
        let sub = [fg[0], fg[1], fg[2], 0.66 * alpha];
        let style = Style { s, alpha, fg, sub };
        let mut cmds = Vec::new();
        self.header(style, i18n, &mut cmds);
        self.rows(style, i18n, &mut cmds);
        self.footer(style, i18n, &mut cmds);
        offset_overlay_cmds(
            &mut cmds,
            FLOATING_SHADOW_PAD * s,
            FLOATING_SHADOW_PAD * s + slide,
        );
        overlay.draw_on_surface(&surface, &cmds);
    }

    fn header(&self, style: Style, i18n: &I18nService, cmds: &mut Vec<OverlayDrawCmd>) {
        let Style { s, alpha, fg, .. } = style;
        let label = &self.folders[self.folder_index].0;
        let title = if label.starts_with("stack-") {
            i18n.text(label)
        } else {
            label.clone()
        };
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: (STACK_W - 82.) * s,
            y: 10. * s,
            w: 70. * s,
            h: 22. * s,
            radius: 7. * s,
            fill: [fg[0], fg[1], fg[2], 0.11 * alpha],
            border: [1., 1., 1., 0.16 * alpha],
        });
        let mut text =
            |text: String, x: f32, y: f32, w: f32, h: f32, size: f32, bold: bool, align| {
                cmds.push(OverlayDrawCmd::Text {
                    text,
                    x: x * s,
                    y: y * s,
                    w: w * s,
                    h: h * s,
                    color: fg,
                    size_px: size * s,
                    bold,
                    align,
                })
            };
        text(
            format!(
                "{}  {}/{}  ▾",
                title,
                self.folder_index + 1,
                self.folders.len()
            ),
            14.,
            9.,
            STACK_W - 104.,
            24.,
            12.5,
            true,
            OverlayTextAlign::Left,
        );
        text(
            i18n.text(if self.view == StackView::Fan {
                "stack-fan"
            } else {
                "stack-grid"
            }),
            STACK_W - 82.,
            10.,
            70.,
            22.,
            10.8,
            true,
            OverlayTextAlign::Center,
        );
    }
    fn rows(&self, style: Style, i18n: &I18nService, cmds: &mut Vec<OverlayDrawCmd>) {
        let Style { s, sub, .. } = style;
        for (i, e) in self.entries.iter().enumerate() {
            self.entry(i, e, style, i18n, cmds);
        }
        if self.entries.is_empty() {
            cmds.push(OverlayDrawCmd::Text {
                text: i18n.text("stack-empty"),
                x: 18. * s,
                y: HEADER_H * s,
                w: (STACK_W - 36.) * s,
                h: 80. * s,
                color: sub,
                size_px: 12. * s,
                bold: false,
                align: OverlayTextAlign::Center,
            });
        }
    }
    fn entry(
        &self,
        i: usize,
        e: &StackEntry,
        style: Style,
        i18n: &I18nService,
        cmds: &mut Vec<OverlayDrawCmd>,
    ) {
        let Style { s, alpha, fg, sub } = style;
        let [x, y, w, h] = item_rect(self.view, i);
        let hover = self.hovered_row == Some(i);
        let grid = self.view == StackView::Grid;
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: x * s,
            y: y * s,
            w: w * s,
            h: h * s,
            radius: 10. * s,
            fill: [
                fg[0],
                fg[1],
                fg[2],
                if hover { 0.17 * alpha } else { 0.055 * alpha },
            ],
            border: [1., 1., 1., 0.15 * alpha],
        });
        cmds.push(OverlayDrawCmd::Text {
            text: e.name.clone(),
            x: (x + if grid { 4. } else { 46. }) * s,
            y: (y + if grid { 62. } else { 0. }) * s,
            w: (w - if grid { 8. } else { 54. }) * s,
            h: if grid { 26. * s } else { h * s },
            color: fg,
            size_px: if grid { 10.5 * s } else { 12. * s },
            bold: hover,
            align: if grid {
                OverlayTextAlign::Center
            } else {
                OverlayTextAlign::Left
            },
        });
        if grid {
            cmds.push(OverlayDrawCmd::Text {
                text: if e.is_dir {
                    i18n.text("stack-folder")
                } else {
                    e.size_label.clone()
                },
                x: x * s,
                y: (y + 87.) * s,
                w: w * s,
                h: 18. * s,
                color: sub,
                size_px: 10. * s,
                bold: false,
                align: OverlayTextAlign::Center,
            });
        }
    }
    fn footer(&self, style: Style, i18n: &I18nService, cmds: &mut Vec<OverlayDrawCmd>) {
        let Style { s, alpha, fg, .. } = style;
        let y = self.inner_h - FOOTER_H + 8.;
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: 12. * s,
            y: y * s,
            w: (STACK_W - 24.) * s,
            h: 28. * s,
            radius: 8.5 * s,
            fill: [
                fg[0],
                fg[1],
                fg[2],
                if self.footer_hovered {
                    0.22 * alpha
                } else {
                    0.12 * alpha
                },
            ],
            border: [1., 1., 1., 0.18 * alpha],
        });
        cmds.push(OverlayDrawCmd::Text {
            text: i18n.text("stack-open-folder"),
            x: 12. * s,
            y: y * s,
            w: (STACK_W - 24.) * s,
            h: 28. * s,
            color: fg,
            size_px: 11.6 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        });
    }
}
