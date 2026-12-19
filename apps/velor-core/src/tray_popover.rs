use config::ThemeConfig;
use core_types::{MaterialKind, MonitorInfo, PhysicalRect};
use i18n::I18nService;
use physics::{Spring, SpringParams};
use render_engine::DCompSurface;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::icon_atlas::IconGpuCache;
use render_engine::materials::IconDrawItem;
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::time::Instant;
use tray_widgets::system_tray_bridge::{SystemTrayBridge, TrayClickKind, TrayIconEntry};
use win_platform::window_host::{HostWindow, HostWindowEvent};
use win_platform::window_tracker::cursor_screen_pos;

use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{
    FLOATING_SHADOW_PAD, GlassPanelParams, TrayChromeParams, build_tray_chrome_cmds,
    offset_overlay_cmds, render_glass_panel_with_icons, upload_tray_icons_local,
};
use crate::state::VelorAppState;

const POP_W: f32 = 212.0;
const COLS: usize = 5;
const CELL_PITCH: f32 = 36.0;
const TILE_SZ: f32 = 32.0;
const ICON_SZ: f32 = 18.0;
const GRID_X0: f32 = 16.0;
const GRID_Y0: f32 = 36.0;

pub struct TrayPopover {
    host: HostWindow,
    ev_rx: Receiver<HostWindowEvent>,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    tray_icons: IconGpuCache,
    uploaded_revs: HashMap<String, u64>,
    bounds: PhysicalRect,
    anchor_x: i32,
    mon_bounds: PhysicalRect,
    scale: f32,
    inner_h: f32,
    entries: Vec<TrayIconEntry>,
    hovered_idx: Option<usize>,
    hover_xy: (Spring, Spring),
    hover_alpha: Spring,
    hover_init: bool,
    refresh_hovered: bool,
    last_left_click: Option<(usize, Instant)>,
    open_spring: Spring,
    closing: bool,
    needs_redraw: bool,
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
        let inner_h = GRID_Y0 + rows as f32 * CELL_PITCH + 28.0;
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
            capture_static_roi(bounds, mon.bounds, cap, &rctx.gpu, guard);
        }
        host.show_activated();
        let mut open_spring = Spring::new(0.80);
        open_spring.set_target(1.0);
        Ok(Self {
            host,
            ev_rx,
            dcomp,
            capture,
            tray_icons: IconGpuCache::new(64),
            uploaded_revs: HashMap::new(),
            bounds,
            anchor_x: anchor_screen_x,
            mon_bounds: mon.bounds,
            scale,
            inner_h,
            entries,
            hovered_idx: None,
            hover_xy: (Spring::new(0.0), Spring::new(0.0)),
            hover_alpha: Spring::new(0.0),
            hover_init: false,
            refresh_hovered: false,
            last_left_click: None,
            open_spring,
            closing: false,
            needs_redraw: true,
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
        let mut active = self
            .open_spring
            .step(dt, guard.config.animation_preset.tuning().into());
        let glide = SpringParams {
            stiffness: 360.0,
            damping: 29.0,
        };
        active |= self.hover_alpha.step(dt, glide);
        if self.hover_init {
            active |= self.hover_xy.0.step(dt, glide) | self.hover_xy.1.step(dt, glide);
            if self.hover_alpha.value < 0.02 && self.hover_alpha.target < 0.01 {
                self.hover_init = false;
            }
        }
        if self.closing && self.open_spring.value <= 0.14 {
            self.host.hide();
            return true;
        }
        if rctx.use_capture
            && let Some(ref mut cap) = self.capture
            && cap.try_acquire_roi(&rctx.gpu.device, &rctx.gpu.context, self.bounds)
        {
            active = true;
        }
        if self.needs_redraw || active {
            self.needs_redraw = false;
            self.render(time_sec, i18n, guard, theme, rctx);
        }
        false
    }

    fn sync_entries(&mut self, bridge: &SystemTrayBridge, rctx: &mut RenderContext) {
        let next = bridge.snapshot();
        let changed = next.len() != self.entries.len()
            || next.iter().zip(self.entries.iter()).any(|(a, b)| {
                a.key != b.key || a.icon_revision != b.icon_revision || a.tooltip != b.tooltip
            });
        if !changed {
            return;
        }
        self.entries = next;
        self.needs_redraw = true;
        let rows = self.entries.len().div_ceil(COLS).clamp(1, 5);
        let next_h = GRID_Y0 + rows as f32 * CELL_PITCH + 28.0;
        if (next_h - self.inner_h).abs() > 1.0 {
            self.inner_h = next_h;
            self.bounds =
                compute_popover_bounds(self.mon_bounds, self.anchor_x, self.scale, next_h);
            self.host.set_bounds(self.bounds);
            let (w, h) = (
                self.bounds.width().max(1) as u32,
                self.bounds.height().max(1) as u32,
            );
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
                    let ref_h =
                        (POP_W - 32.0..=POP_W - 10.0).contains(&lx) && (8.0..=29.0).contains(&ly);
                    let next_i = self.hit_test_tile(lx, ly);
                    if ref_h != self.refresh_hovered || next_i != self.hovered_idx {
                        self.refresh_hovered = ref_h;
                        self.hovered_idx = next_i;
                        self.set_hover_target(next_i);
                        self.needs_redraw = true;
                    }
                }
                HostWindowEvent::CursorLeft => {
                    if self.hovered_idx.take().is_some()
                        || std::mem::take(&mut self.refresh_hovered)
                    {
                        self.set_hover_target(None);
                        self.needs_redraw = true;
                    }
                }
                HostWindowEvent::LeftClick(px, py) => self.dispatch_click(
                    px as f32 / self.scale - FLOATING_SHADOW_PAD,
                    py as f32 / self.scale - FLOATING_SHADOW_PAD,
                    TrayClickKind::LeftClick,
                    None,
                    bridge,
                    rctx,
                ),
                HostWindowEvent::MiddleClick(px, py) => self.dispatch_click(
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
                } => self.dispatch_click(
                    local_x as f32 / self.scale - FLOATING_SHADOW_PAD,
                    local_y as f32 / self.scale - FLOATING_SHADOW_PAD,
                    TrayClickKind::RightClick,
                    Some((screen_x, screen_y)),
                    bridge,
                    rctx,
                ),
                HostWindowEvent::FocusLost | HostWindowEvent::Closed => {
                    self.closing = true;
                    self.needs_redraw = true;
                }
                _ => {}
            }
        }
    }

    fn set_hover_target(&mut self, next: Option<usize>) {
        if let Some(idx) = next {
            let (tx, ty) = tile_origin(idx);
            if !self.hover_init || self.hover_alpha.value < 0.04 {
                self.hover_xy = (Spring::new(tx), Spring::new(ty));
                self.hover_init = true;
            } else {
                self.hover_xy.0.set_target(tx);
                self.hover_xy.1.set_target(ty);
            }
            self.hover_alpha.set_target(1.0);
        } else {
            self.hover_alpha.set_target(0.0);
        }
    }

    fn dispatch_click(
        &mut self,
        lx: f32,
        ly: f32,
        kind: TrayClickKind,
        screen_pos: Option<(i32, i32)>,
        bridge: &SystemTrayBridge,
        rctx: &mut RenderContext,
    ) {
        if kind == TrayClickKind::LeftClick
            && (POP_W - 32.0..=POP_W - 10.0).contains(&lx)
            && (8.0..=29.0).contains(&ly)
        {
            bridge.request_rescan();
            self.sync_entries(bridge, rctx);
            return;
        }
        let Some(idx) = self.hit_test_tile(lx, ly) else {
            return;
        };
        let Some(entry) = self.entries.get(idx).cloned() else {
            return;
        };
        let rect = self.tile_screen_rect(idx);
        bridge.set_click_anchor(entry.hwnd_raw, entry.uid, rect);
        let (sx, sy) = screen_pos
            .or_else(cursor_screen_pos)
            .unwrap_or(((rect[0] + rect[2]) / 2, (rect[1] + rect[3]) / 2));

        match kind {
            TrayClickKind::LeftClick => {
                let is_double = self
                    .last_left_click
                    .is_some_and(|(prev, t)| prev == idx && t.elapsed().as_millis() <= 450);
                if is_double {
                    self.last_left_click = None;
                    self.host.hide();
                    self.closing = true;
                    SystemTrayBridge::send_click(&entry, TrayClickKind::DoubleClick, sx, sy);
                } else {
                    self.last_left_click = Some((idx, Instant::now()));
                    SystemTrayBridge::send_click(&entry, TrayClickKind::LeftClick, sx, sy);
                }
            }
            TrayClickKind::DoubleClick | TrayClickKind::RightClick => {
                self.host.hide();
                self.closing = true;
                SystemTrayBridge::send_click(&entry, kind, sx, sy);
            }
        }
    }

    fn tile_screen_rect(&self, idx: usize) -> [i32; 4] {
        let (tx, ty) = tile_origin(idx);
        let l = self.bounds.left + ((FLOATING_SHADOW_PAD + tx) * self.scale).round() as i32;
        let t = self.bounds.top + ((FLOATING_SHADOW_PAD + ty) * self.scale).round() as i32;
        let sz = (TILE_SZ * self.scale).round() as i32;
        [l, t, l + sz, t + sz]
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
        &mut self,
        time_sec: f32,
        i18n: &I18nService,
        guard: &VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) {
        let alpha = self.open_spring.value.clamp(0.0, 1.0);
        let dark = theme.tint_color[0] < 0.45;
        let tint = if dark {
            [0.07, 0.09, 0.14, 0.56]
        } else {
            [0.95, 0.96, 0.99, 0.74]
        };
        upload_tray_icons_local(
            &self.entries,
            &rctx.gpu,
            &mut self.tray_icons,
            &mut self.uploaded_revs,
            COLS * 5,
        );
        let s = self.scale;
        let pad_px = FLOATING_SHADOW_PAD * s;
        let icons: Vec<IconDrawItem<'_>> = self
            .entries
            .iter()
            .take(COLS * 5)
            .enumerate()
            .filter_map(|(idx, entry)| {
                let srv = self.tray_icons.get(&entry.key)?;
                let (tx, ty) = tile_origin(idx);
                let off = (TILE_SZ - ICON_SZ) * 0.5;
                Some(IconDrawItem::plain(
                    [pad_px + (tx + off) * s, pad_px + (ty + off) * s],
                    [ICON_SZ * s, ICON_SZ * s],
                    if self.hovered_idx == Some(idx) {
                        0.45
                    } else {
                        0.0
                    },
                    alpha,
                    srv,
                ))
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
                corner_radius_dip: 15.0,
                squircle_power: 3.0,
                refraction_ior: 1.06,
                chromatic_aberration: 0.0,
                specular_strength: 0.22,
                tint_color: tint,
                rim_color: [1.0, 1.0, 1.0, 0.18],
                size_k: 0.91 + 0.09 * alpha,
                alpha,
                time_sec,
            },
            &icons,
            &rctx.gpu,
            &mut rctx.render_engine,
        );
        self.draw_overlay(alpha, i18n, theme, rctx);
        let _ = self.dcomp.present_immediate();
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
        let ha = self.hover_alpha.value.clamp(0.0, 1.0);
        let hover_pill = (self.hover_init && ha > 0.03).then_some((
            self.hover_xy.0.value,
            self.hover_xy.1.value,
            ha,
        ));
        let has_hover_name = self
            .hovered_idx
            .and_then(|i| self.entries.get(i))
            .is_some_and(|e| !e.tooltip.is_empty() || !e.process_name.is_empty());
        let mut cmds = build_tray_chrome_cmds(TrayChromeParams {
            title: format!("{} ({})", i18n.text("tray-title"), self.entries.len()),
            footer: tray_footer_label(self, i18n),
            has_hover_name,
            pop_w: POP_W,
            inner_h: self.inner_h,
            tile_sz: TILE_SZ,
            scale: s,
            alpha,
            fg,
            sub,
            refresh_hovered: self.refresh_hovered,
            hover_pill,
        });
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
    let inner_top = mon.top + (34.0 * scale).round() as i32;
    PhysicalRect {
        left: inner_left - pad_px,
        top: inner_top - pad_px,
        right: inner_left + w_px + pad_px,
        bottom: inner_top + h_px + pad_px,
    }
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
