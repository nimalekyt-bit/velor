use super::*;
use render_engine::glass::{Contrast, ContrastMap, Ink, Pill, Sample};
use std::time::Duration;

fn notification_icon(rect: [f32; 4], s: f32, fg: [f32; 4], cmds: &mut Vec<OverlayDrawCmd>) {
    cmds.push(OverlayDrawCmd::Bell {
        cx: rect[0] + rect[2] * 0.5,
        cy: rect[1] + 13. * s,
        scale: s,
        color: fg,
    });
}

// The left menus and each status item can sit over unrelated colors.
// Temporal hysteresis belongs to the label, not the current screen position.
#[derive(Default)]
pub(super) struct LocalInk {
    pub(super) map: ContrastMap,
    bar: Contrast,
    text: [Contrast; 18],
    tint: [f32; 4],
    fallback: f32,
    reduced: bool,
    dt: f32,
    last: Option<Instant>,
    uncertain: bool,
    scrim_enabled: bool,
}
impl LocalInk {
    pub fn prepare(
        &mut self,
        gpu: &GpuDevice,
        cap: Option<&DesktopCaptureRoi>,
        g: &VelorAppState,
        tint: [f32; 4],
    ) {
        let now = Instant::now();
        self.dt = self
            .last
            .replace(now)
            .map_or(1., |last| now.saturating_duration_since(last).as_secs_f32());
        self.reduced = g.config.animation_preset == AnimationPreset::ReduceMotion;
        self.map.update(gpu, cap);
        self.tint = if g.config.top_bar_transparent {
            [0.; 4]
        } else {
            tint
        };
        self.fallback = g.background_luma;
        self.scrim_enabled = g.config.top_bar_scrim;
        // With desktop duplication off, a fully transparent bar may have a
        // window instead of the sampled wallpaper behind it. Protect both extremes.
        self.uncertain = g.config.top_bar_transparent && cap.is_none_or(|c| !c.desktop_frame);
    }
    fn resolve_bar(&mut self, sw: f32, sh: f32) -> Ink {
        let mut sample = self.map.sample([0., 0., sw, sh], self.fallback);
        if self.uncertain {
            sample = Sample {
                low: 0.,
                high: 1.,
                ..sample
            };
        }
        self.bar.resolve(sample, self.tint, self.dt, self.reduced)
    }
    fn resolve(&mut self, index: usize, rect: [f32; 4], unified_fg: [f32; 4]) -> Ink {
        let mut sample = self.map.sample(rect, self.fallback);
        if self.uncertain {
            sample = Sample {
                low: 0.,
                high: 1.,
                ..sample
            };
        }
        let local = self.text[index].resolve(sample, self.tint, self.dt, self.reduced);
        // Keep one cohesive macOS-style ink color across the whole bar.
        // Only apply a subtle protective scrim when enabled and a single zone clashes.
        let scrim = if !self.scrim_enabled {
            [0.; 4]
        } else if (local.fg[0] - unified_fg[0]).abs() > 0.35 && !self.uncertain {
            if unified_fg[0] > 0.5 {
                [0.05, 0.08, 0.14, 0.34]
            } else {
                [0.95, 0.97, 1.0, 0.36]
            }
        } else {
            local.scrim
        };
        Ink {
            fg: unified_fg,
            scrim,
        }
    }
}
fn scrim(cmds: &mut Vec<OverlayDrawCmd>, rect: [f32; 4], fill: [f32; 4], scale: f32) {
    if fill[3] < 0.006 {
        return;
    }
    let [x, y, w, h] = rect;
    cmds.push(OverlayDrawCmd::RoundedPill {
        x,
        y: y + 2. * scale,
        w,
        h: h - 4. * scale,
        radius: 6. * scale,
        fill,
        border: [0.; 4],
    });
}
impl TopBarController {
    fn ink_commands(&mut self, theme: &ThemeConfig, guard: &VelorAppState) -> Vec<OverlayDrawCmd> {
        let s = self.scale;
        let (sw, sh) = self.dcomp.size();
        let h = sh as f32;
        let mut layers = Vec::with_capacity(16);
        let rim = if guard.config.top_bar_transparent {
            [0.; 4]
        } else {
            theme.rim_color
        };
        let bar_fg = self.contrast.resolve_bar(sw as f32, h).fg;
        let app_w = (self.active_app.chars().take(18).count() as f32 * 7.6 + 18.).clamp(64., 155.);
        let rect = [5. * s, 0., (37. + app_w) * s, h];
        let ink = self.contrast.resolve(16, rect, bar_fg);
        scrim(&mut layers, rect, ink.scrim, s);
        let mut cmds = self.build_header_cmds(s, sw as f32, h, ink.fg, rim);
        let (vol, muted) = self
            .audio
            .map_or((0.5, false), |a| (a.volume_scalar, a.muted));
        for &(zone, x1, x2) in &self.zones {
            if zone == TopZone::System {
                continue;
            }
            let rect = [x1 * s, 0., (x2 - x1) * s, h];
            let ink = self.contrast.resolve(zone as usize, rect, bar_fg);
            scrim(&mut layers, rect, ink.scrim, s);
            if matches!(zone, TopZone::File | TopZone::View | TopZone::Windows) {
                for c in &mut cmds {
                    if let OverlayDrawCmd::Text { x, color, .. } = c
                        && (*x - x1 * s).abs() < 0.01
                    {
                        *color = ink.fg;
                    }
                }
            } else if zone == TopZone::Desktops {
                desktops::draw(self.desktops, rect, s, ink.fg, &mut cmds);
            } else if zone == TopZone::Notifications {
                notification_icon(rect, s, ink.fg, &mut cmds);
            } else if zone == TopZone::Widget {
                self.widgets.draw(rect, s, ink.fg, &mut cmds);
            } else {
                let first = cmds.len();
                push_top_bar_zone(
                    zone,
                    rect[0],
                    rect[2],
                    h,
                    s,
                    ink.fg,
                    &self.clock_text,
                    &self.layout_tag,
                    vol,
                    muted,
                    self.battery_pct,
                    self.net_connected,
                    self.tray_count,
                    &mut cmds,
                );
                privacy::decorate(zone, self.privacy, rect, s, first, &mut cmds);
            }
        }
        self.hud(guard, theme, bar_fg, &mut layers, &mut cmds);
        layers.append(&mut cmds);
        crate::dock_fx::spectrum::header(guard, theme, s, [sw as f32, h], &self.zones, &mut layers);
        layers
    }

    fn hud(
        &mut self,
        guard: &VelorAppState,
        theme: &ThemeConfig,
        bar_fg: [f32; 4],
        layers: &mut Vec<OverlayDrawCmd>,
        cmds: &mut Vec<OverlayDrawCmd>,
    ) {
        let s = self.scale;
        let h = self.dcomp.size().1 as f32;
        if guard.config.perf_hud_enabled
            && let Some(&(_, tx1, _)) = self.zones.iter().find(|&&(z, _, _)| z == TopZone::Tray)
        {
            let rect = [(tx1 - 174.) * s, 0., 166. * s, h];
            let ink = self.contrast.resolve(17, rect, bar_fg);
            scrim(layers, rect, ink.scrim, s);
            let snap = guard.snapshot(theme.material);
            push_perf_hud_pill(
                tx1,
                h,
                s,
                ink.fg,
                snap.fps_estimate,
                snap.gpu_frame_ms,
                snap.working_set_mb,
                cmds,
            );
        }
    }

    pub(super) fn compose(
        &mut self,
        time_sec: f32,
        theme: &ThemeConfig,
        guard: &VelorAppState,
        rctx: &RenderContext,
        i18n: &I18nService,
    ) {
        let Some(ref overlay) = rctx.overlay else {
            return;
        };
        let Ok(surface) = self.dcomp.backbuffer_surface() else {
            return;
        };
        let mut cmds = self.ink_commands(theme, guard);
        // The existing spectrum reflects under the lens. Finish its D2D pass
        // before drawing the D3D material, so it cannot obscure the player.
        overlay.draw_on_surface(&surface, &cmds);
        let Some(rect) = self.island.rect() else {
            return;
        };
        self.island.sync_art(&rctx.gpu);
        let bg = self.contrast.map.sample(rect, guard.background_luma);
        let pill = Pill {
            rect,
            orb: self.island.orb(),
            effect: self.island.optics(),
            accent: self.island.accent(),
            radius: rect[3] * 0.5,
            bass: if guard.audio_peak > 0.015
                && guard.config.audio_header
                && guard.config.sound_surface != "off"
            {
                guard.sound.energy[0] * guard.config.spectrum_strength
            } else {
                0.
            },
            time_sec,
            reduced: self.contrast.reduced,
            on_battery: guard.on_battery,
            frost: (0.7 * bg.variation + 0.3 * bg.luma).clamp(0., 1.),
            ..Default::default()
        };
        let ctx = &rctx.gpu.context;
        let target = self.dcomp.rtv();
        rctx.render_engine
            .draw_pill(ctx, target, self.capture.as_ref(), &pill);
        if let Some(art) = self.island.art_icon()
            && let Some(area) = self.island.art_rect()
        {
            let radius = if self.island.orb()[2] > 0.
                && area[0]
                    > self.island.rect().unwrap_or([0.; 4])[0]
                        + self.island.rect().unwrap_or([0.; 4])[2] * 0.5
            {
                area[2] * 0.5
            } else {
                3.5 * self.scale
            };
            rctx.render_engine
                .draw_cover(ctx, target, art.srv, area, radius, 1.);
        }
        cmds.clear();
        self.island.draw(&mut cmds, [0.986, 0.993, 1., 1.], i18n);
        overlay.draw_on_surface(&surface, &cmds);
    }
    pub(super) fn audio_due(&mut self, guard: &VelorAppState) -> bool {
        if guard.config.audio_header
            && guard.audio_peak > 0.015
            && guard.config.spectrum_strength > 0.
            && guard.config.sound_surface != "off"
            && guard.config.animation_preset != AnimationPreset::ReduceMotion
        {
            if self
                .audio_frame
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(15))
            {
                self.audio_frame = Some(Instant::now());
                return true;
            }
            return false;
        }
        self.audio_frame.take().is_some()
    }
}
