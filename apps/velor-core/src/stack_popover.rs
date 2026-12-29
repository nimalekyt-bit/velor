use config::ThemeConfig;
use core_types::{DockPosition, MonitorInfo, PhysicalRect};
use i18n::I18nService;
use physics::{Spring, SpringParams};
use render_engine::DCompSurface;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::materials::{LiquidBubblesRequest, LiquidBubblesUniforms, MAX_GLASS_BUBBLES};
use render_engine::{OverlayDrawCmd, OverlayTextAlign};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use tray_widgets::stacks::{StackEntry, default_downloads_dir, scan_stack_entries};
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::control_center_anim::{
    build_spot_icon_draws, is_dark_tint, new_bloom_spring, step_popup_bloom,
};
use crate::frame_render::RenderContext;
use crate::glass_panel::{FLOATING_SHADOW_PAD, offset_overlay_cmds};
use crate::state::VelorAppState;

const STACK_W: f32 = 324.0;
const HEADER_H: f32 = 42.0;
const ROW_H: f32 = 40.0;
const FOOTER_H: f32 = 44.0;
const MAX_ITEMS: usize = 7;

pub struct StackPopover {
    host: HostWindow,
    ev_rx: Receiver<HostWindowEvent>,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    bounds: PhysicalRect,
    scale: f32,
    folder: PathBuf,
    entries: Vec<StackEntry>,
    inner_h: f32,
    open_spring: Spring,
    hover_y: Spring,
    hover_alpha: Spring,
    hover_init: bool,
    hovered_row: Option<usize>,
    footer_hovered: bool,
    closing: bool,
    needs_redraw: bool,
}

impl StackPopover {
    pub fn open(
        mon: &MonitorInfo,
        anchor_x: i32,
        pos: DockPosition,
        guard: &mut VelorAppState,
        rctx: &RenderContext,
    ) -> Result<Self, String> {
        let folder =
            default_downloads_dir().ok_or_else(|| "Downloads folder missing".to_owned())?;
        let entries = scan_stack_entries(&folder, MAX_ITEMS);
        let scale = mon.scale_factor().factor();
        let rows = entries.len().max(1) as f32;
        let inner_h = HEADER_H + rows * ROW_H + FOOTER_H;
        let bounds = compute_stack_bounds(mon.bounds, anchor_x, pos, scale, inner_h);

        let crate::popup_host::PopupHost {
            host,
            ev_rx,
            dcomp,
            capture,
        } = crate::popup_host::PopupHost::open(mon, bounds, guard, rctx)?;
        Ok(Self {
            host,
            ev_rx,
            dcomp,
            capture,
            bounds,
            scale,
            folder,
            entries,
            inner_h,
            open_spring: new_bloom_spring(),
            hover_y: Spring::new(HEADER_H),
            hover_alpha: Spring::new(0.0),
            hover_init: false,
            hovered_row: None,
            footer_hovered: false,
            closing: false,
            needs_redraw: true,
        })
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
        guard: &VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) -> bool {
        self.process_events();
        let mut active = step_popup_bloom(
            &mut self.open_spring,
            self.closing,
            dt,
            guard.config.animation_preset,
        );
        let glide = SpringParams {
            stiffness: crate::tokens::SPRING_K,
            damping: crate::tokens::SPRING_D,
        };
        active |= self.hover_alpha.step(dt, glide);
        if self.hover_init {
            active |= self.hover_y.step(dt, glide);
            if self.hover_alpha.value < 0.02 && self.hover_alpha.target < 0.01 {
                self.hover_init = false;
            }
        }
        if self.closing && self.open_spring.value <= 0.025 {
            self.host.hide();
            return true;
        }
        if rctx.refresh_backdrop(&self.host, &mut self.capture, self.bounds, guard) {
            active = true;
        }
        if self.needs_redraw || active || guard.sound.repaint {
            self.needs_redraw = false;
            self.render(time_sec, i18n, guard, theme, rctx);
        }
        false
    }

    fn process_events(&mut self) {
        while let Ok(ev) = self.ev_rx.try_recv() {
            match ev {
                HostWindowEvent::CursorMoved(px, py) => {
                    let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let next_row = hit_stack_row(lx, ly, self.entries.len());
                    let next_foot = (12.0..=STACK_W - 12.0).contains(&lx)
                        && (self.inner_h - FOOTER_H + 6.0..=self.inner_h - 8.0).contains(&ly);
                    if next_row != self.hovered_row || next_foot != self.footer_hovered {
                        self.hovered_row = next_row;
                        self.footer_hovered = next_foot;
                        self.set_hover_target(next_row);
                        self.needs_redraw = true;
                    }
                }
                HostWindowEvent::CursorLeft => {
                    if self.hovered_row.take().is_some() || std::mem::take(&mut self.footer_hovered)
                    {
                        self.set_hover_target(None);
                        self.needs_redraw = true;
                    }
                }
                HostWindowEvent::LeftClick(px, py) => {
                    let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    if let Some(idx) = hit_stack_row(lx, ly, self.entries.len()) {
                        let _ =
                            win_platform::jump_lists::open_target_default(&self.entries[idx].path);
                        self.request_close();
                    } else if (12.0..=STACK_W - 12.0).contains(&lx)
                        && (self.inner_h - FOOTER_H + 6.0..=self.inner_h - 8.0).contains(&ly)
                    {
                        let _ = win_platform::jump_lists::open_target_default(&self.folder);
                        self.request_close();
                    }
                }
                HostWindowEvent::KeyDown(13 | 32) => {
                    if let Some(entry) = self.hovered_row.and_then(|i| self.entries.get(i)) {
                        let _ = win_platform::jump_lists::open_target_default(&entry.path);
                        self.request_close();
                    }
                }
                HostWindowEvent::KeyDown(key) if key != 27 => {
                    if let Some(i) =
                        crate::popup_host::navigate(key, self.hovered_row, self.entries.len(), 1)
                    {
                        self.hovered_row = Some(i);
                        self.footer_hovered = false;
                        self.set_hover_target(Some(i));
                        self.needs_redraw = true;
                    }
                }
                ref event if crate::popup_host::dismiss(event) => self.request_close(),
                _ => {}
            }
        }
    }

    fn set_hover_target(&mut self, next: Option<usize>) {
        if let Some(idx) = next {
            let y = HEADER_H + idx as f32 * ROW_H;
            if !self.hover_init || self.hover_alpha.value < 0.04 {
                self.hover_y = Spring::new(y);
                self.hover_init = true;
            } else {
                self.hover_y.set_target(y);
            }
            self.hover_alpha.set_target(1.0);
        } else {
            self.hover_alpha.set_target(0.0);
        }
    }

    fn render(
        &self,
        time_sec: f32,
        i18n: &I18nService,
        guard: &VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) {
        let paths = self.collect_stack_icons(guard, rctx);

        let alpha = self.open_spring.value.clamp(0.0, 1.0);
        let dark = is_dark_tint(theme.tint_color);
        let tint = if dark {
            [0.08, 0.11, 0.16, 0.24]
        } else {
            [0.94, 0.96, 1.0, 0.36]
        };
        let (sw, sh) = self.dcomp.size();
        let pad_px = FLOATING_SHADOW_PAD * self.scale;
        let scale_k = 0.89 + 0.11 * alpha;
        let slide_y = (1.0 - alpha) * 14.0 * self.scale;
        let has_bg = self.capture.as_ref().is_some_and(|c| c.has_valid_frame);
        let bg_srv = has_bg
            .then(|| self.capture.as_ref().map(|c| c.srv()))
            .flatten();
        let mut rects = [[0.0_f32; 4]; MAX_GLASS_BUBBLES];
        let mut flags = [[0.0_f32; 4]; MAX_GLASS_BUBBLES];
        rects[0] = [
            pad_px + STACK_W * 0.5 * self.scale,
            pad_px + self.inner_h * 0.5 * self.scale + slide_y,
            STACK_W * 0.5 * self.scale * scale_k,
            self.inner_h * 0.5 * self.scale * scale_k,
        ];
        flags[0] = [20.0 * self.scale * scale_k, 0.0, 0.0, 0.0];
        let (icons, _) = build_spot_icon_draws(
            &paths,
            &rctx.icon_cache,
            pad_px,
            self.scale,
            HEADER_H,
            ROW_H,
            slide_y - 1.0 * self.scale,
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
                    sound: rctx.sound,
                    sound_glass: rctx.sound_glass,
                    surface_size: [sw as f32, sh as f32],
                    count: 1.0,
                    alpha,
                    tint_color: tint,
                    rim_color: [1.0, 1.0, 1.0, 0.78],
                    time_sec,
                    has_live_bg: if has_bg { 1.0 } else { 0.0 },
                    cursor_px: [sw as f32 * 0.5, sh as f32 * 0.5],
                    rects,
                    radii_flags: flags,
                },
                icons: &icons,
            },
        );
        self.draw_overlay(alpha, slide_y, dark, i18n, rctx);
        let _ = self.dcomp.present_immediate();
    }

    fn collect_stack_icons(
        &self,
        guard: &VelorAppState,
        rctx: &mut RenderContext,
    ) -> Vec<(usize, String)> {
        self.entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let p = e.path.to_string_lossy().into_owned();
                crate::spotlight_catalog::ensure_spot_icon(
                    &p,
                    guard.config.uniform_macos_icons,
                    rctx,
                );
                (i, p)
            })
            .collect()
    }

    fn draw_overlay(
        &self,
        alpha: f32,
        slide_y: f32,
        dark: bool,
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
            [1.0, 1.0, 1.0, 0.96 * alpha]
        } else {
            [0.09, 0.11, 0.16, 0.96 * alpha]
        };
        let sub = [fg[0], fg[1], fg[2], 0.62 * alpha];
        let mut cmds = vec![
            OverlayDrawCmd::Text {
                text: format!("{} ({})", i18n.text("stack-downloads"), self.entries.len()),
                x: 18.0 * s,
                y: 12.0 * s,
                w: (STACK_W - 36.0) * s,
                h: 22.0 * s,
                color: fg,
                size_px: 13.6 * s,
                bold: true,
                align: OverlayTextAlign::Left,
            },
            OverlayDrawCmd::Line {
                x1: 14.0 * s,
                y1: (HEADER_H - 1.0) * s,
                x2: (STACK_W - 14.0) * s,
                y2: (HEADER_H - 1.0) * s,
                width: 1.0,
                color: [fg[0], fg[1], fg[2], 0.14 * alpha],
            },
        ];
        self.push_rows_and_footer(s, alpha, fg, sub, i18n, &mut cmds);
        offset_overlay_cmds(
            &mut cmds,
            FLOATING_SHADOW_PAD * s,
            FLOATING_SHADOW_PAD * s + slide_y,
        );
        overlay.draw_on_surface(&surface, &cmds);
    }

    fn push_rows_and_footer(
        &self,
        s: f32,
        alpha: f32,
        fg: [f32; 4],
        sub: [f32; 4],
        i18n: &I18nService,
        cmds: &mut Vec<OverlayDrawCmd>,
    ) {
        let ha = self.hover_alpha.value.clamp(0.0, 1.0);
        if self.hover_init && ha > 0.03 {
            cmds.push(OverlayDrawCmd::RoundedPill {
                x: 10.0 * s,
                y: (self.hover_y.value + 2.0) * s,
                w: (STACK_W - 20.0) * s,
                h: (ROW_H - 4.0) * s,
                radius: 9.0 * s,
                fill: [fg[0], fg[1], fg[2], 0.14 * ha * alpha],
                border: [1.0, 1.0, 1.0, 0.18 * ha * alpha],
            });
        }
        if self.entries.is_empty() {
            cmds.push(OverlayDrawCmd::Text {
                text: i18n.text("stack-empty"),
                x: 18.0 * s,
                y: HEADER_H * s,
                w: (STACK_W - 36.0) * s,
                h: ROW_H * s,
                color: sub,
                size_px: 12.0 * s,
                bold: false,
                align: OverlayTextAlign::Center,
            });
        } else {
            for (idx, ent) in self.entries.iter().enumerate() {
                let ry = HEADER_H + idx as f32 * ROW_H;
                cmds.extend([
                    OverlayDrawCmd::Text {
                        text: ent.name.clone(),
                        x: 62.0 * s,
                        y: ry * s,
                        w: 184.0 * s,
                        h: ROW_H * s,
                        color: fg,
                        size_px: 12.0 * s,
                        bold: self.hovered_row == Some(idx),
                        align: OverlayTextAlign::Left,
                    },
                    OverlayDrawCmd::Text {
                        text: ent.size_label.clone(),
                        x: 248.0 * s,
                        y: ry * s,
                        w: 60.0 * s,
                        h: ROW_H * s,
                        color: sub,
                        size_px: 10.6 * s,
                        bold: false,
                        align: OverlayTextAlign::Right,
                    },
                ]);
            }
        }
        self.push_footer(s, alpha, fg, i18n, cmds);
    }

    fn push_footer(
        &self,
        s: f32,
        alpha: f32,
        fg: [f32; 4],
        i18n: &I18nService,
        cmds: &mut Vec<OverlayDrawCmd>,
    ) {
        let fy = self.inner_h - FOOTER_H + 8.0;
        cmds.extend([
            OverlayDrawCmd::RoundedPill {
                x: 12.0 * s,
                y: fy * s,
                w: (STACK_W - 24.0) * s,
                h: 28.0 * s,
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
                border: [1.0, 1.0, 1.0, 0.18 * alpha],
            },
            OverlayDrawCmd::Text {
                text: i18n.text("stack-open-folder"),
                x: 12.0 * s,
                y: fy * s,
                w: (STACK_W - 24.0) * s,
                h: 28.0 * s,
                color: fg,
                size_px: 11.6 * s,
                bold: true,
                align: OverlayTextAlign::Center,
            },
        ]);
    }
}

fn hit_stack_row(lx: f32, ly: f32, count: usize) -> Option<usize> {
    if !(10.0..=STACK_W - 10.0).contains(&lx) || ly < HEADER_H {
        return None;
    }
    let idx = ((ly - HEADER_H) / ROW_H) as usize;
    (idx < count).then_some(idx)
}

fn compute_stack_bounds(
    mon: PhysicalRect,
    anchor_x: i32,
    pos: DockPosition,
    scale: f32,
    inner_h: f32,
) -> PhysicalRect {
    let w_px = (STACK_W * scale).round() as i32;
    let h_px = (inner_h * scale).round() as i32;
    let pad_px = (FLOATING_SHADOW_PAD * scale).round() as i32;
    let inner_left =
        (anchor_x - w_px / 2).clamp(mon.left + 12, (mon.right - w_px - 12).max(mon.left + 12));
    let inner_top = match pos {
        DockPosition::Top => mon.top + (104.0 * scale).round() as i32,
        _ => (mon.bottom - h_px - (94.0 * scale).round() as i32).max(mon.top + 36),
    };
    PhysicalRect {
        left: inner_left - pad_px,
        top: inner_top - pad_px,
        right: inner_left + w_px + pad_px,
        bottom: inner_top + h_px + pad_px,
    }
}
