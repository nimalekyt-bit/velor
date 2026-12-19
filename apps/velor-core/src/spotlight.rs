use config::ThemeConfig;
use core_types::{MonitorInfo, PhysicalRect};
use i18n::I18nService;
use physics::Spring;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::materials::{LiquidBubblesRequest, LiquidBubblesUniforms, MAX_GLASS_BUBBLES};
use render_engine::{DCompSurface, OverlayDrawCmd, OverlayTextAlign};
use std::sync::mpsc::Receiver;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{FLOATING_SHADOW_PAD, offset_overlay_cmds};
use crate::macos_icons::push_search_icon;
use crate::spotlight_catalog::{SpotEntry, build_catalog, execute_entry};
use crate::state::VelorAppState;

const SPOT_W_DIP: f32 = 560.0;
const SPOT_EMPTY_H_DIP: f32 = 66.0;
const SPOT_ROW_H_DIP: f32 = 46.0;
const SPOT_MAX_ROWS: usize = 6;
const SPOT_MAX_H_DIP: f32 = 368.0;

pub struct SpotlightPopup {
    host: HostWindow,
    ev_rx: Receiver<HostWindowEvent>,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    bounds: PhysicalRect,
    scale: f32,
    open_spring: Spring,
    height_spring: Spring,
    closing: bool,
    query: String,
    catalog: Vec<SpotEntry>,
    matches: Vec<usize>,
    selected: usize,
    hovered: Option<usize>,
    cursor_local: Option<(f32, f32)>,
    last_caret_phase: i32,
    needs_redraw: bool,
}

impl SpotlightPopup {
    pub fn open(
        mon: &MonitorInfo,
        guard: &mut VelorAppState,
        rctx: &RenderContext,
        i18n: &I18nService,
    ) -> Result<Self, String> {
        let scale = mon.scale_factor().factor();
        let w_px = (SPOT_W_DIP * scale).round() as i32;
        let h_px = (SPOT_MAX_H_DIP * scale).round() as i32;
        let pad_px = (FLOATING_SHADOW_PAD * scale).round() as i32;
        let inner_left = mon.bounds.left + (mon.bounds.width() - w_px) / 2;
        let inner_top = mon.bounds.top + (mon.bounds.height() / 4).max(76);
        let bounds = PhysicalRect {
            left: inner_left - pad_px,
            top: inner_top - pad_px,
            right: inner_left + w_px + pad_px,
            bottom: inner_top + h_px + pad_px,
        };
        let (tx, ev_rx) = std::sync::mpsc::channel();
        let host = HostWindow::create_popup(bounds, rctx.use_capture, tx)?;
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
            capture_static_roi(bounds, mon.bounds, cap, &rctx.gpu, guard);
        }
        host.show_activated();
        let mut open_spring = Spring::new(0.84);
        open_spring.set_target(1.0);
        let catalog = build_catalog(guard, i18n);
        let mut pop = Self {
            host,
            ev_rx,
            dcomp,
            capture,
            bounds,
            scale,
            open_spring,
            height_spring: Spring::new(SPOT_EMPTY_H_DIP),
            closing: false,
            query: String::new(),
            catalog,
            matches: Vec::new(),
            selected: 0,
            hovered: None,
            cursor_local: None,
            last_caret_phase: 0,
            needs_redraw: true,
        };
        pop.recompute_matches();
        Ok(pop)
    }

    pub fn update_and_render(
        &mut self,
        dt: f32,
        time_sec: f32,
        i18n: &I18nService,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
        rctx: &mut RenderContext,
    ) -> bool {
        let mut dirty = false;
        while let Ok(ev) = self.ev_rx.try_recv() {
            dirty = true;
            self.handle_event(ev, guard, theme);
        }
        let target_h = if self.matches.is_empty() {
            SPOT_EMPTY_H_DIP
        } else {
            SPOT_EMPTY_H_DIP + 12.0 + self.matches.len() as f32 * SPOT_ROW_H_DIP
        };
        let tuning = guard.config.animation_preset.tuning().into();
        self.open_spring
            .set_target(if self.closing { 0.0 } else { 1.0 });
        dirty |= self.open_spring.step(dt, tuning);
        self.height_spring.set_target(target_h);
        dirty |= self.height_spring.step(dt, tuning);
        let phase = (time_sec * 2.0) as i32 % 2;
        if !self.query.is_empty() && phase != self.last_caret_phase {
            self.last_caret_phase = phase;
            dirty = true;
        }
        if self.closing && self.open_spring.value <= 0.14 {
            self.host.hide();
            return true;
        }
        if rctx.use_capture
            && let Some(ref mut cap) = self.capture
            && cap.try_acquire_roi(&rctx.gpu.device, &rctx.gpu.context, self.bounds)
        {
            dirty = true;
        }
        if self.needs_redraw || dirty {
            self.needs_redraw = false;
            self.render(time_sec, i18n, guard, theme, rctx);
        }
        false
    }

    fn handle_event(
        &mut self,
        ev: HostWindowEvent,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
    ) {
        match ev {
            HostWindowEvent::KeyChar(ch) => {
                self.query.push(ch);
                self.recompute_matches();
            }
            HostWindowEvent::KeyDown(vk) => match vk {
                0x08 => {
                    self.query.pop();
                    self.recompute_matches();
                }
                0x26 => self.selected = self.selected.saturating_sub(1),
                0x28 | 0x09 => {
                    if !self.matches.is_empty() {
                        self.selected = (self.selected + 1).min(self.matches.len() - 1);
                    }
                }
                0x0D => self.activate_index(self.selected, guard, theme),
                _ => {}
            },
            HostWindowEvent::CursorMoved(px, py) => {
                let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                self.cursor_local = Some((lx, ly));
                self.hovered = row_at_y(lx, ly, self.matches.len());
                if let Some(idx) = self.hovered {
                    self.selected = idx;
                }
            }
            HostWindowEvent::CursorLeft => {
                self.cursor_local = None;
                self.hovered = None;
            }
            HostWindowEvent::LeftClick(px, py) => {
                let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                if let Some(idx) = row_at_y(lx, ly, self.matches.len()) {
                    self.activate_index(idx, guard, theme);
                }
            }
            HostWindowEvent::FocusLost | HostWindowEvent::Closed => self.closing = true,
            _ => {}
        }
    }

    fn recompute_matches(&mut self) {
        let q = self.query.trim().to_lowercase();
        let mut scored: Vec<(i32, usize)> = Vec::new();
        for (idx, item) in self.catalog.iter().enumerate() {
            if q.is_empty() {
                if matches!(
                    item.target,
                    crate::spotlight_catalog::EntryTarget::VelorSettings
                        | crate::spotlight_catalog::EntryTarget::ControlCenter
                        | crate::spotlight_catalog::EntryTarget::NextTheme
                        | crate::spotlight_catalog::EntryTarget::Terminal
                        | crate::spotlight_catalog::EntryTarget::Window(_)
                ) {
                    scored.push((idx as i32, idx));
                }
                continue;
            }
            let title_l = item.title.to_lowercase();
            let sub_l = item.subtitle.to_lowercase();
            if title_l.starts_with(&q) {
                scored.push((0, idx));
            } else if title_l.contains(&q) {
                scored.push((1, idx));
            } else if sub_l.contains(&q) {
                scored.push((2, idx));
            }
        }
        scored.sort_by_key(|&(score, idx)| (score, idx));
        self.matches = scored
            .into_iter()
            .map(|(_, idx)| idx)
            .take(SPOT_MAX_ROWS)
            .collect();
        self.selected = 0;
    }

    fn activate_index(&mut self, row: usize, guard: &mut VelorAppState, theme: &mut ThemeConfig) {
        let Some(&cat_idx) = self.matches.get(row) else {
            return;
        };
        execute_entry(&self.catalog[cat_idx].target, guard, theme);
        self.closing = true;
    }

    fn render(
        &self,
        time_sec: f32,
        i18n: &I18nService,
        _guard: &VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) {
        let alpha = self.open_spring.value.clamp(0.0, 1.0);
        let cur_h = self
            .height_spring
            .value
            .clamp(SPOT_EMPTY_H_DIP, SPOT_MAX_H_DIP);
        let dark = 0.2126 * theme.tint_color[0]
            + 0.7152 * theme.tint_color[1]
            + 0.0722 * theme.tint_color[2]
            < 0.46;
        let tint = if dark {
            [0.09, 0.11, 0.16, 0.24]
        } else {
            [0.94, 0.96, 1.00, 0.34]
        };
        let (sw, sh) = self.dcomp.size();
        let pad_px = FLOATING_SHADOW_PAD * self.scale;
        let has_bg = self.capture.as_ref().is_some_and(|c| c.has_valid_frame);
        let bg_srv = has_bg
            .then(|| self.capture.as_ref().map(|c| c.srv()))
            .flatten();
        let mut rects = [[0.0_f32; 4]; MAX_GLASS_BUBBLES];
        let mut flags = [[0.0_f32; 4]; MAX_GLASS_BUBBLES];
        rects[0] = [
            pad_px + (SPOT_W_DIP * 0.5) * self.scale,
            pad_px + (cur_h * 0.5) * self.scale,
            (SPOT_W_DIP * 0.5) * self.scale,
            (cur_h * 0.5) * self.scale,
        ];
        flags[0] = [
            22.0 * self.scale,
            0.0,
            if self.cursor_local.is_some() {
                1.0
            } else {
                0.0
            },
            0.0,
        ];
        let cursor_px = self
            .cursor_local
            .map_or([sw as f32 * 0.5, pad_px + 33.0 * self.scale], |(cx, cy)| {
                [pad_px + cx * self.scale, pad_px + cy * self.scale]
            });
        rctx.render_engine.render_liquid_bubbles(
            &rctx.gpu.device,
            &rctx.gpu.context,
            &LiquidBubblesRequest {
                rtv: self.dcomp.rtv(),
                width: sw,
                height: sh,
                bg_srv,
                bg_generation: self.capture.as_ref().map_or(0, |c| c.generation),
                uniforms: LiquidBubblesUniforms {
                    surface_size: [sw as f32, sh as f32],
                    count: 1.0,
                    alpha,
                    tint_color: tint,
                    rim_color: [1.0, 1.0, 1.0, 0.78],
                    time_sec,
                    has_live_bg: if has_bg { 1.0 } else { 0.0 },
                    cursor_px,
                    rects,
                    radii_flags: flags,
                },
            },
        );
        self.draw_overlay(alpha, dark, time_sec, i18n, rctx);
        let _ = self.dcomp.present_immediate();
    }

    fn draw_overlay(
        &self,
        alpha: f32,
        dark: bool,
        time_sec: f32,
        i18n: &I18nService,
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
            [1.0, 1.0, 1.0, 0.98 * alpha]
        } else {
            [0.09, 0.11, 0.16, 0.96 * alpha]
        };
        let sub = [fg[0], fg[1], fg[2], 0.65 * alpha];
        let mut cmds = Vec::with_capacity(64);
        push_search_icon(32.0 * s, 33.0 * s, s * 1.35, fg, &mut cmds);
        let caret = if (time_sec * 2.0) as i32 % 2 == 0 {
            "|"
        } else {
            ""
        };
        let (disp, qcol) = if self.query.is_empty() {
            (i18n.text("spotlight-placeholder"), sub)
        } else {
            (format!("{}{}", self.query, caret), fg)
        };
        cmds.push(OverlayDrawCmd::Text {
            text: disp,
            x: 58.0 * s,
            y: 16.0 * s,
            w: (SPOT_W_DIP - 80.0) * s,
            h: 34.0 * s,
            color: qcol,
            size_px: 20.0 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        });
        self.push_results_overlay(s, alpha, fg, sub, &mut cmds);
        let pad_px = FLOATING_SHADOW_PAD * s;
        offset_overlay_cmds(&mut cmds, pad_px, pad_px);
        overlay.draw_on_surface(&surface, &cmds);
    }

    fn push_results_overlay(
        &self,
        s: f32,
        alpha: f32,
        fg: [f32; 4],
        sub: [f32; 4],
        cmds: &mut Vec<OverlayDrawCmd>,
    ) {
        if self.matches.is_empty() {
            return;
        }
        cmds.push(OverlayDrawCmd::Line {
            x1: 18.0 * s,
            y1: SPOT_EMPTY_H_DIP * s,
            x2: (SPOT_W_DIP - 18.0) * s,
            y2: SPOT_EMPTY_H_DIP * s,
            width: 1.0,
            color: [fg[0], fg[1], fg[2], 0.14 * alpha],
        });
        for (row_idx, &cat_idx) in self.matches.iter().enumerate() {
            let entry = &self.catalog[cat_idx];
            push_spot_row(
                row_idx,
                row_idx == self.selected,
                entry,
                s,
                alpha,
                fg,
                sub,
                cmds,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn push_spot_row(
    row_idx: usize,
    active: bool,
    entry: &SpotEntry,
    s: f32,
    alpha: f32,
    fg: [f32; 4],
    sub: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let ry = SPOT_EMPTY_H_DIP + 6.0 + row_idx as f32 * SPOT_ROW_H_DIP;
    if active {
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: 12.0 * s,
            y: ry * s,
            w: (SPOT_W_DIP - 24.0) * s,
            h: (SPOT_ROW_H_DIP - 4.0) * s,
            radius: 10.0 * s,
            fill: [0.04, 0.52, 1.00, 0.88 * alpha],
            border: [1.0, 1.0, 1.0, 0.18 * alpha],
        });
    }
    let title_col = if active { [1.0, 1.0, 1.0, alpha] } else { fg };
    let sub_col = if active {
        [1.0, 1.0, 1.0, 0.78 * alpha]
    } else {
        sub
    };
    let bc = entry.badge_color;
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: 24.0 * s,
            y: (ry + 7.0) * s,
            w: 28.0 * s,
            h: 28.0 * s,
            radius: 7.0 * s,
            fill: [bc[0], bc[1], bc[2], 0.92 * alpha],
            border: [1.0, 1.0, 1.0, 0.25 * alpha],
        },
        OverlayDrawCmd::Text {
            text: entry
                .title
                .chars()
                .next()
                .unwrap_or('V')
                .to_uppercase()
                .to_string(),
            x: 24.0 * s,
            y: (ry + 7.0) * s,
            w: 28.0 * s,
            h: 28.0 * s,
            color: [1.0, 1.0, 1.0, alpha],
            size_px: 13.0 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        },
        OverlayDrawCmd::Text {
            text: entry.title.clone(),
            x: 62.0 * s,
            y: (ry + 5.0) * s,
            w: 360.0 * s,
            h: 20.0 * s,
            color: title_col,
            size_px: 13.2 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: entry.subtitle.clone(),
            x: 62.0 * s,
            y: (ry + 23.0) * s,
            w: 360.0 * s,
            h: 15.0 * s,
            color: sub_col,
            size_px: 10.6 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: entry.kind_tag.clone(),
            x: (SPOT_W_DIP - 134.0) * s,
            y: ry * s,
            w: 108.0 * s,
            h: (SPOT_ROW_H_DIP - 4.0) * s,
            color: sub_col,
            size_px: 10.8 * s,
            bold: false,
            align: OverlayTextAlign::Right,
        },
    ]);
}

fn row_at_y(lx: f32, ly: f32, count: usize) -> Option<usize> {
    if !(12.0..=SPOT_W_DIP - 12.0).contains(&lx) || ly < SPOT_EMPTY_H_DIP + 6.0 {
        return None;
    }
    let idx = ((ly - (SPOT_EMPTY_H_DIP + 6.0)) / SPOT_ROW_H_DIP) as usize;
    (idx < count).then_some(idx)
}
