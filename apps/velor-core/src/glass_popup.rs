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

#[path = "glass_popup/rows.rs"]
mod rows;
use rows::{RowRect, measure_popup_rows, push_popup_row};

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
        let inner_left = screen_x.clamp(
            mon.bounds.left + 8,
            (mon.bounds.right - w_px - 8).max(mon.bounds.left + 8),
        );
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
                HostWindowEvent::KeyDown(27)
                | HostWindowEvent::FocusLost
                | HostWindowEvent::Closed => {
                    self.closing = true;
                    self.needs_redraw = true;
                }
                HostWindowEvent::KeyDown(38 | 40) => {
                    self.move_focus(matches!(ev, HostWindowEvent::KeyDown(40)));
                }
                HostWindowEvent::KeyDown(13) => {
                    if let Some(idx) = self.hovered_row
                        && let Some(row) = self.rows.get(idx)
                        && row.action.is_some()
                    {
                        chosen = row.action.clone();
                        self.closing = true;
                        self.needs_redraw = true;
                    }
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
        if rctx.refresh_backdrop(&self.host, &mut self.capture, self.bounds, guard) {
            active = true;
        }
        if self.needs_redraw || active {
            self.needs_redraw = false;
            self.render(time_sec, theme, guard, rctx);
        }
        (chosen, false)
    }

    fn move_focus(&mut self, down: bool) {
        let actionable: Vec<usize> = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| r.action.as_ref().map(|_| i))
            .collect();
        if actionable.is_empty() {
            return;
        }
        let pos = self
            .hovered_row
            .and_then(|cur| actionable.iter().position(|&i| i == cur));
        let next_pos = match (pos, down) {
            (None, true) => 0,
            (None, false) => actionable.len() - 1,
            (Some(i), true) => (i + 1) % actionable.len(),
            (Some(i), false) => (i + actionable.len() - 1) % actionable.len(),
        };
        let next = Some(actionable[next_pos]);
        self.hovered_row = next;
        self.set_hover_target(next);
        self.needs_redraw = true;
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
        let dark = crate::control_center_anim::is_dark_tint(theme.tint_color);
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
        let dark = crate::control_center_anim::is_dark_tint(theme.tint_color);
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
        let ac = theme.accent_color;
        let accent_light = 0.2126 * ac[0] + 0.7152 * ac[1] + 0.0722 * ac[2] > 0.60;
        for (idx, (item, row)) in self.items.iter().zip(self.rows.iter()).enumerate() {
            let is_hov = self.hovered_row == Some(idx) && ha > 0.35;
            let row_fg = if is_hov && accent_light {
                [0.06, 0.08, 0.12, alpha]
            } else if is_hov {
                [0.98, 0.99, 1.0, alpha]
            } else {
                text_col
            };
            let row_hint = if is_hov && accent_light {
                [0.06, 0.08, 0.12, 0.72 * alpha]
            } else if is_hov {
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
