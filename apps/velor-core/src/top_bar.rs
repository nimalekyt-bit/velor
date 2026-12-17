use config::ThemeConfig;
use core_types::{DockPosition, MaterialKind, MonitorInfo, PhysicalRect};
use i18n::I18nService;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::{DCompSurface, OverlayDrawCmd, OverlayTextAlign};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use tray_widgets::audio_mixer::{AudioEndpointSnapshot, adjust_master_volume, read_master_audio};
use tray_widgets::battery::read_battery_widget;
use tray_widgets::clock::read_local_clock;
use tray_widgets::keyboard_layout::{cycle_keyboard_layout, read_keyboard_layout};
use tray_widgets::network::read_network_status;
use win_platform::appbar::AppBarRegistration;
use win_platform::window_host::{HostWindow, HostWindowEvent};
use win_platform::window_tracker::{
    active_foreground_app_name, open_notification_center, open_windows_search,
};

use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{GlassPanelParams, push_top_bar_zone, render_glass_panel};
use crate::state::VelorAppState;

const BAR_HEIGHT_DIP: f32 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopZone {
    System,
    File,
    View,
    Windows,
    Search,
    Keyboard,
    Volume,
    ControlCenter,
    Network,
    Battery,
    Clock,
}

pub enum TopBarAction {
    OpenMenu(TopZone, i32, i32),
    OpenDockMenu(i32, i32),
    ToggleControlCenter,
}

pub struct TopBarController {
    host: HostWindow,
    ev_rx: Receiver<HostWindowEvent>,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    _appbar: Option<AppBarRegistration>,
    bounds: PhysicalRect,
    scale: f32,
    visible: bool,
    active_app: String,
    last_theme_id: String,
    last_locale: String,
    file_label: String,
    view_label: String,
    win_label: String,
    clock_text: String,
    layout_tag: String,
    audio: Option<AudioEndpointSnapshot>,
    net_connected: bool,
    battery_pct: Option<u8>,
    hovered: Option<TopZone>,
    zones: Vec<(TopZone, f32, f32)>,
    last_poll: Instant,
    last_bg_refresh: Instant,
    needs_redraw: bool,
}

impl TopBarController {
    pub fn create(
        mon: &MonitorInfo,
        i18n: &I18nService,
        smoke_test: bool,
        guard: &mut VelorAppState,
        rctx: &RenderContext,
    ) -> Result<Self, String> {
        let scale = mon.scale_factor().factor();
        let h_px = (BAR_HEIGHT_DIP * scale).round() as i32;
        let bounds = PhysicalRect {
            left: mon.bounds.left,
            top: mon.bounds.top,
            right: mon.bounds.right,
            bottom: mon.bounds.top + h_px,
        };
        let (tx, ev_rx) = std::sync::mpsc::channel();
        let host = HostWindow::create_no_activate(bounds, rctx.use_capture, tx)?;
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
        let appbar = (!smoke_test)
            .then(|| AppBarRegistration::register(host.hwnd(), DockPosition::Top, bounds));
        if !smoke_test {
            host.show();
        }
        let mut bar = Self {
            host,
            ev_rx,
            dcomp,
            capture,
            _appbar: appbar,
            bounds,
            scale,
            visible: !smoke_test,
            active_app: i18n.text("top-desktop"),
            last_theme_id: guard.config.active_theme.clone(),
            last_locale: i18n.active_locale().to_owned(),
            file_label: i18n.text("topbar-file"),
            view_label: i18n.text("topbar-view"),
            win_label: i18n.text("topbar-windows"),
            clock_text: String::new(),
            layout_tag: "EN".to_owned(),
            audio: None,
            net_connected: true,
            battery_pct: None,
            hovered: None,
            zones: Vec::new(),
            last_poll: Instant::now(),
            last_bg_refresh: Instant::now(),
            needs_redraw: true,
        };
        bar.poll_widgets(i18n);
        Ok(bar)
    }

    pub fn poll_widgets(&mut self, i18n: &I18nService) {
        let is_ru = i18n.active_locale().starts_with("ru");
        self.active_app = active_foreground_app_name().unwrap_or_else(|| i18n.text("top-desktop"));
        self.file_label = i18n.text("topbar-file");
        self.view_label = i18n.text("topbar-view");
        self.win_label = i18n.text("topbar-windows");
        self.clock_text = read_local_clock().format_macos_bar(is_ru);
        self.layout_tag = read_keyboard_layout().short_tag;
        self.audio = read_master_audio();
        self.net_connected = read_network_status().connected;
        self.battery_pct = read_battery_widget().and_then(|b| b.battery_percent);
        self.compute_zones();
        self.needs_redraw = true;
    }

    fn compute_zones(&mut self) {
        let w_dip = self.bounds.width() as f32 / self.scale;
        let mut lx = 44.0
            + (self.active_app.chars().take(18).count() as f32 * 7.6 + 18.0).clamp(64.0, 155.0);
        let fw = (self.file_label.chars().count() as f32 * 7.6 + 18.0).max(46.0);
        let vw = (self.view_label.chars().count() as f32 * 7.6 + 18.0).max(44.0);
        let ww = (self.win_label.chars().count() as f32 * 7.6 + 18.0).max(48.0);
        let mut zones = vec![(TopZone::System, 6.0, 38.0)];
        zones.push((TopZone::File, lx, lx + fw));
        lx += fw + 2.0;
        zones.push((TopZone::View, lx, lx + vw));
        lx += vw + 2.0;
        zones.push((TopZone::Windows, lx, lx + ww));

        let mut rx = w_dip - 8.0;
        let clock_w = (self.clock_text.chars().count() as f32 * 7.1 + 14.0).clamp(96.0, 168.0);
        zones.push((TopZone::Clock, rx - clock_w, rx));
        rx -= clock_w + 4.0;
        if self.battery_pct.is_some() {
            zones.push((TopZone::Battery, rx - 58.0, rx));
            rx -= 60.0;
        }
        zones.push((TopZone::ControlCenter, rx - 28.0, rx));
        rx -= 30.0;
        zones.push((TopZone::Network, rx - 28.0, rx));
        rx -= 30.0;
        zones.push((TopZone::Volume, rx - 58.0, rx));
        rx -= 60.0;
        zones.push((TopZone::Keyboard, rx - 34.0, rx));
        rx -= 36.0;
        zones.push((TopZone::Search, rx - 26.0, rx));
        self.zones = zones;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        i18n: &I18nService,
        time_sec: f32,
        theme: &ThemeConfig,
        guard: &mut VelorAppState,
        rctx: &mut RenderContext,
        smoke_test: bool,
    ) -> Vec<TopBarAction> {
        let mut actions = Vec::new();
        if !smoke_test {
            if guard.game_guard_paused || guard.hidden_by_user {
                if self.visible {
                    self.host.hide();
                    self.visible = false;
                }
                while self.ev_rx.try_recv().is_ok() {}
                return actions;
            } else if !self.visible {
                self.host.show();
                self.visible = true;
                self.needs_redraw = true;
            }
        }

        if self.last_theme_id != guard.config.active_theme
            || self.last_locale != i18n.active_locale()
        {
            self.last_theme_id = guard.config.active_theme.clone();
            self.last_locale = i18n.active_locale().to_owned();
            self.poll_widgets(i18n);
        }

        while let Ok(ev) = self.ev_rx.try_recv() {
            self.handle_event(ev, &mut actions, i18n);
        }

        let prev_app = self.active_app.clone();
        if self.last_poll.elapsed().as_millis() >= 900 {
            self.last_poll = Instant::now();
            self.poll_widgets(i18n);
        }
        if !smoke_test
            && !rctx.use_capture
            && (self.active_app != prev_app || self.last_bg_refresh.elapsed().as_secs() >= 4)
            && let Some(ref mut cap) = self.capture
        {
            self.last_bg_refresh = Instant::now();
            self.host.set_exclude_from_capture(true);
            std::thread::sleep(Duration::from_millis(16));
            capture_static_roi(self.bounds, cap, &rctx.gpu, guard);
            self.host.set_exclude_from_capture(false);
            self.needs_redraw = true;
        }
        if rctx.use_capture
            && let Some(ref mut cap) = self.capture
            && cap.try_acquire_roi(&rctx.gpu.device, &rctx.gpu.context, self.bounds)
        {
            self.needs_redraw = true;
        }
        if self.needs_redraw {
            self.needs_redraw = false;
            self.render(time_sec, theme, guard, rctx);
        }
        actions
    }

    fn handle_event(
        &mut self,
        ev: HostWindowEvent,
        actions: &mut Vec<TopBarAction>,
        i18n: &I18nService,
    ) {
        match ev {
            HostWindowEvent::CursorMoved(px, _) => {
                let lx = px as f32 / self.scale;
                let next = self
                    .zones
                    .iter()
                    .find(|(_, x1, x2)| lx >= *x1 && lx <= *x2)
                    .map(|(z, _, _)| *z);
                if next != self.hovered {
                    self.hovered = next;
                    self.needs_redraw = true;
                }
            }
            HostWindowEvent::CursorLeft => {
                if self.hovered.take().is_some() {
                    self.needs_redraw = true;
                }
            }
            HostWindowEvent::LeftClick(px, _) => {
                let lx = px as f32 / self.scale;
                if let Some((zone, x1, _)) = self
                    .zones
                    .iter()
                    .find(|(_, x1, x2)| lx >= *x1 && lx <= *x2)
                    .copied()
                {
                    self.handle_zone_click(zone, x1, actions, i18n);
                }
            }
            HostWindowEvent::RightClick {
                screen_x, screen_y, ..
            } => {
                actions.push(TopBarAction::OpenDockMenu(screen_x, screen_y + 4));
            }
            HostWindowEvent::MouseWheel { delta, .. } => {
                let step = if delta >= 0 { 0.04 } else { -0.04 };
                self.audio = adjust_master_volume(step);
                self.needs_redraw = true;
            }
            _ => {}
        }
    }

    fn handle_zone_click(
        &mut self,
        zone: TopZone,
        x1_dip: f32,
        actions: &mut Vec<TopBarAction>,
        i18n: &I18nService,
    ) {
        let sx = self.bounds.left + (x1_dip * self.scale) as i32;
        let sy = self.bounds.bottom + 4;
        match zone {
            TopZone::System | TopZone::File | TopZone::View | TopZone::Windows => {
                actions.push(TopBarAction::OpenMenu(zone, sx, sy));
            }
            TopZone::Search => open_windows_search(),
            TopZone::Keyboard => {
                cycle_keyboard_layout();
                self.poll_widgets(i18n);
            }
            TopZone::Volume | TopZone::ControlCenter | TopZone::Network | TopZone::Battery => {
                actions.push(TopBarAction::ToggleControlCenter);
            }
            TopZone::Clock => open_notification_center(),
        }
    }

    fn render(
        &self,
        time_sec: f32,
        theme: &ThemeConfig,
        guard: &VelorAppState,
        rctx: &mut RenderContext,
    ) {
        let dark = theme.tint_color[0] < 0.45;
        let bar_tint = if dark {
            [0.08, 0.10, 0.15, 0.72]
        } else {
            [0.92, 0.94, 0.98, 0.78]
        };
        render_glass_panel(
            GlassPanelParams {
                dcomp: &self.dcomp,
                capture: self.capture.as_ref(),
                theme,
                material_override: Some(MaterialKind::FrostedGlass),
                background_luma: guard.background_luma,
                scale: self.scale,
                shadow_pad_dip: 0.0,
                corner_radius_dip: 0.0,
                squircle_power: 2.0,
                refraction_ior: 1.02,
                chromatic_aberration: 0.0,
                specular_strength: 0.14,
                tint_color: bar_tint,
                rim_color: [1.0, 1.0, 1.0, 0.16],
                size_k: 1.0,
                alpha: 1.0,
                time_sec,
            },
            rctx,
        );
        self.draw_overlay(theme, rctx);
        let _ = self.dcomp.present();
    }

    fn draw_overlay(&self, theme: &ThemeConfig, rctx: &RenderContext) {
        let Some(ref overlay) = rctx.overlay else {
            return;
        };
        let Ok(surface) = self.dcomp.backbuffer_surface() else {
            return;
        };
        let s = self.scale;
        let (sw, sh) = self.dcomp.size();
        let dark = theme.tint_color[0] < 0.45;
        let fg = if dark {
            [0.95, 0.97, 1.0, 0.96]
        } else {
            [0.08, 0.10, 0.14, 0.96]
        };
        let mut cmds = self.build_header_cmds(s, sw as f32, sh as f32, fg, theme);
        let (vol, muted) = self
            .audio
            .map_or((0.5, false), |a| (a.volume_scalar, a.muted));
        for &(zone, x1, x2) in &self.zones {
            push_top_bar_zone(
                zone,
                x1 * s,
                (x2 - x1) * s,
                sh as f32,
                s,
                fg,
                &self.clock_text,
                &self.layout_tag,
                vol,
                muted,
                self.battery_pct,
                self.net_connected,
                &mut cmds,
            );
        }
        overlay.draw_on_surface(&surface, &cmds);
    }

    fn build_header_cmds(
        &self,
        s: f32,
        sw: f32,
        sh: f32,
        fg: [f32; 4],
        theme: &ThemeConfig,
    ) -> Vec<OverlayDrawCmd> {
        let mut cmds = Vec::with_capacity(self.zones.len() * 3 + 6);
        if let Some(hz) = self.hovered
            && let Some((_, x1, x2)) = self.zones.iter().find(|(z, _, _)| *z == hz)
        {
            cmds.push(OverlayDrawCmd::RoundedPill {
                x: *x1 * s,
                y: 3.0 * s,
                w: (*x2 - *x1) * s,
                h: (BAR_HEIGHT_DIP - 6.0) * s,
                radius: 6.0 * s,
                fill: [1.0, 1.0, 1.0, 0.16],
                border: [0.0; 4],
            });
        }
        let app_w =
            (self.active_app.chars().take(18).count() as f32 * 7.6 + 18.0).clamp(64.0, 155.0);
        cmds.extend([
            OverlayDrawCmd::Text {
                text: "◆".to_owned(),
                x: 8.0 * s,
                y: 0.0,
                w: 28.0 * s,
                h: sh,
                color: [
                    theme.accent_color[0],
                    theme.accent_color[1],
                    theme.accent_color[2],
                    1.0,
                ],
                size_px: 15.0 * s,
                bold: true,
                align: OverlayTextAlign::Center,
            },
            OverlayDrawCmd::Text {
                text: self.active_app.clone(),
                x: 42.0 * s,
                y: 0.0,
                w: app_w * s,
                h: sh,
                color: fg,
                size_px: 13.0 * s,
                bold: true,
                align: OverlayTextAlign::Left,
            },
            OverlayDrawCmd::Line {
                x1: 0.0,
                y1: sh - 0.5,
                x2: sw,
                y2: sh - 0.5,
                width: 1.0,
                color: [1.0, 1.0, 1.0, 0.16],
            },
        ]);
        for (zone, txt) in [
            (TopZone::File, &self.file_label),
            (TopZone::View, &self.view_label),
            (TopZone::Windows, &self.win_label),
        ] {
            if let Some((_, x1, x2)) = self.zones.iter().find(|(z, _, _)| *z == zone) {
                cmds.push(OverlayDrawCmd::Text {
                    text: txt.clone(),
                    x: *x1 * s,
                    y: 0.0,
                    w: (*x2 - *x1) * s,
                    h: sh,
                    color: [fg[0], fg[1], fg[2], 0.88],
                    size_px: 12.6 * s,
                    bold: false,
                    align: OverlayTextAlign::Center,
                });
            }
        }
        cmds
    }
}
