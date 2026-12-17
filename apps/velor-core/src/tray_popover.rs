use config::ThemeConfig;
use core_types::{MaterialKind, MonitorInfo, PhysicalRect};
use i18n::I18nService;
use physics::Spring;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::materials::IconDrawItem;
use render_engine::{DCompSurface, OverlayDrawCmd, OverlayTextAlign};
use std::sync::mpsc::Receiver;
use std::time::Instant;
use tray_widgets::system_tray_bridge::{SystemTrayBridge, TrayClickKind, TrayIconEntry};
use win_platform::window_host::{HostWindow, HostWindowEvent};
use win_platform::window_tracker::cursor_screen_pos;

use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{
    FLOATING_SHADOW_PAD, GlassPanelParams, offset_overlay_cmds, render_glass_panel_with_icons,
};
use crate::state::VelorAppState;

const POP_W: f32 = 316.0;
const COLS: usize = 5;
const CELL_PITCH: f32 = 58.0;
const TILE_SZ: f32 = 50.0;
const ICON_SZ: f32 = 30.0;
const GRID_X0: f32 = 16.0;
const GRID_Y0: f32 = 46.0;

pub struct TrayPopover {
    host: HostWindow,
    ev_rx: Receiver<HostWindowEvent>,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    bounds: PhysicalRect,
    anchor_x: i32,
    mon_bounds: PhysicalRect,
    scale: f32,
    inner_h: f32,
    entries: Vec<TrayIconEntry>,
    hovered_idx: Option<usize>,
    refresh_hovered: bool,
    open_spring: Spring,
    closing: bool,
    last_refresh: Instant,
}

impl TrayPopover {
    pub fn open(
        mon: &MonitorInfo,
        anchor_screen_x: i32,
        bridge: &SystemTrayBridge,
        guard: &mut VelorAppState,
        rctx: &RenderContext,
    ) -> Result<Self, String> {
        bridge.request_rescan();
        let entries = bridge.snapshot();
        let scale = mon.scale_factor().factor();
        let rows = entries.len().div_ceil(COLS).clamp(1, 5);
        let inner_h = GRID_Y0 + rows as f32 * CELL_PITCH + 38.0;
        let bounds = compute_popover_bounds(mon.bounds, anchor_screen_x, scale, inner_h);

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
            capture_static_roi(bounds, cap, &rctx.gpu, guard);
        }
        host.show_activated();
        let mut open_spring = Spring::new(0.80);
        open_spring.set_target(1.0);
        Ok(Self {
            host,
            ev_rx,
            dcomp,
            capture,
            bounds,
            anchor_x: anchor_screen_x,
            mon_bounds: mon.bounds,
            scale,
            inner_h,
            entries,
            hovered_idx: None,
            refresh_hovered: false,
            open_spring,
            closing: false,
            last_refresh: Instant::now(),
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_and_render(
        &mut self,
        dt: f32,
        time_sec: f32,
        i18n: &I18nService,
        bridge: &SystemTrayBridge,
        guard: &VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) -> bool {
        if self.last_refresh.elapsed().as_millis() >= 250 {
            self.last_refresh = Instant::now();
            self.sync_entries(bridge, rctx);
        }
        self.process_events(bridge, rctx);

        let target = if self.closing { 0.0 } else { 1.0 };
        self.open_spring.set_target(target);
        self.open_spring
            .step(dt, guard.config.animation_preset.tuning().into());
        if self.closing && self.open_spring.value <= 0.14 {
            self.host.hide();
            return true;
        }
        if rctx.use_capture
            && let Some(ref mut cap) = self.capture
        {
            let _ = cap.try_acquire_roi(&rctx.gpu.device, &rctx.gpu.context, self.bounds);
        }
        self.render(time_sec, i18n, guard, theme, rctx);
        false
    }

    fn sync_entries(&mut self, bridge: &SystemTrayBridge, rctx: &mut RenderContext) {
        self.entries = bridge.snapshot();
        let rows = self.entries.len().div_ceil(COLS).clamp(1, 5);
        let next_h = GRID_Y0 + rows as f32 * CELL_PITCH + 38.0;
        if (next_h - self.inner_h).abs() > 1.0 {
            self.inner_h = next_h;
            self.bounds =
                compute_popover_bounds(self.mon_bounds, self.anchor_x, self.scale, next_h);
            self.host.set_bounds(self.bounds);
            let w = self.bounds.width().max(1) as u32;
            let h = self.bounds.height().max(1) as u32;
            let _ = self.dcomp.resize(&rctx.gpu.device, w, h);
            if let Some(ref mut cap) = self.capture {
                let _ = cap.resize(&rctx.gpu.device, w, h);
            }
        }
    }

    fn process_events(&mut self, bridge: &SystemTrayBridge, rctx: &mut RenderContext) {
        while let Ok(ev) = self.ev_rx.try_recv() {
            match ev {
                HostWindowEvent::CursorMoved(px, py) => {
                    let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    self.refresh_hovered =
                        (POP_W - 42.0..=POP_W - 10.0).contains(&lx) && (10.0..=36.0).contains(&ly);
                    self.hovered_idx = self.hit_test_tile(lx, ly);
                }
                HostWindowEvent::CursorLeft => {
                    self.hovered_idx = None;
                    self.refresh_hovered = false;
                }
                HostWindowEvent::LeftClick(px, py) => self.on_click(
                    px as f32 / self.scale - FLOATING_SHADOW_PAD,
                    py as f32 / self.scale - FLOATING_SHADOW_PAD,
                    TrayClickKind::LeftClick,
                    None,
                    bridge,
                    rctx,
                ),
                HostWindowEvent::MiddleClick(px, py) => self.on_click(
                    px as f32 / self.scale - FLOATING_SHADOW_PAD,
                    py as f32 / self.scale - FLOATING_SHADOW_PAD,
                    TrayClickKind::DoubleClick,
                    None,
                    bridge,
                    rctx,
                ),
                HostWindowEvent::RightClick {
                    local_x,
                    local_y,
                    screen_x,
                    screen_y,
                } => self.on_click(
                    local_x as f32 / self.scale - FLOATING_SHADOW_PAD,
                    local_y as f32 / self.scale - FLOATING_SHADOW_PAD,
                    TrayClickKind::RightClick,
                    Some((screen_x, screen_y)),
                    bridge,
                    rctx,
                ),
                HostWindowEvent::FocusLost | HostWindowEvent::Closed => self.closing = true,
                _ => {}
            }
        }
    }

    fn on_click(
        &mut self,
        lx: f32,
        ly: f32,
        kind: TrayClickKind,
        screen_pos: Option<(i32, i32)>,
        bridge: &SystemTrayBridge,
        rctx: &mut RenderContext,
    ) {
        if kind == TrayClickKind::LeftClick
            && (POP_W - 42.0..=POP_W - 10.0).contains(&lx)
            && (10.0..=36.0).contains(&ly)
        {
            bridge.request_rescan();
            self.sync_entries(bridge, rctx);
            return;
        }
        if let Some(idx) = self.hit_test_tile(lx, ly)
            && let Some(entry) = self.entries.get(idx)
        {
            let (sx, sy) = screen_pos
                .or_else(cursor_screen_pos)
                .unwrap_or((self.anchor_x, self.mon_bounds.top + 40));
            self.host.hide();
            self.closing = true;
            SystemTrayBridge::send_click(entry, kind, sx, sy);
        }
    }

    fn hit_test_tile(&self, lx: f32, ly: f32) -> Option<usize> {
        let count = self.entries.len().min(COLS * 5);
        for idx in 0..count {
            let (tx, ty) = tile_origin(idx);
            if lx >= tx && lx <= tx + TILE_SZ && ly >= ty && ly <= ty + TILE_SZ {
                return Some(idx);
            }
        }
        None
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
        let dark = theme.tint_color[0] < 0.45;
        let tint = if dark {
            [0.09, 0.11, 0.16, 0.78]
        } else {
            [0.94, 0.96, 0.99, 0.86]
        };
        let keys = upload_tray_icons(&self.entries, rctx);
        let s = self.scale;
        let pad_px = FLOATING_SHADOW_PAD * s;
        let icons: Vec<IconDrawItem<'_>> = keys
            .iter()
            .enumerate()
            .filter_map(|(idx, key)| {
                let srv = rctx.icon_cache.get(key)?;
                let (tx, ty) = tile_origin(idx);
                let off = (TILE_SZ - ICON_SZ) * 0.5;
                Some(IconDrawItem {
                    rect_pos: [pad_px + (tx + off) * s, pad_px + (ty + off) * s],
                    rect_size: [ICON_SZ * s, ICON_SZ * s],
                    highlight: if self.hovered_idx == Some(idx) {
                        0.45
                    } else {
                        0.0
                    },
                    opacity: alpha,
                    srv,
                })
            })
            .collect();

        render_glass_panel_with_icons(
            GlassPanelParams {
                dcomp: &self.dcomp,
                capture: self.capture.as_ref(),
                theme,
                material_override: Some(MaterialKind::FrostedGlass),
                background_luma: guard.background_luma,
                scale: s,
                shadow_pad_dip: FLOATING_SHADOW_PAD,
                corner_radius_dip: 16.0,
                squircle_power: 3.0,
                refraction_ior: 1.06,
                chromatic_aberration: 0.0,
                specular_strength: 0.24,
                tint_color: tint,
                rim_color: [1.0, 1.0, 1.0, 0.26],
                size_k: 0.90 + 0.10 * alpha,
                alpha,
                time_sec,
            },
            &icons,
            &rctx.gpu,
            &mut rctx.render_engine,
        );
        self.draw_overlay(alpha, i18n, theme, rctx);
        let _ = self.dcomp.present();
    }

    fn draw_overlay(
        &self,
        alpha: f32,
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
        let dark = theme.tint_color[0] < 0.45;
        let fg = if dark {
            [0.96, 0.98, 1.0, alpha]
        } else {
            [0.08, 0.10, 0.14, alpha]
        };
        let sub = [fg[0], fg[1], fg[2], 0.62 * alpha];
        let mut cmds = build_chrome_cmds(self, s, alpha, fg, sub, theme.accent_color, i18n);
        offset_overlay_cmds(&mut cmds, FLOATING_SHADOW_PAD * s, FLOATING_SHADOW_PAD * s);
        overlay.draw_on_surface(&surface, &cmds);
    }
}

fn tile_origin(idx: usize) -> (f32, f32) {
    let col = (idx % COLS) as f32;
    let row = (idx / COLS) as f32;
    (GRID_X0 + col * CELL_PITCH, GRID_Y0 + row * CELL_PITCH)
}

fn compute_popover_bounds(
    mon: PhysicalRect,
    anchor_x: i32,
    scale: f32,
    inner_h: f32,
) -> PhysicalRect {
    let w_px = (POP_W * scale).round() as i32;
    let h_px = (inner_h * scale).round() as i32;
    let pad_px = (FLOATING_SHADOW_PAD * scale).round() as i32;
    let inner_left =
        (anchor_x - w_px / 2).clamp(mon.left + 8, (mon.right - w_px - 8).max(mon.left + 8));
    let inner_top = mon.top + (38.0 * scale).round() as i32;
    PhysicalRect {
        left: inner_left - pad_px,
        top: inner_top - pad_px,
        right: inner_left + w_px + pad_px,
        bottom: inner_top + h_px + pad_px,
    }
}

fn upload_tray_icons(entries: &[TrayIconEntry], rctx: &mut RenderContext) -> Vec<String> {
    entries
        .iter()
        .take(COLS * 5)
        .map(|entry| {
            let key = format!("tray:{}:r{}", entry.key, entry.icon_revision);
            if rctx.icon_cache.get(&key).is_none()
                && let Some((w, h, ref rgba)) = entry.icon_rgba
            {
                let _ = rctx
                    .icon_cache
                    .get_or_upload(&rctx.gpu.device, &key, w, h, rgba);
            }
            key
        })
        .collect()
}

fn build_chrome_cmds(
    pop: &TrayPopover,
    s: f32,
    alpha: f32,
    fg: [f32; 4],
    sub: [f32; 4],
    accent: [f32; 4],
    i18n: &I18nService,
) -> Vec<OverlayDrawCmd> {
    let title = format!("{}  ({})", i18n.text("tray-title"), pop.entries.len());
    let mut cmds = vec![
        OverlayDrawCmd::Text {
            text: title,
            x: 16.0 * s,
            y: 12.0 * s,
            w: 230.0 * s,
            h: 24.0 * s,
            color: fg,
            size_px: 13.8 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::RoundedPill {
            x: (POP_W - 40.0) * s,
            y: 12.0 * s,
            w: 24.0 * s,
            h: 24.0 * s,
            radius: 7.0 * s,
            fill: [
                1.0,
                1.0,
                1.0,
                if pop.refresh_hovered { 0.22 } else { 0.10 } * alpha,
            ],
            border: [1.0, 1.0, 1.0, 0.16 * alpha],
        },
        OverlayDrawCmd::Text {
            text: "↻".to_owned(),
            x: (POP_W - 40.0) * s,
            y: 11.0 * s,
            w: 24.0 * s,
            h: 24.0 * s,
            color: fg,
            size_px: 13.5 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        },
    ];

    for idx in 0..pop.entries.len().min(COLS * 5) {
        let (tx, ty) = tile_origin(idx);
        let hovered = pop.hovered_idx == Some(idx);
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: tx * s,
            y: ty * s,
            w: TILE_SZ * s,
            h: TILE_SZ * s,
            radius: 12.0 * s,
            fill: [1.0, 1.0, 1.0, if hovered { 0.18 } else { 0.06 } * alpha],
            border: if hovered {
                [accent[0], accent[1], accent[2], 0.72 * alpha]
            } else {
                [1.0, 1.0, 1.0, 0.10 * alpha]
            },
        });
    }

    let footer = tray_footer_label(pop, i18n);
    cmds.push(OverlayDrawCmd::Text {
        text: footer,
        x: 16.0 * s,
        y: (pop.inner_h - 32.0) * s,
        w: (POP_W - 32.0) * s,
        h: 22.0 * s,
        color: sub,
        size_px: 11.4 * s,
        bold: false,
        align: OverlayTextAlign::Left,
    });
    cmds
}

fn tray_footer_label(pop: &TrayPopover, i18n: &I18nService) -> String {
    if pop.entries.is_empty() {
        return i18n.text("tray-empty");
    }
    if let Some(entry) = pop.hovered_idx.and_then(|i| pop.entries.get(i)) {
        if !entry.tooltip.is_empty() {
            return entry.tooltip.clone();
        }
        if !entry.process_name.is_empty() {
            return entry.process_name.clone();
        }
    }
    i18n.text("tray-hint")
}
