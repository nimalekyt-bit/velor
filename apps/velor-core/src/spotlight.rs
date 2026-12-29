pub(crate) mod history;
pub(crate) mod icons;
mod navigation;
mod quick;
mod results;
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
use crate::frame_render::RenderContext;
use crate::glass_panel::{FLOATING_SHADOW_PAD, offset_overlay_cmds};
use crate::macos_icons::push_search_icon;
use crate::spotlight_catalog::{
    SpotEntry, build_catalog, eval_math_expr, execute_entry, make_calc_entry, push_spot_row,
    score_catalog, spot_row_at_y,
};
use crate::spotlight_rows::{SpotKeyOutcome, apply_spot_keydown, push_spot_caret, spot_insert_str};
use crate::state::VelorAppState;

type GlassLayout = [[f32; 4]; MAX_GLASS_BUBBLES];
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
    notice: Option<String>,
    caret: usize,
    page: crate::spotlight_catalog::home::Page,
    home: Vec<SpotEntry>,
    catalog: Vec<SpotEntry>,
    calc_entry: Option<SpotEntry>,
    matches: Vec<usize>,
    selected: usize,
    offset: usize,
    wheel: i32,
    hovered: Option<usize>,
    cursor_local: Option<(f32, f32)>,
    last_caret_phase: i32,
    needs_redraw: bool,
    icons: icons::SearchIcons,
    quick: quick::QuickLook,
    clips: history::PageState,
    explicit_selection: bool,
}

impl SpotlightPopup {
    pub fn open(
        mon: &MonitorInfo,
        guard: &mut VelorAppState,
        rctx: &RenderContext,
        i18n: &I18nService,
    ) -> Result<Self, String> {
        let scale = mon
            .scale_factor()
            .factor()
            .min(mon.work_area.width() as f32 / (SPOT_W_DIP + 2. * FLOATING_SHADOW_PAD))
            .min(mon.work_area.height() as f32 / (SPOT_MAX_H_DIP + 2. * FLOATING_SHADOW_PAD));
        let w_px = (SPOT_W_DIP * scale).round() as i32;
        let h_px = (SPOT_MAX_H_DIP * scale).round() as i32;
        let pad_px = (FLOATING_SHADOW_PAD * scale).round() as i32;
        let inner_left = mon.work_area.left + (mon.work_area.width() - w_px) / 2;
        let inner_top = (mon.work_area.top + mon.work_area.height() / 4)
            .min(mon.work_area.bottom - h_px - pad_px)
            .max(mon.work_area.top + pad_px);
        let bounds = PhysicalRect {
            left: inner_left - pad_px,
            top: inner_top - pad_px,
            right: inner_left + w_px + pad_px,
            bottom: inner_top + h_px + pad_px,
        };
        let crate::popup_host::PopupHost {
            host,
            ev_rx,
            dcomp,
            capture,
        } = crate::popup_host::PopupHost::open(mon, bounds, guard, rctx)?;
        let open_spring = new_bloom_spring();
        guard.program_index.poll();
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
            notice: None,
            caret: 0,
            page: Default::default(),
            home: crate::spotlight_catalog::home::rows(Default::default(), guard, i18n, &catalog),
            catalog,
            calc_entry: None,
            matches: Vec::new(),
            selected: 0,
            offset: 0,
            wheel: 0,
            hovered: None,
            cursor_local: None,
            last_caret_phase: 0,
            needs_redraw: true,
            icons: icons::SearchIcons::default(),
            quick: Default::default(),
            clips: Default::default(),
            explicit_selection: false,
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

    pub fn update_and_render(
        &mut self,
        dt: f32,
        time_sec: f32,
        i18n: &I18nService,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
        rctx: &mut RenderContext,
    ) -> bool {
        let mut dirty = self.icons.collect(guard.config.uniform_macos_icons, rctx);
        dirty |= self.quick.collect();
        if !self.closing && !self.in_history() && guard.program_index.poll() {
            self.refresh_catalog(guard, i18n);
            dirty = true;
        }
        while let Ok(ev) = self.ev_rx.try_recv() {
            dirty = true;
            if !self.closing {
                self.handle_event(ev, i18n, guard, theme);
            }
        }
        // Events in the queue target the frame the user actually saw. Apply
        // them to the old IDs before publishing a newer clipboard revision.
        dirty |= self.sync_history(guard, i18n);
        let vis_n = self.visible_count();
        let target_h = if self.quick.active() {
            354.
        } else if vis_n == 0 {
            SPOT_EMPTY_H_DIP + SPOT_ROW_H_DIP + 12.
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
        let reduced =
            guard.config.animation_preset == config::schema::AnimationPreset::ReduceMotion;
        dirty |= settle(&mut self.height_spring, dt, tuning, reduced);
        self.sel_y.set_target(
            SPOT_EMPTY_H_DIP
                + 6.0
                + self.selected.saturating_sub(self.offset) as f32 * SPOT_ROW_H_DIP,
        );
        dirty |= settle(
            &mut self.sel_y,
            dt,
            SpringParams {
                stiffness: crate::tokens::SPRING_K,
                damping: crate::tokens::SPRING_D,
            },
            reduced,
        );
        let phase = if self.quick.active() {
            0
        } else {
            (time_sec * 2.0) as i32 % 2
        };
        if phase != self.last_caret_phase {
            self.last_caret_phase = phase;
            dirty = true;
        }
        if self.closing && self.open_spring.value <= 0.025 {
            self.host.hide();
            return true;
        }
        if rctx.refresh_backdrop(&self.host, &mut self.capture, self.bounds, guard) {
            dirty = true;
        }
        if self.needs_redraw || dirty || guard.sound.repaint {
            self.needs_redraw = false;
            self.render(time_sec, i18n, guard, theme, rctx);
        }
        false
    }

    fn glass_layout(
        &self,
        cur_h: f32,
        pad_px: f32,
        slide_y: f32,
        scale_k: f32,
        sw: u32,
    ) -> (GlassLayout, GlassLayout, [f32; 2]) {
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
            f32::from(self.cursor_local.is_some()),
            0.0,
        ];
        let cursor_px = self
            .cursor_local
            .map_or([sw as f32 * 0.5, pad_px + 33.0 * self.scale], |(cx, cy)| {
                [pad_px + cx * self.scale, pad_px + cy * self.scale]
            });
        (rects, flags, cursor_px)
    }
    fn render(
        &mut self,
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
            [0.038, 0.061, 0.108, 0.80]
        } else {
            [0.94, 0.96, 1.00, 0.76]
        };
        let (sw, sh) = self.dcomp.size();
        let pad_px = FLOATING_SHADOW_PAD * self.scale;
        let slide_y = -(1.0 - alpha) * 10.0 * self.scale;
        let scale_k = 0.92 + 0.08 * alpha;
        let has_bg = self.capture.as_ref().is_some_and(|c| c.has_valid_frame);
        let row_icon_paths = if self.quick.active() {
            Vec::new()
        } else {
            self.collect_row_icons(guard, rctx)
        };
        let bg_srv = has_bg
            .then(|| self.capture.as_ref().map(|c| c.srv()))
            .flatten();
        let (rects, flags, cursor_px) = self.glass_layout(cur_h, pad_px, slide_y, scale_k, sw);
        let (mut icon_draws, icon_rows) = crate::control_center_anim::build_spot_icon_draws(
            &row_icon_paths,
            if self.in_history() {
                &self.clips.atlas
            } else {
                &rctx.icon_cache
            },
            pad_px,
            self.scale,
            SPOT_EMPTY_H_DIP + 6.0,
            SPOT_ROW_H_DIP,
            slide_y,
            alpha,
        );
        if self.quick.active()
            && cur_h >= 345.
            && let Some(draw) = self
                .quick
                .icon(&rctx.gpu, self.scale, pad_px, slide_y, alpha)
        {
            icon_draws.push(draw);
        }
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
                    sound: rctx.sound,
                    sound_glass: rctx.sound_glass,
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
        #[cfg(all(test, debug_assertions))]
        crate::popup_frames::capture(&self.dcomp, rctx);
        let _ = self.dcomp.present_immediate();
    }

    fn collect_row_icons(
        &mut self,
        guard: &VelorAppState,
        rctx: &mut RenderContext,
    ) -> Vec<(usize, String)> {
        if self.in_history() {
            return self.clip_icons(guard, rctx);
        }
        let mut out = Vec::new();
        for row_idx in 0..self.visible_count() {
            if SPOT_EMPTY_H_DIP + 6.0 + row_idx as f32 * SPOT_ROW_H_DIP + 35.0
                > self.height_spring.value
            {
                break;
            }
            if let Some(p) = self
                .entry_at_row(row_idx)
                .and_then(|e| e.icon_path.as_ref())
            {
                let path = p.clone();
                if rctx.icon_cache.get(&path).is_none() {
                    self.icons.request(&path, guard.config.uniform_macos_icons);
                }
                out.push((row_idx, path));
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
        let sub = [fg[0], fg[1], fg[2], 0.80 * alpha];
        let mut cmds = Vec::with_capacity(64);
        push_search_icon(32.0 * s, 33.0 * s, s * 1.35, fg, &mut cmds);
        let caret_on = (time_sec * 2.0) as i32 % 2 == 0;
        let max_query_width = if self.notice.is_some() {
            SPOT_W_DIP - 230.
        } else {
            SPOT_W_DIP - 82.
        };
        let (disp, qcol) = if self.quick.active() {
            (i18n.text("spot-preview"), fg)
        } else if self.query.is_empty() {
            (self.page.prompt(i18n), sub)
        } else {
            (self.query.clone(), fg)
        };
        if caret_on && !self.quick.active() {
            push_spot_caret(
                &self.query,
                self.caret,
                s,
                alpha,
                max_query_width,
                overlay,
                &mut cmds,
            );
        }
        cmds.push(OverlayDrawCmd::Text {
            text: disp,
            x: 58.0 * s,
            y: 16.0 * s,
            w: max_query_width * s,
            h: 34.0 * s,
            color: qcol,
            size_px: 20.0 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        });
        if self.quick.active() {
            self.quick
                .draw(i18n, s, self.height_spring.value, fg, sub, &mut cmds);
        } else {
            self.draw_search_body(i18n, alpha, fg, sub, icon_rows, &mut cmds);
            if self.in_history() && self.notice.is_none() && self.query.is_empty() {
                cmds.push(OverlayDrawCmd::Text {
                    text: "Win + V".into(),
                    x: 430. * s,
                    y: 15. * s,
                    w: 102. * s,
                    h: 36. * s,
                    color: sub,
                    size_px: 13. * s,
                    bold: true,
                    align: OverlayTextAlign::Right,
                });
            }
        }
        let pad_px = FLOATING_SHADOW_PAD * s;
        offset_overlay_cmds(&mut cmds, pad_px, pad_px + slide_y);
        overlay.draw_on_surface(&surface, &cmds);
    }
}

fn settle(spring: &mut Spring, dt: f32, tuning: SpringParams, reduced: bool) -> bool {
    if reduced {
        let dirty = spring.value != spring.target || spring.velocity != 0.;
        *spring = Spring::new(spring.target);
        dirty
    } else {
        spring.step(dt, tuning)
    }
}

#[cfg(all(test, debug_assertions))]
mod frames;
