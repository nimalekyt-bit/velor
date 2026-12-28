//! One sampled optical surface behind the live DWM thumbnails.
//! All measurements are in DIP until they reach the draw list.
use super::*;
use config::schema::{Finish, LiveWallpaperMode};

fn needs_sample(
    source_changed: bool,
    desktop_ready: bool,
    valid: bool,
    animated: bool,
    elapsed: Duration,
) -> bool {
    if source_changed {
        return true;
    }
    // A second desktop capture would include our separate DWM thumbnail windows.
    !desktop_ready
        && ((!valid && elapsed >= Duration::from_millis(80))
            || (animated && elapsed >= Duration::from_millis(33)))
}

fn rail(total: usize, selected: usize, span: f32) -> (f32, f32) {
    let width = (span / total.max(1) as f32).max(8.).min(span);
    let progress =
        selected.min(total.saturating_sub(1)) as f32 / total.saturating_sub(1).max(1) as f32;
    ((span - width) * progress, width)
}

impl Panel {
    pub(super) fn sample_backdrop(
        &mut self,
        g: &VelorAppState,
        r: &mut RenderContext,
        reduced: bool,
    ) -> bool {
        let mode = g.config.live_wallpaper_mode;
        let source = (r.use_capture, mode);
        let switched = self.source != Some(source);
        if switched {
            self.source = Some(source);
            self.last_sample = None;
            if let Some(capture) = &mut self.capture {
                capture.invalidate();
            }
        }
        let Some(cap) = self.capture.as_ref() else {
            return switched;
        };
        let elapsed = self
            .last_sample
            .map_or(Duration::MAX, |last| last.elapsed());
        let desktop_ready = cap.desktop_frame && cap.has_valid_frame;
        let animated = mode != LiveWallpaperMode::Off && !reduced;
        if !needs_sample(
            switched,
            desktop_ready,
            cap.has_valid_frame,
            animated,
            elapsed,
        ) {
            return false;
        }
        self.last_sample = Some(Instant::now());
        r.refresh_backdrop(&self.host, &mut self.capture, self.bounds, g) || switched
    }
    pub(super) fn paint_glass(
        &mut self,
        entries: &[TrackedWindow],
        offset: usize,
        g: &VelorAppState,
        theme: &ThemeConfig,
        r: &mut RenderContext,
    ) {
        let a = self.alpha;
        let s = self.scale;
        let mut icons = Vec::new();
        for (idx, target) in entries[offset..offset + self.count].iter().enumerate() {
            let x = PAD + self.width * idx as f32;
            let focus = (1. - (self.focus - idx as f32).abs()).max(0.);
            let size = 27. + focus * 4.;
            if let Some(srv) = r.icon_cache.get(&target.exe_path) {
                icons.push(render_engine::materials::IconDrawItem::plain(
                    [(x + 13.) * s, (180. - size * 0.5) * s],
                    [size * s; 2],
                    0.,
                    a,
                    srv,
                ));
            } else {
                self.icons
                    .request(&target.exe_path, g.config.uniform_macos_icons);
            }
        }
        let matte = g.config.finish == Finish::Matte;
        let bg = self
            .capture
            .as_ref()
            .filter(|c| c.has_valid_frame && !matte);
        let tint = theme.tint_color;
        let ior = if matches!(g.config.finish, Finish::Frost | Finish::Matte) {
            1.
        } else {
            1. + 0.48 * g.config.glass_refraction.clamp(0., 2.5)
        };
        render_glass_panel_with_icons(
            GlassPanelParams {
                dcomp: &self.surface,
                capture: bg,
                theme,
                material_override: Some(if matte {
                    MaterialKind::FlatMinimal
                } else {
                    MaterialKind::LiquidGlass
                }),
                background_luma: g.background_luma,
                scale: s,
                shadow_pad_dip: 20.,
                corner_radius_dip: 30.,
                squircle_power: 3.4,
                refraction_ior: ior,
                chromatic_aberration: if ior > 1. {
                    0.013 * g.config.glass_chromatic.clamp(0., 2.5)
                } else {
                    0.
                },
                specular_strength: 0.88 * g.config.glass_specular.clamp(0., 2.5),
                tint_color: [
                    0.032 + 0.08 * tint[0],
                    0.058 + 0.08 * tint[1],
                    0.11 + 0.09 * tint[2],
                    if bg.is_some() { 0.39 } else { 0.84 },
                ],
                rim_color: [0.87, 0.95, 1., 0.78],
                size_k: 0.992 + 0.008 * a,
                alpha: a,
                time_sec: self.focus * 0.64,
            },
            &icons,
            &r.gpu,
            &mut r.render_engine,
        );
    }

    pub(super) fn layers(&self, theme: &ThemeConfig, total: usize, selected: usize) -> Vec<Draw> {
        let s = self.scale;
        let a = self.alpha;
        let [r, g, b, _] = theme.accent_color;
        let mut cmds = Vec::with_capacity(12 + 3 * self.count);
        self.card_wells(&mut cmds);
        let left = (PAD + self.width * self.focus + 2.) * s;
        let width = (self.width - 4.) * s;
        let mid = left + width * 0.5;
        cmds.push(Draw::GradientPill {
            x: left,
            y: PAD * s,
            w: width,
            h: 172. * s,
            radius: 19. * s,
            top: [r, g, b, 0.29 * a],
            bottom: [r, g, b, 0.075 * a],
            border: [0.54 + 0.46 * r, 0.58 + 0.42 * g, 0.66 + 0.34 * b, 0.88 * a],
        });
        cmds.push(Draw::RoundedPill {
            x: left + 2. * s,
            y: (PAD + 2.) * s,
            w: width - 4. * s,
            h: 168. * s,
            radius: 17. * s,
            fill: [0.; 4],
            border: [r, g, b, 0.54 * a],
        });
        cmds.push(Draw::Line {
            x1: mid - 0.26 * width,
            y1: (PAD + 0.6) * s,
            x2: mid + 0.26 * width,
            y2: (PAD + 0.6) * s,
            width: 1.35 * s,
            color: [0.94, 0.98, 1., 0.82 * a],
        });
        self.position_rail(&mut cmds, total, selected, [r, g, b]);
        cmds
    }

    fn card_wells(&self, cmds: &mut Vec<Draw>) {
        let a = self.alpha;
        let s = self.scale;
        for i in 0..self.count {
            let x = (PAD + self.width * i as f32) * s;
            // DWM draws over the preview well. Keep the icon outside the darkened caption.
            cmds.push(Draw::GradientPill {
                x: x + 2. * s,
                y: PAD * s,
                w: (self.width - 4.) * s,
                h: 172. * s,
                radius: 19. * s,
                top: [0.018, 0.034, 0.082, 0.24 * a],
                bottom: [0.008, 0.022, 0.061, 0.02 * a],
                border: [0.91, 0.96, 1., 0.14 * a],
            });
            cmds.push(Draw::GradientPill {
                x: x + 47. * s,
                y: 158. * s,
                w: (self.width - 55.) * s,
                h: 43. * s,
                radius: 11. * s,
                top: [0.016, 0.031, 0.061, 0.61 * a],
                bottom: [0.01, 0.018, 0.044, 0.69 * a],
                border: [0.86, 0.92, 1., 0.09 * a],
            });
        }
    }

    fn position_rail(
        &self,
        cmds: &mut Vec<Draw>,
        total: usize,
        selected: usize,
        [r, g, b]: [f32; 3],
    ) {
        let s = self.scale;
        let a = self.alpha;
        if total > self.count {
            let span = (self.width * self.count as f32 * 0.22).min(142.);
            let (dx, thumb) = rail(total, selected, span);
            let origin = (PAD + (self.width * self.count as f32 - span) * 0.5) * s;
            for (x, w, fill) in [
                (0., span, [0.01, 0.03, 0.09, 0.53 * a]),
                (
                    dx,
                    thumb,
                    [0.8 + 0.2 * r, 0.84 + 0.16 * g, 0.9 + 0.1 * b, 0.95 * a],
                ),
            ] {
                cmds.push(Draw::RoundedPill {
                    x: origin + x * s,
                    y: 211. * s,
                    w: w * s,
                    h: 3. * s,
                    radius: 1.5 * s,
                    fill,
                    border: [0.; 4],
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn samples_animation_without_recapturing_dwm_thumbnails() {
        assert!(needs_sample(true, false, false, false, Duration::ZERO));
        assert!(!needs_sample(
            false,
            true,
            true,
            true,
            Duration::from_secs(1)
        ));
        assert!(!needs_sample(
            false,
            false,
            true,
            true,
            Duration::from_millis(8)
        ));
        assert!(needs_sample(
            false,
            false,
            true,
            true,
            Duration::from_millis(34)
        ));
        assert!(!needs_sample(
            false,
            false,
            true,
            false,
            Duration::from_secs(1)
        ));
        assert!(needs_sample(
            false,
            false,
            false,
            false,
            Duration::from_millis(81)
        ));
    }
    #[test]
    fn rail_tracks_selection_on_large_and_small_displays() {
        for span in [38., 112., 142.] {
            for total in [2, 6, 80, 2048] {
                let (left, _) = rail(total, 0, span);
                let (right, width) = rail(total, total - 1, span);
                assert_eq!(left, 0.);
                assert!(width >= 8. && (right + width - span).abs() < 0.001);
            }
        }
    }
}
