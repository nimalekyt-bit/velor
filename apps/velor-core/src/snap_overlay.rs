use crate::{
    frame_render::{RenderContext, capture_static_roi},
    state::VelorAppState,
};
use config::ThemeConfig;
use core_types::{MonitorInfo, PhysicalRect};
use render_engine::materials::{LiquidBubblesRequest, LiquidBubblesUniforms, MAX_GLASS_BUBBLES};
use render_engine::{DCompSurface, OverlayDrawCmd, capture_dxgi::DesktopCaptureRoi};
use std::time::{Duration, Instant};
use win_platform::{
    snap::{self, Event},
    window_host::HostWindow,
};

struct Surface {
    host: HostWindow,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    scale: f32,
}
#[derive(Default)]
pub struct SnapOverlay {
    surface: Option<Surface>,
    target: Option<(isize, PhysicalRect)>,
    deadline: Option<Instant>,
}
impl SnapOverlay {
    pub fn deadline(&self) -> Option<Instant> {
        self.deadline
    }
    pub fn clear(&mut self) {
        self.surface = None;
        self.target = None;
        self.deadline = None;
    }
    pub fn tick(
        &mut self,
        smoke: bool,
        g: &mut VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) {
        if self.deadline.is_some_and(|t| Instant::now() >= t) {
            self.clear();
        }
        let events = snap::take();
        if self.target.is_some_and(|(_, r)| {
            g.monitors.iter().any(|m| {
                g.fullscreen_on(m.id)
                    && r.left < m.bounds.right
                    && r.right > m.bounds.left
                    && r.top < m.bounds.bottom
                    && r.bottom > m.bounds.top
            })
        }) {
            self.clear();
        }
        if smoke || blocked(g) {
            self.clear();
            return;
        }
        for event in events {
            let (id, zone, point) = match event {
                Event::End => {
                    self.clear();
                    continue;
                }
                Event::Move(id) => (id, None, snap::cursor()),
                Event::Key(id, z) => (id, Some(z), snap::cursor()),
            };
            if !snap::eligible(id) {
                self.clear();
                continue;
            }
            let monitor_point = if zone.is_some() {
                snap::window_center(id)
            } else {
                point
            };
            let mon = g
                .monitors
                .iter()
                .find(|m| {
                    monitor_point.is_some_and(|(x, y)| {
                        x >= m.bounds.left
                            && x < m.bounds.right
                            && y >= m.bounds.top
                            && y < m.bounds.bottom
                    })
                })
                .cloned();
            let Some(mon) = mon else {
                self.clear();
                continue;
            };
            if g.fullscreen_on(mon.id) {
                self.clear();
                continue;
            }
            let zone = zone.or_else(|| {
                point.and_then(|p| snap::edge(mon.bounds, p, mon.scale_factor().factor()))
            });
            let Some(zone) = zone else {
                self.clear();
                continue;
            };
            let target = snap::target(mon.work_area, zone);
            if self.target != Some((id, target)) {
                self.show(&mon, id, target, g, theme, rctx);
            }
            self.deadline = Some(
                Instant::now()
                    + Duration::from_millis(if matches!(event, Event::Key(..)) {
                        380
                    } else {
                        2000
                    }),
            );
        }
    }
    fn show(
        &mut self,
        mon: &MonitorInfo,
        id: isize,
        target: PhysicalRect,
        g: &mut VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) {
        self.clear();
        let s = mon.scale_factor().factor();
        let inset = (10. * s).round() as i32;
        let bounds = PhysicalRect {
            left: target.left + inset,
            top: target.top + inset,
            right: target.right - inset,
            bottom: target.bottom - inset,
        };
        let Ok(host) =
            HostWindow::create_no_activate(bounds, rctx.use_capture, std::sync::mpsc::channel().0)
        else {
            return;
        };
        host.set_input_transparent();
        let Ok(dcomp) = DCompSurface::create(&rctx.gpu.device, host.hwnd(), bounds) else {
            return;
        };
        let mut capture = DesktopCaptureRoi::new(
            &rctx.gpu.device,
            bounds.width() as u32,
            bounds.height() as u32,
        )
        .ok();
        if let Some(cap) = &mut capture {
            capture_static_roi(bounds, mon.bounds, cap, &rctx.gpu, g);
        }
        let surface = Surface {
            host,
            dcomp,
            capture,
            scale: s,
        };
        surface.render(theme, rctx);
        surface.host.show();
        self.surface = Some(surface);
        self.target = Some((id, target));
    }
}
impl Surface {
    fn render(&self, theme: &ThemeConfig, rctx: &mut RenderContext) {
        let (w, h) = self.dcomp.size();
        let mut rects = [[0.; 4]; MAX_GLASS_BUBBLES];
        let mut radii_flags = [[0.; 4]; MAX_GLASS_BUBBLES];
        rects[0] = [
            w as f32 * 0.5,
            h as f32 * 0.5,
            w as f32 * 0.5 - 2.,
            h as f32 * 0.5 - 2.,
        ];
        radii_flags[0] = [20. * self.scale, 0., 0., 0.];
        let background = self.capture.as_ref().filter(|c| c.has_valid_frame);
        // This existing glass pass applies alpha to both premultiplied RGB and coverage.
        rctx.render_engine.render_liquid_bubbles(
            &rctx.gpu.device,
            &rctx.gpu.context,
            &LiquidBubblesRequest {
                rtv: self.dcomp.rtv(),
                width: w,
                height: h,
                bg_srv: background.map(|c| c.srv()),
                bg_generation: background.map_or(0, |c| c.generation),
                uniforms: LiquidBubblesUniforms {
                    sound: Default::default(),
                    sound_glass: Default::default(),
                    surface_size: [w as f32, h as f32],
                    count: 1.,
                    alpha: 0.38,
                    tint_color: [
                        theme.tint_color[0] * 0.55 + theme.accent_color[0] * 0.45,
                        theme.tint_color[1] * 0.55 + theme.accent_color[1] * 0.45,
                        theme.tint_color[2] * 0.55 + theme.accent_color[2] * 0.45,
                        0.18,
                    ],
                    rim_color: [
                        theme.accent_color[0] * 0.4 + 0.6,
                        theme.accent_color[1] * 0.4 + 0.6,
                        theme.accent_color[2] * 0.4 + 0.6,
                        1.,
                    ],
                    time_sec: 0.,
                    has_live_bg: if background.is_some() { 1. } else { 0. },
                    cursor_px: [-10000.; 2],
                    rects,
                    radii_flags,
                },
                icons: &[],
            },
        );
        self.draw_border(w, h, theme, rctx);
        #[cfg(all(test, debug_assertions))]
        crate::popup_frames::capture(&self.dcomp, rctx);
        let _ = self.dcomp.present_immediate();
    }

    fn draw_border(&self, w: u32, h: u32, theme: &ThemeConfig, rctx: &RenderContext) {
        let Some(overlay) = &rctx.overlay else {
            return;
        };
        let Ok(surface) = self.dcomp.backbuffer_surface() else {
            return;
        };
        let a = theme.accent_color;
        overlay.draw_on_surface(
            &surface,
            &[
                OverlayDrawCmd::RoundedPill {
                    x: 2.,
                    y: 2.,
                    w: w as f32 - 4.,
                    h: h as f32 - 4.,
                    radius: 20. * self.scale,
                    fill: [a[0], a[1], a[2], 0.04],
                    border: [0.90, 0.95, 1., 0.72],
                },
                OverlayDrawCmd::RoundedPill {
                    x: 4.,
                    y: 4.,
                    w: w as f32 - 8.,
                    h: h as f32 - 8.,
                    radius: 18. * self.scale,
                    fill: [0.; 4],
                    border: [a[0], a[1], a[2], 0.38],
                },
            ],
        );
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    #[test]
    fn export_native_snap_frames() {
        let Some(mut studio) = crate::popup_frames::Studio::new() else {
            return;
        };
        for kind in crate::popup_frames::KINDS {
            let bounds = PhysicalRect {
                left: 0,
                top: 0,
                right: 640,
                bottom: 720,
            };
            let host = HostWindow::create_no_activate(bounds, false, std::sync::mpsc::channel().0)
                .unwrap();
            let dcomp = DCompSurface::create(&studio.ctx.gpu.device, host.hwnd(), bounds).unwrap();
            let mut capture = DesktopCaptureRoi::new(&studio.ctx.gpu.device, 640, 720).unwrap();
            studio.background(&mut capture, (640, 720), kind, "snap");
            let surface = Surface {
                host,
                dcomp,
                capture: Some(capture),
                scale: 1.,
            };
            surface.render(&crate::popup_frames::theme(kind), &mut studio.ctx);
            studio.save_translucent((640, 720), kind, "snap-overlay");
            let pixels = std::fs::read(
                studio
                    .path
                    .join(format!("{kind}-snap-overlay-640x720.bgra")),
            )
            .unwrap();
            let alpha = pixels[(360 * 640 + 320) * 4 + 3];
            assert!(
                (80..=125).contains(&alpha),
                "Snap preview became opaque: {alpha}"
            );
        }
    }
}

fn blocked(g: &VelorAppState) -> bool {
    !g.config.snap_overlay_enabled || g.hidden_by_user || g.session_locked || g.safe_mode
}
