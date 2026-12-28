use config::ThemeConfig;
use core_types::{DockPosition, LayoutMode, MaterialKind, MonitorInfo, PhysicalRect, WindowId};
use physics::{Spring, SpringParams};
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::{DCompSurface, OverlayDrawCmd, OverlayTextAlign};
use std::sync::mpsc::Receiver;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::control_center_anim::{new_bloom_spring, step_popup_bloom};
use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{
    FLOATING_SHADOW_PAD, GlassPanelParams, offset_overlay_cmds, render_glass_panel,
};
use crate::state::VelorAppState;

#[derive(Debug, Clone)]
pub enum PopupAction {
    LaunchOrNew(usize),
    ActivateWindow(WindowId),
    TogglePin(usize),
    OpenLocation(usize),
    OpenPath(String),
    CloseWindow(usize),
    OpenRecycleBin,
    EmptyRecycleBin,
    OpenSettings,
    ToggleFullMacos,
    OpenStart,
    OpenExplorer,
    OpenTerminal,
    OpenTaskManager,
    OpenWindowsSettings,
    ShowDesktop,
    SetTheme(String),
    CycleTheme,
    SetPosition(DockPosition),
    SetLayout(LayoutMode),
    ToggleDesktopIcons,
    ToggleWindowPreviews,
    ToggleTopBarTransparent,
    ToggleTray,
    ExitApp,
}

#[derive(Debug, Clone)]
pub enum PopupItem {
    Action {
        action: PopupAction,
        label: String,
        shortcut: &'static str,
        checked: bool,
    },
    Separator,
}

struct RowRect {
    y: f32,
    h: f32,
    action: Option<PopupAction>,
}

pub struct GlassPopupMenu {
    host: HostWindow,
    ev_rx: Receiver<HostWindowEvent>,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    items: Vec<PopupItem>,
    rows: Vec<RowRect>,
    bounds: PhysicalRect,
    inner_w_dip: f32,
    scale: f32,
    hovered_row: Option<usize>,
    hover_y: Spring,
    hover_h: Spring,
    hover_alpha: Spring,
    hover_init: bool,
    open_spring: Spring,
    closing: bool,
    needs_redraw: bool,
}

impl GlassPopupMenu {
    pub fn open(
        mon: &MonitorInfo,
        screen_x: i32,
        screen_y: i32,
        items: Vec<PopupItem>,
        _theme: &ThemeConfig,
        guard: &mut VelorAppState,
        rctx: &RenderContext,
    ) -> Result<Self, String> {
        let scale = mon.scale_factor().factor();
        let (w_dip, h_dip, rows) = measure_popup_rows(&items, scale, rctx.overlay.as_ref());
        let w_px = (w_dip * scale).round() as i32;
        let h_px = (h_dip * scale).round() as i32;
        let pad_px = (FLOATING_SHADOW_PAD * scale).round() as i32;
        let inner_left = screen_x.clamp(mon.bounds.left + 8, (mon.bounds.right - w_px - 8).max(8));
        let inner_top = if screen_y + h_px + 8 <= mon.bounds.bottom {
            screen_y
        } else {
            (screen_y - h_px).max(mon.bounds.top + 8)
        };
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
        if let Some(ref mut cap) = capture
            && !rctx.use_capture
        {
            capture_static_roi(bounds, mon.bounds, cap, &rctx.gpu, guard);
        }
        host.show_activated();
        let open_spring = new_bloom_spring();
        Ok(Self {
            host,
            ev_rx,
            dcomp,
            capture,
            items,
            rows,
            bounds,
            inner_w_dip: w_dip,
            scale,
            hovered_row: None,
            hover_y: Spring::new(0.0),
            hover_h: Spring::new(28.0),
            hover_alpha: Spring::new(0.0),
            hover_init: false,
            open_spring,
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
        theme: &ThemeConfig,
        guard: &VelorAppState,
        rctx: &mut RenderContext,
    ) -> (Option<PopupAction>, bool) {
        let mut chosen = None;
        while let Ok(ev) = self.ev_rx.try_recv() {
            match ev {
                HostWindowEvent::CursorMoved(px, py) => {
                    let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let next = if (0.0..=self.inner_w_dip).contains(&lx) {
                        self.rows
                            .iter()
                            .position(|r| r.action.is_some() && ly >= r.y && ly < r.y + r.h)
                    } else {
                        None
                    };
                    if next != self.hovered_row {
                        self.hovered_row = next;
                        self.set_hover_target(next);
                        self.needs_redraw = true;
                    }
                }
                HostWindowEvent::CursorLeft => {
                    if self.hovered_row.take().is_some() {
                        self.set_hover_target(None);
                        self.needs_redraw = true;
                    }
                }
                HostWindowEvent::LeftClick(px, py) => {
                    let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    if (0.0..=self.inner_w_dip).contains(&lx)
                        && let Some(row) = self
                            .rows
                            .iter()
                            .find(|r| r.action.is_some() && ly >= r.y && ly < r.y + r.h)
                    {
                        chosen = row.action.clone();
                    }
                    self.closing = true;
                    self.needs_redraw = true;
                }
                HostWindowEvent::FocusLost | HostWindowEvent::Closed => {
                    self.closing = true;
                    self.needs_redraw = true;
                }
                _ => {}
            }
        }
        let mut active = step_popup_bloom(
            &mut self.open_spring,
            self.closing,
            dt,
            guard.config.animation_preset,
        );
        active |= self.step_hover_spring(dt);

        if self.closing && self.open_spring.value <= 0.025 {
            self.host.hide();
            return (chosen, true);
        }
        if rctx.use_capture
            && let Some(ref mut cap) = self.capture
            && cap.try_acquire_roi(&rctx.gpu.device, &rctx.gpu.context, self.bounds)
        {
            active = true;
        }
        if self.needs_redraw || active {
            self.needs_redraw = false;
            self.render(time_sec, theme, guard, rctx);
        }
        (chosen, false)
    }

    fn set_hover_target(&mut self, next: Option<usize>) {
        if let Some(idx) = next
            && let Some(r) = self.rows.get(idx)
        {
            if !self.hover_init || self.hover_alpha.value < 0.04 {
                self.hover_y = Spring::new(r.y);
                self.hover_h = Spring::new(r.h);
                self.hover_init = true;
            } else {
                self.hover_y.set_target(r.y);
                self.hover_h.set_target(r.h);
            }
            self.hover_alpha.set_target(1.0);
        } else {
            self.hover_alpha.set_target(0.0);
        }
    }

    fn step_hover_spring(&mut self, dt: f32) -> bool {
        let glide = SpringParams {
            stiffness: 380.0,
            damping: 30.0,
        };
        let mut active = self.hover_alpha.step(dt, glide);
        if self.hover_init {
            active |= self.hover_y.step(dt, glide);
            active |= self.hover_h.step(dt, glide);
            if self.hover_alpha.value < 0.02 && self.hover_alpha.target < 0.01 {
                self.hover_init = false;
            }
        }
        active
    }

    fn render(
        &self,
        time_sec: f32,
        theme: &ThemeConfig,
        guard: &VelorAppState,
        rctx: &mut RenderContext,
    ) {
        let alpha = self.open_spring.value.clamp(0.0, 1.0);
        let dark = theme.tint_color[0] < 0.45;
        let tint = if dark {
            [0.09, 0.11, 0.16, 0.84]
        } else {
            [0.94, 0.96, 0.99, 0.88]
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
                corner_radius_dip: 12.0,
                squircle_power: 2.8,
                refraction_ior: 1.06,
                chromatic_aberration: 0.0,
                specular_strength: 0.25,
                tint_color: tint,
                rim_color: [1.0, 1.0, 1.0, 0.26],
                size_k: 0.90 + 0.10 * alpha,
                alpha,
                time_sec,
            },
            rctx,
        );
        self.draw_items_overlay(alpha, theme, rctx);
        let _ = self.dcomp.present_immediate();
    }

    fn draw_items_overlay(&self, alpha: f32, theme: &ThemeConfig, rctx: &RenderContext) {
        let Some(ref overlay) = rctx.overlay else {
            return;
        };
        let Ok(surface) = self.dcomp.backbuffer_surface() else {
            return;
        };
        let s = self.scale;
        let inner_w_px = self.inner_w_dip * s;
        let dark = theme.tint_color[0] < 0.45;
        let text_col = if dark {
            [0.96, 0.97, 1.0, alpha]
        } else {
            [0.08, 0.10, 0.14, alpha]
        };
        let hint_col = [text_col[0], text_col[1], text_col[2], 0.48 * alpha];
        let mut cmds = Vec::with_capacity(self.items.len() * 3 + 1);
        let ha = self.hover_alpha.value.clamp(0.0, 1.0);
        if self.hover_init && ha > 0.03 {
            let ac = theme.accent_color;
            cmds.push(OverlayDrawCmd::RoundedPill {
                x: 6.0 * s,
                y: (self.hover_y.value + 1.0) * s,
                w: inner_w_px - 12.0 * s,
                h: (self.hover_h.value - 2.0) * s,
                radius: 7.0 * s,
                fill: [ac[0], ac[1], ac[2], 0.82 * ha * alpha],
                border: [1.0, 1.0, 1.0, 0.22 * ha * alpha],
            });
        }
        for (idx, (item, row)) in self.items.iter().zip(self.rows.iter()).enumerate() {
            let is_hov = self.hovered_row == Some(idx) && ha > 0.35;
            let row_fg = if is_hov && !dark {
                [0.98, 0.99, 1.0, alpha]
            } else {
                text_col
            };
            let row_hint = if is_hov && !dark {
                [0.98, 0.99, 1.0, 0.72 * alpha]
            } else {
                hint_col
            };
            push_popup_row(
                item,
                row.y * s,
                row.h * s,
                inner_w_px,
                s,
                alpha,
                row_fg,
                row_hint,
                &mut cmds,
            );
        }
        let pad_px = FLOATING_SHADOW_PAD * s;
        let slide_y = -(1.0 - alpha) * 8.0 * s;
        offset_overlay_cmds(&mut cmds, pad_px, pad_px + slide_y);
        overlay.draw_on_surface(&surface, &cmds);
    }
}

fn measure_popup_rows(
    items: &[PopupItem],
    scale: f32,
    overlay: Option<&render_engine::D2DOverlayRenderer>,
) -> (f32, f32, Vec<RowRect>) {
    let max_w = items
        .iter()
        .filter_map(|i| match i {
            PopupItem::Action {
                label, shortcut, ..
            } => {
                let lbl_w = overlay
                    .and_then(|ov| ov.measure_text_width(label, 13.0 * scale, false))
                    .map(|px| px / scale)
                    .unwrap_or_else(|| label.chars().count() as f32 * 7.6);
                let sc_w = if shortcut.is_empty() { 0.0 } else { 62.0 };
                Some(lbl_w + sc_w + 52.0)
            }
            PopupItem::Separator => None,
        })
        .fold(0.0_f32, f32::max);
    let w_dip = max_w.clamp(240.0, 380.0);
    let mut h_dip = 14.0_f32;
    let mut rows = Vec::with_capacity(items.len());
    let mut cur_y = 7.0_f32;
    for item in items {
        match item {
            PopupItem::Separator => {
                rows.push(RowRect {
                    y: cur_y,
                    h: 9.0,
                    action: None,
                });
                cur_y += 9.0;
                h_dip += 9.0;
            }
            PopupItem::Action { action, .. } => {
                rows.push(RowRect {
                    y: cur_y,
                    h: 28.0,
                    action: Some(action.clone()),
                });
                cur_y += 28.0;
                h_dip += 28.0;
            }
        }
    }
    (w_dip, h_dip, rows)
}

#[allow(clippy::too_many_arguments)]
fn push_popup_row(
    item: &PopupItem,
    y: f32,
    h: f32,
    sw: f32,
    s: f32,
    alpha: f32,
    text_col: [f32; 4],
    hint_col: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    match item {
        PopupItem::Separator => cmds.push(OverlayDrawCmd::Line {
            x1: 12.0 * s,
            y1: y + h * 0.5,
            x2: sw - 12.0 * s,
            y2: y + h * 0.5,
            width: 1.0,
            color: [1.0, 1.0, 1.0, 0.14 * alpha],
        }),
        PopupItem::Action {
            label,
            shortcut,
            checked,
            ..
        } => {
            if *checked {
                cmds.push(OverlayDrawCmd::Text {
                    text: "✓".to_owned(),
                    x: 10.0 * s,
                    y,
                    w: 18.0 * s,
                    h,
                    color: text_col,
                    size_px: 12.5 * s,
                    bold: true,
                    align: OverlayTextAlign::Center,
                });
            }
            let hint_w = if shortcut.is_empty() { 0.0 } else { 58.0 * s };
            cmds.push(OverlayDrawCmd::Text {
                text: label.clone(),
                x: 28.0 * s,
                y,
                w: sw - 38.0 * s - hint_w,
                h,
                color: text_col,
                size_px: 13.0 * s,
                bold: false,
                align: OverlayTextAlign::Left,
            });
            if !shortcut.is_empty() {
                cmds.push(OverlayDrawCmd::Text {
                    text: (*shortcut).to_owned(),
                    x: sw - 14.0 * s - hint_w,
                    y,
                    w: hint_w,
                    h,
                    color: hint_col,
                    size_px: 11.5 * s,
                    bold: false,
                    align: OverlayTextAlign::Right,
                });
            }
        }
    }
}
