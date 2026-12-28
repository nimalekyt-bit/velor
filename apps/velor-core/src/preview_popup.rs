use config::ThemeConfig;
use core_types::{DipRect, MaterialKind, PhysicalRect};
use i18n::I18nService;
use physics::preview_morph::PreviewMorphState;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::{DCompSurface, OverlayDrawCmd, OverlayTextAlign};
use std::sync::mpsc::Receiver;
use win_platform::thumbnail::{LiveThumbnail, ThumbnailOverlayHost};
use win_platform::window_host::{HostWindow, HostWindowEvent};
use win_platform::window_tracker::{AppWindowEntry, activate_window, close_window};

use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{
    FLOATING_SHADOW_PAD, GlassPanelParams, offset_overlay_cmds, render_glass_panel,
};
use crate::state::VelorAppState;

pub const CARD_W: f32 = 248.0;
pub const CARD_H: f32 = 166.0;
pub const CARD_GAP: f32 = 10.0;
pub const OUTER_PAD: f32 = 8.0;
const HEADER_H: f32 = 28.0;
const CLOSE_SZ: f32 = 18.0;

struct PreviewSlot {
    entry: AppWindowEntry,
    card_dip: [f32; 4],
    close_dip: [f32; 4],
    vp_dip: [f32; 4],
    thumb_host: ThumbnailOverlayHost,
    thumb: Option<LiveThumbnail>,
}

pub struct WindowPreviewPopup {
    exe_path: String,
    host: HostWindow,
    ev_rx: Receiver<HostWindowEvent>,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    bounds: PhysicalRect,
    scale: f32,
    card_w: f32,
    morph: PreviewMorphState,
    slots: Vec<PreviewSlot>,
    hovered_card: Option<usize>,
    hovered_close: Option<usize>,
    needs_redraw: bool,
    pub cursor_inside: bool,
    pub closing: bool,
}

impl WindowPreviewPopup {
    #[must_use]
    pub fn exe_path(&self) -> &str {
        &self.exe_path
    }

    #[must_use]
    pub const fn morph(&self) -> PreviewMorphState {
        self.morph
    }

    #[allow(clippy::too_many_arguments)]
    pub fn open(
        exe_path: &str,
        entries: Vec<AppWindowEntry>,
        card_w: f32,
        target_dip: DipRect,
        bounds: PhysicalRect,
        mon_bounds: PhysicalRect,
        scale: f32,
        prev_morph: Option<PreviewMorphState>,
        guard: &mut VelorAppState,
        rctx: &RenderContext,
    ) -> Result<Self, String> {
        let (tx, ev_rx) = std::sync::mpsc::channel();
        let host = HostWindow::create_no_activate(bounds, rctx.use_capture, tx)?;
        let dcomp = DCompSurface::create(&rctx.gpu.device, host.hwnd(), bounds)?;
        let mut capture = DesktopCaptureRoi::new(
            &rctx.gpu.device,
            bounds.width().max(1) as u32,
            bounds.height().max(1) as u32,
        )
        .ok();
        if !rctx.use_capture
            && let Some(ref mut cap) = capture
        {
            capture_static_roi(bounds, mon_bounds, cap, &rctx.gpu, guard);
        }

        let mut morph = prev_morph.unwrap_or_else(|| {
            PreviewMorphState::hidden(DipRect::new(
                target_dip.x,
                target_dip.y + 10.0 * scale,
                target_dip.width,
                target_dip.height,
            ))
        });
        morph.morph_to(target_dip, true);

        let slots = build_slots(&entries, card_w, bounds, scale);
        let pop = Self {
            exe_path: exe_path.to_owned(),
            host,
            ev_rx,
            dcomp,
            capture,
            bounds,
            scale,
            card_w,
            morph,
            slots,
            hovered_card: None,
            hovered_close: None,
            needs_redraw: true,
            cursor_inside: false,
            closing: false,
        };
        pop.sync_thumbnails(0.05);
        pop.host.show();
        for s in &pop.slots {
            s.thumb_host.show();
        }
        Ok(pop)
    }

    pub fn update_and_render(
        &mut self,
        dt: f32,
        time_sec: f32,
        i18n: &I18nService,
        guard: &VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) -> bool {
        if self.process_events() {
            return true;
        }
        if self.closing {
            let r = self.morph.rect();
            self.morph.morph_to(r, false);
        }
        let tuning = guard.config.animation_preset.tuning().into();
        let mut active = self.morph.step(dt, tuning);
        let alpha = self.morph.opacity.value.clamp(0.0, 1.0);
        if self.closing && alpha <= 0.08 {
            return true;
        }
        if active {
            self.sync_thumbnails(alpha);
        }
        if rctx.use_capture
            && let Some(ref mut cap) = self.capture
            && cap.try_acquire_roi(&rctx.gpu.device, &rctx.gpu.context, self.bounds)
        {
            active = true;
        }
        if self.needs_redraw || active {
            self.needs_redraw = false;
            self.render(alpha, time_sec, i18n, guard, theme, rctx);
        }
        false
    }

    fn process_events(&mut self) -> bool {
        while let Ok(ev) = self.ev_rx.try_recv() {
            match ev {
                HostWindowEvent::CursorMoved(px, py) => {
                    self.cursor_inside = true;
                    let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let next_close = self
                        .slots
                        .iter()
                        .position(|s| point_in(lx, ly, s.close_dip));
                    let next_card = self.slots.iter().position(|s| point_in(lx, ly, s.card_dip));
                    if next_close != self.hovered_close || next_card != self.hovered_card {
                        self.hovered_close = next_close;
                        self.hovered_card = next_card;
                        self.needs_redraw = true;
                    }
                }
                HostWindowEvent::CursorLeft => {
                    self.cursor_inside = false;
                    if self.hovered_card.take().is_some() | self.hovered_close.take().is_some() {
                        self.needs_redraw = true;
                    }
                }
                HostWindowEvent::LeftClick(px, py) => {
                    let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    if let Some(ci) = self
                        .slots
                        .iter()
                        .position(|s| point_in(lx, ly, s.close_dip))
                    {
                        self.remove_slot(ci);
                    } else if let Some(wi) =
                        self.slots.iter().position(|s| point_in(lx, ly, s.card_dip))
                    {
                        activate_window(self.slots[wi].entry.id);
                        self.closing = true;
                        self.needs_redraw = true;
                    }
                }
                HostWindowEvent::MiddleClick(px, py) => {
                    let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    if let Some(ci) = self.slots.iter().position(|s| point_in(lx, ly, s.card_dip)) {
                        self.remove_slot(ci);
                    }
                }
                HostWindowEvent::Closed | HostWindowEvent::FocusLost => self.closing = true,
                _ => {}
            }
        }
        false
    }

    fn remove_slot(&mut self, idx: usize) {
        let removed = self.slots.remove(idx);
        close_window(removed.entry.id);
        drop(removed);
        if self.slots.is_empty() {
            self.closing = true;
            self.needs_redraw = true;
            return;
        }
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let cx = OUTER_PAD + i as f32 * (self.card_w + CARD_GAP);
            let cy = OUTER_PAD;
            slot.card_dip = [cx, cy, self.card_w, CARD_H];
            slot.close_dip = [
                cx + self.card_w - CLOSE_SZ - 4.0,
                cy + 5.0,
                CLOSE_SZ,
                CLOSE_SZ,
            ];
            slot.vp_dip = [
                cx + 4.0,
                cy + HEADER_H + 2.0,
                self.card_w - 8.0,
                CARD_H - HEADER_H - 6.0,
            ];
        }
        let alpha = self.morph.opacity.value.clamp(0.0, 1.0);
        self.sync_thumbnails(alpha);
        self.needs_redraw = true;
    }

    fn sync_thumbnails(&self, alpha: f32) {
        let cur = self.morph.rect();
        let pad_px = (FLOATING_SHADOW_PAD * self.scale).round() as i32;
        let next_left = cur.x.round() as i32 - pad_px;
        let next_top = cur.y.round() as i32 - pad_px;
        self.host.move_to(next_left, next_top);
        let op = (alpha * 255.0).round() as u8;
        for slot in &self.slots {
            let vp_l = next_left + pad_px + (slot.vp_dip[0] * self.scale).round() as i32;
            let vp_t = next_top + pad_px + (slot.vp_dip[1] * self.scale).round() as i32;
            let vp_w = (slot.vp_dip[2] * self.scale).round() as i32;
            let vp_h = (slot.vp_dip[3] * self.scale).round() as i32;
            if let Some(ref thumb) = slot.thumb {
                let fit = fit_aspect_rect(thumb.query_source_size(), vp_w.max(1), vp_h.max(1));
                let tw = fit.width().max(1);
                let th = fit.height().max(1);
                slot.thumb_host.set_bounds(PhysicalRect {
                    left: vp_l + fit.left,
                    top: vp_t + fit.top,
                    right: vp_l + fit.left + tw,
                    bottom: vp_t + fit.top + th,
                });
                let _ = thumb.update(
                    PhysicalRect {
                        left: 0,
                        top: 0,
                        right: tw,
                        bottom: th,
                    },
                    op,
                    alpha > 0.05,
                );
            } else {
                slot.thumb_host.set_bounds(PhysicalRect {
                    left: vp_l,
                    top: vp_t,
                    right: vp_l + vp_w.max(1),
                    bottom: vp_t + vp_h.max(1),
                });
            }
        }
    }

    fn render(
        &self,
        alpha: f32,
        time_sec: f32,
        i18n: &I18nService,
        guard: &VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) {
        let dark = theme.tint_color[0] < 0.45;
        let tint = if dark {
            [0.08, 0.10, 0.15, 0.54]
        } else {
            [0.95, 0.96, 0.99, 0.72]
        };
        render_glass_panel(
            GlassPanelParams {
                dcomp: &self.dcomp,
                capture: self.capture.as_ref(),
                theme,
                material_override: Some(MaterialKind::FrostedGlass),
                background_luma: guard.background_luma,
                scale: self.scale,
                shadow_pad_dip: FLOATING_SHADOW_PAD,
                corner_radius_dip: 14.0,
                squircle_power: 3.0,
                refraction_ior: 1.06,
                chromatic_aberration: 0.0,
                specular_strength: 0.20,
                tint_color: tint,
                rim_color: [1.0, 1.0, 1.0, 0.18],
                size_k: 0.92 + 0.08 * alpha,
                alpha,
                time_sec,
            },
            rctx,
        );
        self.draw_overlay(alpha, dark, i18n, theme, rctx);
        let _ = self.dcomp.present_immediate();
    }

    fn draw_overlay(
        &self,
        alpha: f32,
        dark: bool,
        i18n: &I18nService,
        theme: &ThemeConfig,
        rctx: &RenderContext,
    ) {
        let Some(ref overlay) = rctx.overlay else {
            return;
        };
        let Ok(surface) = self.dcomp.backbuffer_surface() else {
            return;
        };
        let s = self.scale;
        let fg = if dark {
            [0.96, 0.98, 1.0, alpha]
        } else {
            [0.08, 0.10, 0.14, alpha]
        };
        let mut cmds = Vec::new();
        for (idx, slot) in self.slots.iter().enumerate() {
            self.push_slot_overlay(idx, slot, (i18n, theme, alpha, fg), &mut cmds);
        }
        let pad_px = FLOATING_SHADOW_PAD * s;
        offset_overlay_cmds(&mut cmds, pad_px, pad_px);
        overlay.draw_on_surface(&surface, &cmds);
    }

    fn push_slot_overlay(
        &self,
        idx: usize,
        slot: &PreviewSlot,
        ctx: (&I18nService, &ThemeConfig, f32, [f32; 4]),
        cmds: &mut Vec<OverlayDrawCmd>,
    ) {
        let (i18n, _theme, alpha, fg) = ctx;
        let s = self.scale;
        let hov = self.hovered_card == Some(idx);
        let multi = self.slots.len() > 1;
        if multi && hov {
            cmds.push(OverlayDrawCmd::RoundedPill {
                x: slot.card_dip[0] * s,
                y: slot.card_dip[1] * s,
                w: slot.card_dip[2] * s,
                h: slot.card_dip[3] * s,
                radius: 10.0 * s,
                fill: [1.0, 1.0, 1.0, 0.095 * alpha],
                border: [1.0, 1.0, 1.0, 0.28 * alpha],
            });
        }
        let title = if slot.entry.minimized {
            format!("{} ({})", slot.entry.title, i18n.text("preview-minimized"))
        } else {
            slot.entry.title.clone()
        };
        let close_hov = self.hovered_close == Some(idx);
        let close_bg = if close_hov {
            [0.98, 0.36, 0.34, alpha]
        } else {
            [1.0, 1.0, 1.0, 0.14 * alpha]
        };
        cmds.extend([
            OverlayDrawCmd::Text {
                text: title,
                x: (slot.card_dip[0] + 6.0) * s,
                y: (slot.card_dip[1] + 4.0) * s,
                w: (slot.card_dip[2] - 28.0) * s,
                h: 20.0 * s,
                color: fg,
                size_px: 12.0 * s,
                bold: true,
                align: OverlayTextAlign::Left,
            },
            OverlayDrawCmd::Circle {
                cx: (slot.close_dip[0] + CLOSE_SZ * 0.5) * s,
                cy: (slot.close_dip[1] + CLOSE_SZ * 0.5) * s,
                r: (CLOSE_SZ * 0.5) * s,
                fill: close_bg,
            },
            OverlayDrawCmd::Text {
                text: "×".to_owned(),
                x: slot.close_dip[0] * s,
                y: (slot.close_dip[1] - 0.5) * s,
                w: CLOSE_SZ * s,
                h: CLOSE_SZ * s,
                color: if close_hov {
                    [0.12, 0.06, 0.06, alpha]
                } else {
                    fg
                },
                size_px: 11.0 * s,
                bold: true,
                align: OverlayTextAlign::Center,
            },
        ]);
    }
}

fn build_slots(
    entries: &[AppWindowEntry],
    card_w: f32,
    bounds: PhysicalRect,
    scale: f32,
) -> Vec<PreviewSlot> {
    let pad_px = (FLOATING_SHADOW_PAD * scale).round() as i32;
    let mut slots = Vec::with_capacity(entries.len().min(6));
    for (i, entry) in entries.iter().take(6).enumerate() {
        let cx = OUTER_PAD + i as f32 * (card_w + CARD_GAP);
        let cy = OUTER_PAD;
        let card_dip = [cx, cy, card_w, CARD_H];
        let close_dip = [cx + card_w - CLOSE_SZ - 4.0, cy + 5.0, CLOSE_SZ, CLOSE_SZ];
        let vp_dip = [
            cx + 4.0,
            cy + HEADER_H + 2.0,
            card_w - 8.0,
            CARD_H - HEADER_H - 6.0,
        ];
        let vp_rect = PhysicalRect {
            left: bounds.left + pad_px + (vp_dip[0] * scale).round() as i32,
            top: bounds.top + pad_px + (vp_dip[1] * scale).round() as i32,
            right: bounds.left + pad_px + ((vp_dip[0] + vp_dip[2]) * scale).round() as i32,
            bottom: bounds.top + pad_px + ((vp_dip[1] + vp_dip[3]) * scale).round() as i32,
        };
        if let Ok(thumb_host) = ThumbnailOverlayHost::create(vp_rect) {
            let thumb = LiveThumbnail::attach(&thumb_host, entry.id);
            slots.push(PreviewSlot {
                entry: entry.clone(),
                card_dip,
                close_dip,
                vp_dip,
                thumb_host,
                thumb,
            });
        }
    }
    slots
}

fn fit_aspect_rect(src: Option<(i32, i32)>, dst_w: i32, dst_h: i32) -> PhysicalRect {
    let Some((sw, sh)) = src else {
        return PhysicalRect {
            left: 0,
            top: 0,
            right: dst_w,
            bottom: dst_h,
        };
    };
    let s_ratio = sw as f32 / sh.max(1) as f32;
    let d_ratio = dst_w as f32 / dst_h.max(1) as f32;
    let (rw, rh) = if s_ratio > d_ratio {
        (dst_w, (dst_w as f32 / s_ratio).round() as i32)
    } else {
        ((dst_h as f32 * s_ratio).round() as i32, dst_h)
    };
    let ox = ((dst_w - rw) / 2).max(0);
    let oy = ((dst_h - rh) / 2).max(0);
    PhysicalRect {
        left: ox,
        top: oy,
        right: ox + rw.max(1),
        bottom: oy + rh.max(1),
    }
}

fn point_in(x: f32, y: f32, r: [f32; 4]) -> bool {
    x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3]
}
