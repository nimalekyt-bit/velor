use config::ThemeConfig;
use core_types::{MonitorInfo, PhysicalRect};
use i18n::I18nService;
use physics::Spring;
mod motion;
use motion::Motion;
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
    CELL_PITCH, COLS, FOOTER_PAD, GRID_Y0, ICON_SZ, POP_W, ROWS, TILE_SZ, TrayChromeParams,
    build_tray_chrome_cmds, hit_refresh, tile_origin, tray_footer_label,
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
    motion: Motion,
    wheel_delta: i32,
    pointer: Option<(i32, i32)>,
    scroll_row: usize,
    last_left_click: Option<(String, Instant)>,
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
        let entries = bridge.snapshot();
        if entries.is_empty() {
            bridge.request_rescan();
        }
        let scale = mon.scale_factor().factor();
        let rows = entries.len().div_ceil(COLS).clamp(1, ROWS);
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
            motion: Motion::default(),
            wheel_delta: 0,
            pointer: None,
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
        let pointer = self.pointer.map(|(x, y)| self.local(x, y));
        let next = pointer.and_then(|(x, y)| self.hit_test_tile(x, y));
        self.needs_redraw |= self.hovered_idx != next;
        self.hovered_idx = next;
        active |= self.motion.step(
            dt,
            self.hovered_idx,
            pointer.is_some_and(|(x, y)| hit_refresh(x, y)),
            guard.config.animation_preset,
        );
        if self.closing && self.open_spring.value <= 0.025 {
            self.host.hide();
            return true;
        }
        if rctx.refresh_backdrop(&self.host, &mut self.capture, self.bounds, guard) {
            active = true;
        }
        if self.needs_redraw || active || guard.sound.repaint {
            self.needs_redraw = false;
            self.render(time_sec, i18n, theme, rctx);
        }
        false
    }

    fn sync_entries(&mut self, bridge: &SystemTrayBridge, rctx: &mut RenderContext) {
        let next = bridge.snapshot();
        let changed = next.len() != self.entries.len()
            || next.iter().zip(self.entries.iter()).any(|(a, b)| {
                a.key != b.key
                    || a.icon_revision != b.icon_revision
                    || a.tooltip != b.tooltip
                    || a.hwnd_raw != b.hwnd_raw
                    || a.uid != b.uid
                    || a.callback_msg != b.callback_msg
                    || a.version != b.version
                    || a.process_name != b.process_name
            });
        if !changed {
            return;
        }
        self.entries = next;
        self.scroll_row = self
            .scroll_row
            .min(self.entries.len().div_ceil(COLS).saturating_sub(ROWS));
        self.needs_redraw = true;
        let rows = self.entries.len().div_ceil(COLS).clamp(1, ROWS);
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
                HostWindowEvent::CursorMoved(px, py) => self.pointer = Some((px, py)),
                HostWindowEvent::CursorLeft => self.pointer = None,
                HostWindowEvent::LeftClick(px, py) => self.dispatch_click(
                    self.local(px, py),
                    TrayClickKind::LeftClick,
                    None,
                    bridge,
                    rctx,
                ),
                HostWindowEvent::MiddleClick(px, py) => self.dispatch_click(
                    self.local(px, py),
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
                    self.local(local_x, local_y),
                    TrayClickKind::RightClick,
                    Some((screen_x, screen_y)),
                    bridge,
                    rctx,
                ),
                HostWindowEvent::MouseWheel { x, y, delta } => {
                    self.wheel_delta += i32::from(delta);
                    let steps = self.wheel_delta / 120;
                    self.wheel_delta %= 120;
                    let max = self.entries.len().div_ceil(COLS).saturating_sub(ROWS);
                    let next = self
                        .scroll_row
                        .saturating_add_signed(-(steps as isize))
                        .min(max);
                    if self.scroll_row != next {
                        self.scroll_row = next;
                        self.last_left_click = None;
                        self.pointer = Some((x, y));
                        self.needs_redraw = true;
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

    fn local(&self, x: i32, y: i32) -> (f32, f32) {
        (
            x as f32 / self.scale - FLOATING_SHADOW_PAD,
            y as f32 / self.scale - FLOATING_SHADOW_PAD - self.motion.slide(self.open_spring.value),
        )
    }
    fn dispatch_click(
        &mut self,
        (lx, ly): (f32, f32),
        kind: TrayClickKind,
        screen_pos: Option<(i32, i32)>,
        bridge: &SystemTrayBridge,
        rctx: &mut RenderContext,
    ) {
        if kind == TrayClickKind::LeftClick && hit_refresh(lx, ly) {
            self.last_left_click = None;
            self.motion.refresh();
            self.needs_redraw = true;
            bridge.request_rescan();
            self.sync_entries(bridge, rctx);
            return;
        }
        let start = self.scroll_row * COLS;
        let visible_len = self.entries.len().saturating_sub(start).min(COLS * ROWS);
        let Some(vis_idx) = self.hit_test_tile(lx, ly) else {
            return;
        };
        if vis_idx >= visible_len {
            return;
        }
        let idx = start + vis_idx;
        // Resolve the tile the user saw, never a stale callback or its new neighbour.
        let Some(tile) = self.entries.get(idx) else {
            return;
        };
        let Some(entry) = bridge.snapshot().into_iter().find(|e| e.key == tile.key) else {
            return;
        };
        let mut rect = crate::tray_chrome::tray_tile_screen_rect(
            self.bounds,
            vis_idx,
            self.scale,
            FLOATING_SHADOW_PAD,
        );
        let dy = (self.motion.slide(self.open_spring.value) * self.scale).round() as i32;
        rect[1] += dy;
        rect[3] += dy;
        bridge.set_click_anchor(entry.hwnd_raw, entry.uid, rect);
        let (sx, sy) = screen_pos
            .or_else(cursor_screen_pos)
            .unwrap_or(((rect[0] + rect[2]) / 2, (rect[1] + rect[3]) / 2));

        match kind {
            TrayClickKind::LeftClick => {
                let is_double = self
                    .last_left_click
                    .as_ref()
                    .is_some_and(|(prev, t)| prev == &entry.key && t.elapsed().as_millis() <= 450);
                if is_double {
                    self.last_left_click = None;
                    self.host.hide();
                    self.closing = true;
                    SystemTrayBridge::send_click(&entry, TrayClickKind::DoubleClick, sx, sy);
                } else {
                    self.last_left_click = Some((entry.key.clone(), Instant::now()));
                    SystemTrayBridge::send_click(&entry, TrayClickKind::LeftClick, sx, sy);
                }
            }
            TrayClickKind::DoubleClick | TrayClickKind::RightClick => {
                SystemTrayBridge::send_click(&entry, kind, sx, sy);
                self.host.hide();
                self.closing = true;
            }
        }
    }

    fn hit_test_tile(&self, lx: f32, ly: f32) -> Option<usize> {
        let count = self.entries.len().saturating_sub(self.scroll_row * COLS);
        crate::tray_chrome::hit_test_tray_tile(lx, ly, count)
    }

    fn icon_draws(&self, start: usize, slide_y: f32, alpha: f32) -> Vec<IconDrawItem<'_>> {
        let s = self.scale;
        let pad_px = FLOATING_SHADOW_PAD * s;
        self.entries
            .iter()
            .skip(start)
            .take(COLS * ROWS)
            .enumerate()
            .filter_map(|(idx, entry)| {
                let (w, h, _) = entry.icon_rgba.as_ref()?;
                let srv = self.tray_icons.get(&entry.key)?;
                let (tx, ty) = tile_origin(idx);
                let focus = self.motion.level(idx);
                let lift = if self.motion.reduced { 0. } else { focus };
                let native = (*w).min(*h) as f32;
                let side = (ICON_SZ * s).round().min(native.max((16. * s).round()));
                let isz = side / s;
                let off = (TILE_SZ - isz) * 0.5;
                Some(IconDrawItem::plain(
                    [
                        (pad_px + (tx + off) * s).round(),
                        (pad_px + (ty + off - 1.15 * lift) * s + slide_y).round(),
                    ],
                    [side, side],
                    0.33 * focus,
                    alpha,
                    srv,
                ))
            })
            .collect()
    }
    fn render(
        &mut self,
        time_sec: f32,
        i18n: &I18nService,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) {
        let alpha = self.open_spring.value.clamp(0.0, 1.0);
        let dark = crate::control_center_anim::is_dark_tint(theme.tint_color);
        let tint = if dark {
            [0.042, 0.056, 0.092, 0.62]
        } else {
            [0.92, 0.946, 0.982, 0.73]
        };
        let start = self.scroll_row * COLS;
        upload_tray_icons_local(
            &self.entries[start.min(self.entries.len())..],
            &rctx.gpu,
            &mut self.tray_icons,
            &mut self.uploaded_revs,
            COLS * ROWS,
        );
        let s = self.scale;
        let (sw, sh) = self.dcomp.size();
        let pad_px = FLOATING_SHADOW_PAD * s;
        let slide_y = self.motion.slide(alpha) * s;
        let scale_k = if self.motion.reduced {
            1.
        } else {
            0.97 + 0.03 * alpha
        };
        let icons = self.icon_draws(start, slide_y, alpha);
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
                    sound: rctx.sound,
                    sound_glass: rctx.sound_glass,
                    surface_size: [sw as f32, sh as f32],
                    count: 1.0,
                    alpha,
                    tint_color: tint,
                    rim_color: [0.86, 0.92, 1.0, 0.38],
                    time_sec,
                    has_live_bg: if has_bg { 1.0 } else { 0.0 },
                    cursor_px: [sw as f32 * 0.5, sh as f32 * 0.5],
                    rects,
                    radii_flags: flags,
                },
                icons: &icons,
            },
        );
        self.draw_overlay(alpha, dark, i18n, rctx, theme);
        let _ = self.dcomp.present_immediate();
    }

    fn draw_overlay(
        &self,
        alpha: f32,
        dark: bool,
        i18n: &I18nService,
        rctx: &RenderContext,
        theme: &ThemeConfig,
    ) {
        let Some(ref overlay) = rctx.overlay else {
            return;
        };
        let Ok(surface) = self.dcomp.backbuffer_surface() else {
            return;
        };
        let s = self.scale;
        let start = self.scroll_row * COLS;
        let vis_slice = &self.entries[start.min(self.entries.len())..];
        let has_hover_name = self
            .hovered_idx
            .and_then(|i| vis_slice.get(i))
            .is_some_and(|e| !e.tooltip.trim().is_empty() || !e.process_name.is_empty());
        let focus = self.motion.levels();
        let mut cmds = build_tray_chrome_cmds(TrayChromeParams {
            title: i18n.text("tray-title"),
            count: self.entries.len(),
            footer: tray_footer_label(vis_slice, self.hovered_idx, i18n),
            has_hover_name,
            first_row: self.scroll_row,
            inner_h: self.inner_h,
            scale: s,
            alpha,
            dark,
            accent: theme.accent_color,
            focus: &focus[..vis_slice.len().min(COLS * ROWS)],
            refresh: self.motion.refresh_level(),
            turn: self.motion.turn(),
        });
        for (idx, entry) in vis_slice.iter().take(COLS * ROWS).enumerate() {
            if entry.icon_rgba.is_none() || self.tray_icons.get(&entry.key).is_none() {
                crate::tray_chrome::push_missing_icon(&mut cmds, idx, entry, alpha, s);
            }
        }
        offset_overlay_cmds(
            &mut cmds,
            FLOATING_SHADOW_PAD * s,
            (FLOATING_SHADOW_PAD + self.motion.slide(alpha)) * s,
        );
        overlay.draw_on_surface(&surface, &cmds);
    }
}
