use config::ThemeConfig;
use core_types::{MonitorInfo, PhysicalRect};
use i18n::I18nService;
use physics::{Spring, SpringParams};
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::materials::{LiquidBubblesRequest, LiquidBubblesUniforms, MAX_GLASS_BUBBLES};
use render_engine::{DCompSurface, OverlayDrawCmd, OverlayTextAlign};
use std::sync::mpsc::Receiver;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::control_center_anim::{new_bloom_spring, step_popup_bloom};
use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{FLOATING_SHADOW_PAD, offset_overlay_cmds};
use crate::macos_icons::push_search_icon;
use crate::spotlight_catalog::{
    SpotEntry, build_catalog, eval_math_expr, execute_entry, make_calc_entry, push_spot_row,
    score_catalog, spot_row_at_y,
};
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
    sel_y: Spring,
    closing: bool,
    query: String,
    catalog: Vec<SpotEntry>,
    calc_entry: Option<SpotEntry>,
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
        let open_spring = new_bloom_spring();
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
            sel_y: Spring::new(SPOT_EMPTY_H_DIP + 6.0),
            closing: false,
            query: String::new(),
            catalog,
            calc_entry: None,
            matches: Vec::new(),
            selected: 0,
            hovered: None,
            cursor_local: None,
            last_caret_phase: 0,
            needs_redraw: true,
        };
        pop.recompute_matches(i18n);
        Ok(pop)
    }

    pub const fn is_closing(&self) -> bool {
        self.closing
    }

    pub fn dismiss_rect(&self) -> (isize, PhysicalRect) {
        (self.host.hwnd().0 as isize, self.bounds)
    }

    pub fn request_close(&mut self) {
        if !self.closing {
            self.closing = true;
            self.needs_redraw = true;
        }
    }

    fn visible_count(&self) -> usize {
        self.matches.len() + usize::from(self.calc_entry.is_some())
    }

    fn entry_at_row(&self, row: usize) -> Option<&SpotEntry> {
        if let Some(ref calc) = self.calc_entry {
            if row == 0 {
                return Some(calc);
            }
            return self.matches.get(row - 1).map(|&i| &self.catalog[i]);
        }
        self.matches.get(row).map(|&i| &self.catalog[i])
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
            self.handle_event(ev, i18n, guard, theme);
        }
        let vis_n = self.visible_count();
        let target_h = if vis_n == 0 {
            SPOT_EMPTY_H_DIP
        } else {
            SPOT_EMPTY_H_DIP + 12.0 + vis_n as f32 * SPOT_ROW_H_DIP
        };
        let tuning = guard.config.animation_preset.tuning().into();
        dirty |= step_popup_bloom(
            &mut self.open_spring,
            self.closing,
            dt,
            guard.config.animation_preset,
        );
        self.height_spring.set_target(target_h);
        dirty |= self.height_spring.step(dt, tuning);
        self.sel_y
            .set_target(SPOT_EMPTY_H_DIP + 6.0 + self.selected as f32 * SPOT_ROW_H_DIP);
        dirty |= self.sel_y.step(
            dt,
            SpringParams {
                stiffness: 380.0,
                damping: 30.0,
            },
        );
        let phase = (time_sec * 2.0) as i32 % 2;
        if phase != self.last_caret_phase {
            self.last_caret_phase = phase;
            dirty = true;
        }
        if self.closing && self.open_spring.value <= 0.025 {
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
        i18n: &I18nService,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
    ) {
        match ev {
            HostWindowEvent::KeyChar(ch) => {
                self.query.push(ch);
                self.recompute_matches(i18n);
            }
            HostWindowEvent::KeyDown(vk) => match vk {
                0x08 => {
                    self.query.pop();
                    self.recompute_matches(i18n);
                }
                0x2E => {
                    if !self.query.is_empty() {
                        self.query.clear();
                        self.recompute_matches(i18n);
                    }
                }
                0x26 => self.selected = self.selected.saturating_sub(1),
                0x28 | 0x09 => {
                    let count = self.visible_count();
                    if count > 0 {
                        self.selected = (self.selected + 1).min(count - 1);
                    }
                }
                0x0D => self.activate_index(self.selected, guard, theme),
                _ => {}
            },
            HostWindowEvent::CursorMoved(px, py) => {
                let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                self.cursor_local = Some((lx, ly));
                self.hovered = spot_row_at_y(
                    lx,
                    ly,
                    SPOT_W_DIP,
                    SPOT_EMPTY_H_DIP,
                    SPOT_ROW_H_DIP,
                    self.visible_count(),
                );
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
                if let Some(idx) = spot_row_at_y(
                    lx,
                    ly,
                    SPOT_W_DIP,
                    SPOT_EMPTY_H_DIP,
                    SPOT_ROW_H_DIP,
                    self.visible_count(),
                ) {
                    self.activate_index(idx, guard, theme);
                }
            }
            HostWindowEvent::FocusLost | HostWindowEvent::Closed => self.closing = true,
            _ => {}
        }
    }

    fn recompute_matches(&mut self, i18n: &I18nService) {
        self.calc_entry =
            eval_math_expr(&self.query).map(|ans| make_calc_entry(&self.query, &ans, i18n));
        let max_cat = if self.calc_entry.is_some() {
            SPOT_MAX_ROWS - 1
        } else {
            SPOT_MAX_ROWS
        };
        self.matches = score_catalog(&self.catalog, &self.query, max_cat);
        self.selected = 0;
    }

    fn activate_index(&mut self, row: usize, guard: &mut VelorAppState, theme: &mut ThemeConfig) {
        let Some(entry) = self.entry_at_row(row) else {
            return;
        };
        execute_entry(&entry.target, guard, theme);
        self.closing = true;
    }

    fn render(
        &self,
        time_sec: f32,
        i18n: &I18nService,
        guard: &VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) {
        let alpha = self.open_spring.value.clamp(0.0, 1.0);
        let cur_h = self
            .height_spring
            .value
            .clamp(SPOT_EMPTY_H_DIP, SPOT_MAX_H_DIP);
        let dark = crate::control_center_anim::is_dark_tint(theme.tint_color);
        let tint = if dark {
            [0.09, 0.11, 0.16, 0.24]
        } else {
            [0.94, 0.96, 1.00, 0.34]
        };
        let (sw, sh) = self.dcomp.size();
        let pad_px = FLOATING_SHADOW_PAD * self.scale;
        let slide_y = -(1.0 - alpha) * 10.0 * self.scale;
        let scale_k = 0.92 + 0.08 * alpha;
        let has_bg = self.capture.as_ref().is_some_and(|c| c.has_valid_frame);
        let bg_srv = has_bg
            .then(|| self.capture.as_ref().map(|c| c.srv()))
            .flatten();
        let mut rects = [[0.0_f32; 4]; MAX_GLASS_BUBBLES];
        let mut flags = [[0.0_f32; 4]; MAX_GLASS_BUBBLES];
        rects[0] = [
            pad_px + (SPOT_W_DIP * 0.5) * self.scale,
            pad_px + (cur_h * 0.5) * self.scale + slide_y,
            (SPOT_W_DIP * 0.5) * self.scale * scale_k,
            (cur_h * 0.5) * self.scale * scale_k,
        ];
        flags[0] = [
            22.0 * self.scale * scale_k,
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
        let row_icon_paths = self.collect_row_icons(guard, rctx);
        let (icon_draws, icon_rows) = crate::control_center_anim::build_spot_icon_draws(
            &row_icon_paths,
            &rctx.icon_cache,
            pad_px,
            self.scale,
            SPOT_EMPTY_H_DIP + 6.0,
            SPOT_ROW_H_DIP,
            slide_y,
            alpha,
        );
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
                icons: &icon_draws,
            },
        );
        self.draw_overlay(alpha, slide_y, dark, time_sec, &icon_rows, i18n, rctx);
        let _ = self.dcomp.present_immediate();
    }

    fn collect_row_icons(
        &self,
        guard: &VelorAppState,
        rctx: &mut RenderContext,
    ) -> Vec<(usize, String)> {
        let mut out = Vec::new();
        for row_idx in 0..self.visible_count() {
            if let Some(p) = self
                .entry_at_row(row_idx)
                .and_then(|e| e.icon_path.as_ref())
            {
                crate::spotlight_catalog::ensure_spot_icon(
                    p,
                    guard.config.uniform_macos_icons,
                    rctx,
                );
                out.push((row_idx, p.clone()));
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_overlay(
        &self,
        alpha: f32,
        slide_y: f32,
        dark: bool,
        time_sec: f32,
        icon_rows: &[usize],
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
        let caret_on = (time_sec * 2.0) as i32 % 2 == 0;
        let caret = if caret_on { "|" } else { "" };
        let (disp, qcol) = if self.query.is_empty() {
            (i18n.text("spotlight-placeholder"), sub)
        } else {
            (format!("{}{}", self.query, caret), fg)
        };
        if self.query.is_empty() && caret_on {
            cmds.push(OverlayDrawCmd::Line {
                x1: 56.0 * s,
                y1: 21.0 * s,
                x2: 56.0 * s,
                y2: 45.0 * s,
                width: 1.8 * s,
                color: [0.24, 0.68, 1.0, 0.92 * alpha],
            });
        }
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
        self.push_results_overlay(s, alpha, fg, sub, icon_rows, &mut cmds);
        let pad_px = FLOATING_SHADOW_PAD * s;
        offset_overlay_cmds(&mut cmds, pad_px, pad_px + slide_y);
        overlay.draw_on_surface(&surface, &cmds);
    }

    fn push_results_overlay(
        &self,
        s: f32,
        alpha: f32,
        fg: [f32; 4],
        sub: [f32; 4],
        icon_rows: &[usize],
        cmds: &mut Vec<OverlayDrawCmd>,
    ) {
        let count = self.visible_count();
        if count == 0 {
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
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: 12.0 * s,
            y: self.sel_y.value * s,
            w: (SPOT_W_DIP - 24.0) * s,
            h: (SPOT_ROW_H_DIP - 4.0) * s,
            radius: 10.0 * s,
            fill: [0.04, 0.52, 1.00, 0.88 * alpha],
            border: [1.0, 1.0, 1.0, 0.18 * alpha],
        });
        for row_idx in 0..count {
            if let Some(entry) = self.entry_at_row(row_idx) {
                push_spot_row(
                    row_idx,
                    row_idx == self.selected,
                    icon_rows.contains(&row_idx),
                    entry,
                    SPOT_W_DIP,
                    SPOT_EMPTY_H_DIP,
                    SPOT_ROW_H_DIP,
                    s,
                    alpha,
                    fg,
                    sub,
                    cmds,
                );
            }
        }
    }
}
