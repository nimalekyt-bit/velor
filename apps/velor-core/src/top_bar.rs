use config::ThemeConfig;
use core_types::{MaterialKind, MonitorInfo, PhysicalRect};
use i18n::I18nService;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::{DCompSurface, GpuDevice, OverlayDrawCmd};
use std::sync::mpsc::Receiver;
use std::time::Instant;
use tray_widgets::audio_mixer::{AudioEndpointSnapshot, adjust_master_volume, read_master_audio};
use tray_widgets::battery::read_battery_widget;
use tray_widgets::clock::read_local_clock;
use tray_widgets::keyboard_layout::{cycle_keyboard_layout, read_keyboard_layout};
use tray_widgets::network::read_network_status;
use win_platform::window_host::{HostWindow, HostWindowEvent};
use win_platform::window_tracker::active_foreground_app_name;

use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{
    GlassPanelParams, HoverPillSpring, push_perf_hud_pill, push_top_bar_header, push_top_bar_zone,
    render_header,
};
use crate::state::VelorAppState;

const BAR_HEIGHT_DIP: f32 = 26.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopZone {
    System,
    File,
    View,
    Windows,
    Tray,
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
    ToggleSpotlight,
    ToggleCalendar,
    ToggleTray(i32),
    DismissPopups,
}

pub struct TopBarController {
    host: HostWindow,
    ev_rx: Receiver<HostWindowEvent>,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    bounds: PhysicalRect,
    mon_bounds: PhysicalRect,
    monitor: core_types::MonitorId,
    scale: f32,
    visible: bool,
    active_app: String,
    last_theme_id: String,
    last_locale: String,
    last_transparent: bool,
    file_label: String,
    view_label: String,
    win_label: String,
    clock_text: String,
    layout_tag: String,
    audio: Option<AudioEndpointSnapshot>,
    net_connected: bool,
    battery_pct: Option<u8>,
    tray_count: usize,
    hovered: Option<TopZone>,
    hover_pill: HoverPillSpring,
    zones: Vec<(TopZone, f32, f32)>,
    last_poll: Instant,
    audio_frame: Option<Instant>,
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
            capture_static_roi(bounds, mon.bounds, cap, &rctx.gpu, guard);
        }
        let visible = !smoke_test
            && !guard.fullscreen_on(mon.id)
            && !guard.hidden_by_user
            && !guard.session_locked;
        if visible {
            host.show();
        }
        let mut bar = Self {
            host,
            ev_rx,
            dcomp,
            capture,
            bounds,
            mon_bounds: mon.bounds,
            scale,
            monitor: mon.id,
            visible,
            active_app: i18n.text("top-desktop"),
            last_theme_id: guard.config.active_theme.clone(),
            last_locale: i18n.active_locale().to_owned(),
            last_transparent: guard.config.top_bar_transparent,
            file_label: i18n.text("topbar-file"),
            view_label: i18n.text("topbar-view"),
            win_label: i18n.text("topbar-windows"),
            clock_text: String::new(),
            layout_tag: "EN".to_owned(),
            audio: None,
            net_connected: true,
            battery_pct: None,
            tray_count: guard.tray_icon_count,
            hovered: None,
            hover_pill: HoverPillSpring::new(),
            zones: Vec::new(),
            last_poll: Instant::now(),
            audio_frame: None,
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
        self.zones = crate::glass_panel::compute_top_bar_zones(
            self.bounds.width() as f32 / self.scale,
            &self.active_app,
            &self.file_label,
            &self.view_label,
            &self.win_label,
            &self.clock_text,
            self.battery_pct.is_some(),
            self.tray_count,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        i18n: &I18nService,
        dt: f32,
        time_sec: f32,
        theme: &ThemeConfig,
        guard: &mut VelorAppState,
        rctx: &mut RenderContext,
        smoke_test: bool,
    ) -> Vec<TopBarAction> {
        let mut actions = Vec::new();
        if !smoke_test {
            if guard.fullscreen_on(self.monitor) || guard.hidden_by_user || guard.session_locked {
                if self.visible {
                    self.host.hide();
                    self.visible = false;
                    self.hovered = None;
                    self.hover_pill.set_target(None);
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
            || self.last_transparent != guard.config.top_bar_transparent
        {
            self.last_theme_id = guard.config.active_theme.clone();
            self.last_locale = i18n.active_locale().to_owned();
            self.last_transparent = guard.config.top_bar_transparent;
            self.tray_count = guard.tray_icon_count;
            if !rctx.use_capture && self.capture.as_ref().is_some_and(|c| !c.has_valid_frame) {
                self.refresh_static_capture(&rctx.gpu, guard);
            }
            self.poll_widgets(i18n);
        } else if self.tray_count != guard.tray_icon_count {
            self.tray_count = guard.tray_icon_count;
            self.compute_zones();
            self.needs_redraw = true;
        }

        while let Ok(ev) = self.ev_rx.try_recv() {
            self.handle_event(ev, &mut actions, i18n);
        }
        if self.hover_pill.step(dt) {
            self.needs_redraw = true;
        }

        let poll_ms = if guard.config.perf_hud_enabled {
            500
        } else {
            900
        };
        if self.last_poll.elapsed().as_millis() >= poll_ms {
            self.last_poll = Instant::now();
            self.poll_widgets(i18n);
        }
        if !guard.config.top_bar_transparent
            && rctx.refresh_backdrop(&self.host, &mut self.capture, self.bounds, guard)
        {
            self.needs_redraw = true;
        }
        if guard.config.audio_header
            && guard.audio_peak > 0.015
            && guard.config.spectrum_strength > 0.
            && guard.config.sound_surface != "off"
        {
            if self
                .audio_frame
                .is_none_or(|t| t.elapsed().as_millis() >= 15)
            {
                self.audio_frame = Some(Instant::now());
                self.needs_redraw = true;
            }
        } else if self.audio_frame.take().is_some() {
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
                    let b = next.and_then(|hz| {
                        self.zones
                            .iter()
                            .find(|(z, _, _)| *z == hz)
                            .map(|(_, x1, x2)| (*x1, *x2))
                    });
                    self.hover_pill.set_target(b);
                    self.needs_redraw = true;
                }
            }
            HostWindowEvent::CursorLeft => {
                if self.hovered.take().is_some() {
                    self.hover_pill.set_target(None);
                    self.needs_redraw = true;
                }
            }
            HostWindowEvent::LeftClick(px, _) => {
                let lx = px as f32 / self.scale;
                if let Some((zone, x1, x2)) = self
                    .zones
                    .iter()
                    .find(|(_, x1, x2)| lx >= *x1 && lx <= *x2)
                    .copied()
                {
                    self.handle_zone_click(zone, x1, x2, actions, i18n);
                } else {
                    actions.push(TopBarAction::DismissPopups);
                }
            }
            HostWindowEvent::RightClick {
                screen_x, screen_y, ..
            } => {
                actions.push(TopBarAction::OpenDockMenu(screen_x, screen_y + 4));
            }
            HostWindowEvent::MouseWheel { x, delta, .. } => {
                let lx = x as f32 / self.scale;
                let on_audio = self.zones.iter().any(|(z, x1, x2)| {
                    matches!(z, TopZone::Volume | TopZone::ControlCenter) && lx >= *x1 && lx <= *x2
                });
                if on_audio {
                    let step = if delta >= 0 { 0.04 } else { -0.04 };
                    self.audio = adjust_master_volume(step);
                    self.needs_redraw = true;
                }
            }
            _ => {}
        }
    }

    fn handle_zone_click(
        &mut self,
        zone: TopZone,
        x1_dip: f32,
        x2_dip: f32,
        actions: &mut Vec<TopBarAction>,
        i18n: &I18nService,
    ) {
        let sx = self.bounds.left + (x1_dip * self.scale) as i32;
        let sy = self.bounds.bottom + 4;
        match zone {
            TopZone::System | TopZone::File | TopZone::View | TopZone::Windows => {
                actions.push(TopBarAction::OpenMenu(zone, sx, sy));
            }
            TopZone::Tray => {
                let cx = self.bounds.left + ((x1_dip + x2_dip) * 0.5 * self.scale) as i32;
                actions.push(TopBarAction::ToggleTray(cx));
            }
            TopZone::Search => actions.push(TopBarAction::ToggleSpotlight),
            TopZone::Keyboard => {
                actions.push(TopBarAction::DismissPopups);
                if let Some(next_tag) = cycle_keyboard_layout() {
                    self.layout_tag = next_tag;
                    self.compute_zones();
                    self.last_poll = Instant::now();
                    self.needs_redraw = true;
                } else {
                    self.poll_widgets(i18n);
                }
            }
            TopZone::Volume | TopZone::ControlCenter | TopZone::Network | TopZone::Battery => {
                actions.push(TopBarAction::ToggleControlCenter);
            }
            TopZone::Clock => actions.push(TopBarAction::ToggleCalendar),
        }
    }

    pub fn refresh_static_capture(&mut self, gpu: &GpuDevice, guard: &mut VelorAppState) {
        if let Some(ref mut cap) = self.capture {
            capture_static_roi(self.bounds, self.mon_bounds, cap, gpu, guard);
            self.needs_redraw = true;
        }
    }

    fn render(
        &self,
        time_sec: f32,
        theme: &ThemeConfig,
        guard: &VelorAppState,
        rctx: &mut RenderContext,
    ) {
        let transparent = guard.config.top_bar_transparent;
        let alpha = match theme.material {
            MaterialKind::FlatMinimal => {
                (theme.tint_color[3] * theme.opacity_scale).clamp(0.55, 0.96)
            }
            _ => {
                let base = (theme.tint_color[3] * theme.opacity_scale).clamp(0.08, 0.78);
                if transparent { base * 0.72 } else { base }
            }
        };
        let bar_tint = [
            theme.tint_color[0],
            theme.tint_color[1],
            theme.tint_color[2],
            alpha,
        ];
        render_header(
            GlassPanelParams {
                dcomp: &self.dcomp,
                capture: if transparent {
                    None
                } else {
                    self.capture.as_ref()
                },
                theme,
                material_override: None,
                background_luma: guard.background_luma,
                scale: self.scale,
                shadow_pad_dip: 0.0,
                corner_radius_dip: 0.0,
                squircle_power: 2.0,
                refraction_ior: 1.0 + (theme.refraction_ior - 1.0) * 0.45,
                chromatic_aberration: theme.chromatic_aberration * 0.45,
                specular_strength: theme.specular_strength,
                tint_color: bar_tint,
                rim_color: if transparent {
                    [0.0; 4]
                } else {
                    theme.rim_color
                },
                size_k: 1.0,
                alpha: if transparent { 0.0 } else { 1.0 },
                time_sec,
            },
            rctx,
            guard,
        );
        self.draw_overlay(theme, guard, rctx);
        let _ = self.dcomp.present_immediate();
    }

    fn draw_overlay(&self, theme: &ThemeConfig, guard: &VelorAppState, rctx: &RenderContext) {
        let Some(ref overlay) = rctx.overlay else {
            return;
        };
        let Ok(surface) = self.dcomp.backbuffer_surface() else {
            return;
        };
        let s = self.scale;
        let (sw, sh) = self.dcomp.size();
        let transparent = guard.config.top_bar_transparent;
        let fg = if transparent {
            if guard.background_luma < 0.62 {
                [1.0, 1.0, 1.0, 0.98]
            } else {
                [0.08, 0.10, 0.14, 0.96]
            }
        } else if is_dark_tint(theme.tint_color) {
            [0.96, 0.97, 1.0, 0.96]
        } else {
            [0.08, 0.10, 0.14, 0.96]
        };
        let rim = if transparent {
            [0.0; 4]
        } else {
            theme.rim_color
        };
        let mut cmds = self.build_header_cmds(s, sw as f32, sh as f32, fg, rim);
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
                self.tray_count,
                &mut cmds,
            );
        }
        if guard.config.perf_hud_enabled
            && let Some(&(_, tx1, _)) = self.zones.iter().find(|&&(z, _, _)| z == TopZone::Tray)
        {
            let snap = guard.snapshot(theme.material);
            push_perf_hud_pill(
                tx1,
                sh as f32,
                s,
                fg,
                snap.fps_estimate,
                snap.gpu_frame_ms,
                snap.working_set_mb,
                &mut cmds,
            );
        }
        crate::dock_fx::spectrum::header(
            guard,
            theme,
            s,
            [sw as f32, sh as f32],
            &self.zones,
            &mut cmds,
        );
        overlay.draw_on_surface(&surface, &cmds);
    }
}

fn is_dark_tint(tint: [f32; 4]) -> bool {
    0.2126 * tint[0] + 0.7152 * tint[1] + 0.0722 * tint[2] < 0.46
}

mod header;
