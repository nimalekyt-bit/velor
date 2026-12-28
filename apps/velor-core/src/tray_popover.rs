use config::ThemeConfig;
use core_types::{MonitorInfo, PhysicalRect};
use i18n::I18nService;
use physics::{Spring, SpringParams};
use render_engine::DCompSurface;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::icon_atlas::IconGpuCache;
use render_engine::materials::{
    IconDrawItem, LiquidBubblesRequest, LiquidBubblesUniforms, MAX_GLASS_BUBBLES,
};
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::time::Instant;
use tray_widgets::system_tray_bridge::{SystemTrayBridge, TrayClickKind, TrayIconEntry};
use win_platform::window_host::{HostWindow, HostWindowEvent};
use win_platform::window_tracker::cursor_screen_pos;

use crate::control_center_anim::{new_bloom_spring, step_popup_bloom};
use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{
    FLOATING_SHADOW_PAD, compute_top_popover_bounds, offset_overlay_cmds, upload_tray_icons_local,
};
use crate::state::VelorAppState;
use crate::tray_chrome::{
    CELL_PITCH, COLS, FOOTER_PAD, GRID_Y0, ICON_SZ, POP_W, TILE_SZ, TrayChromeParams,
    build_tray_chrome_cmds, tile_origin, tray_footer_label,
};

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
    scroll_row: usize,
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
        let inner_h = GRID_Y0 + rows as f32 * CELL_PITCH + FOOTER_PAD;
        let bounds = compute_top_popover_bounds(mon.bounds, anchor_screen_x, scale, POP_W, inner_h);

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
            scroll_row: 0,
            last_left_click: None,
            open_spring,
            closing: false,
            needs_redraw: true,
            last_refresh: Instant::now(),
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

        let mut active = step_popup_bloom(
            &mut self.open_spring,
            self.closing,
            dt,
            guard.config.animation_preset,
        );
        let glide = SpringParams {
            stiffness: 520.0,
            damping: 36.0,
        };
        active |= self.hover_alpha.step(dt, glide);
        if self.hover_init {
            active |= self.hover_xy.0.step(dt, glide) | self.hover_xy.1.step(dt, glide);
            if self.hover_alpha.value < 0.02 && self.hover_alpha.target < 0.01 {
                self.hover_init = false;
            }
        }
        if self.closing && self.open_spring.value <= 0.025 {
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
        let next_h = GRID_Y0 + rows as f32 * CELL_PITCH + FOOTER_PAD;
        if (next_h - self.inner_h).abs() > 1.0 {
            self.inner_h = next_h;
            self.bounds = compute_top_popover_bounds(
                self.mon_bounds,
                self.anchor_x,
                self.scale,
                POP_W,
                next_h,
            );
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
                        (POP_W - 40.0..=POP_W - 16.0).contains(&lx) && (10.0..=34.0).contains(&ly);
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
                HostWindowEvent::MouseWheel { delta, .. } => {
                    let max_scroll = self.entries.len().div_ceil(COLS).saturating_sub(5);
                    if max_scroll > 0 {
                        let next = if delta < 0 {
                            (self.scroll_row + 1).min(max_scroll)
                        } else {
                            self.scroll_row.saturating_sub(1)
                        };
                        if next != self.scroll_row {
                            self.scroll_row = next;
                            self.needs_redraw = true;
                        }
                    }
                }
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
            if !self.hover_init || self.hover_alpha.value < 0.05 {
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
            && (POP_W - 40.0..=POP_W - 16.0).contains(&lx)
            && (10.0..=34.0).contains(&ly)
        {
            bridge.request_rescan();
            self.sync_entries(bridge, rctx);
            return;
        }
        let start = self.scroll_row * COLS;
        let visible_len = self.entries.len().saturating_sub(start).min(COLS * 5);
        let Some(vis_idx) = self.hit_test_tile(lx, ly) else {
            return;
        };
        if vis_idx >= visible_len {
            return;
        }
        let idx = start + vis_idx;
        let Some(entry) = self.entries.get(idx).cloned() else {
            return;
        };
        let rect = crate::tray_chrome::tray_tile_screen_rect(
            self.bounds,
            vis_idx,
            self.scale,
            FLOATING_SHADOW_PAD,
        );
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

    fn hit_test_tile(&self, lx: f32, ly: f32) -> Option<usize> {
        let count = self.entries.len().saturating_sub(self.scroll_row * COLS);
        crate::tray_chrome::hit_test_tray_tile(lx, ly, count)
    }

    fn render(
        &mut self,
        time_sec: f32,
        i18n: &I18nService,
        _guard: &VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) {
        let alpha = self.open_spring.value.clamp(0.0, 1.0);
        let dark = crate::control_center_anim::is_dark_tint(theme.tint_color);
        let tint = if dark {
            [0.09, 0.11, 0.16, 0.28]
        } else {
            [0.94, 0.96, 1.0, 0.42]
        };
        let start = self.scroll_row * COLS;
        upload_tray_icons_local(
            &self.entries[start.min(self.entries.len())..],
            &rctx.gpu,
            &mut self.tray_icons,
            &mut self.uploaded_revs,
            COLS * 5,
        );
        let s = self.scale;
        let (sw, sh) = self.dcomp.size();
        let pad_px = FLOATING_SHADOW_PAD * s;
        let slide_y = -(1.0 - alpha) * 12.0 * s;
        let scale_k = 0.91 + 0.09 * alpha;
        let icons: Vec<IconDrawItem<'_>> = self
            .entries
            .iter()
            .skip(start)
            .take(COLS * 5)
            .enumerate()
            .filter_map(|(idx, entry)| {
                let srv = self.tray_icons.get(&entry.key)?;
                let (tx, ty) = tile_origin(idx);
                let is_hov = self.hovered_idx == Some(idx);
                let isz = ICON_SZ * if is_hov { 1.14 } else { 1.0 };
                let off = (TILE_SZ - isz) * 0.5;
                Some(IconDrawItem::plain(
                    [pad_px + (tx + off) * s, pad_px + (ty + off) * s + slide_y],
                    [isz * s, isz * s],
                    if is_hov { 0.65 } else { 0.0 },
                    alpha,
                    srv,
                ))
            })
            .collect();
        let has_bg = self.capture.as_ref().is_some_and(|c| c.has_valid_frame);
        let bg_srv = has_bg
            .then(|| self.capture.as_ref().map(|c| c.srv()))
            .flatten();
        let mut rects = [[0.0_f32; 4]; MAX_GLASS_BUBBLES];
        let mut flags = [[0.0_f32; 4]; MAX_GLASS_BUBBLES];
        rects[0] = [
            pad_px + (POP_W * 0.5) * s,
            pad_px + (self.inner_h * 0.5) * s + slide_y,
            (POP_W * 0.5) * s * scale_k,
            (self.inner_h * 0.5) * s * scale_k,
        ];
        flags[0] = [20.0 * s * scale_k, 0.0, 0.0, 0.0];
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
                    cursor_px: [sw as f32 * 0.5, sh as f32 * 0.5],
                    rects,
                    radii_flags: flags,
                },
                icons: &icons,
            },
        );
        self.draw_overlay(alpha, dark, i18n, rctx);
        let _ = self.dcomp.present_immediate();
    }

    fn draw_overlay(&self, alpha: f32, dark: bool, i18n: &I18nService, rctx: &RenderContext) {
        let Some(ref overlay) = rctx.overlay else {
            return;
        };
        let Ok(surface) = self.dcomp.backbuffer_surface() else {
            return;
        };
        let s = self.scale;
        let fg = if dark {
            [0.97, 0.98, 1.0, alpha]
        } else {
            [0.08, 0.10, 0.15, alpha]
        };
        let sub = [fg[0], fg[1], fg[2], 0.64 * alpha];
        let ha = self.hover_alpha.value.clamp(0.0, 1.0);
        let hover_pill = (self.hover_init && ha > 0.03).then_some((
            self.hover_xy.0.value,
            self.hover_xy.1.value,
            ha,
        ));
        let start = self.scroll_row * COLS;
        let vis_slice = &self.entries[start.min(self.entries.len())..];
        let tile_origins = (0..vis_slice.len().min(COLS * 5))
            .map(tile_origin)
            .collect();
        let has_hover_name = self
            .hovered_idx
            .and_then(|i| vis_slice.get(i))
            .is_some_and(|e| !e.tooltip.is_empty() || !e.process_name.is_empty());
        let mut cmds = build_tray_chrome_cmds(TrayChromeParams {
            title: i18n.text("tray-title"),
            count: self.entries.len(),
            footer: tray_footer_label(vis_slice, self.hovered_idx, i18n),
            has_hover_name,
            tile_origins,
            pop_w: POP_W,
            inner_h: self.inner_h,
            tile_sz: TILE_SZ,
            scale: s,
            alpha,
            dark,
            fg,
            sub,
            refresh_hovered: self.refresh_hovered,
            hover_pill,
        });
        offset_overlay_cmds(
            &mut cmds,
            FLOATING_SHADOW_PAD * s,
            FLOATING_SHADOW_PAD * s - (1.0 - alpha) * 12.0 * s,
        );
        overlay.draw_on_surface(&surface, &cmds);
    }
}
