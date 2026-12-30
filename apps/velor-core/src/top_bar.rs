use config::ThemeConfig;
use core_types::{MaterialKind, MonitorInfo, PhysicalRect};
use i18n::I18nService;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::{DCompSurface, GpuDevice, OverlayDrawCmd};
use std::sync::mpsc::Receiver;
use std::time::Instant;
use tray_widgets::audio_mixer::{AudioEndpointSnapshot, adjust_master_volume};
use tray_widgets::battery::read_battery_widget;
use tray_widgets::clock::read_local_clock;
use tray_widgets::keyboard_layout::{cycle_keyboard_layout, read_keyboard_layout};
use win_platform::window_host::{HostWindow, HostWindowEvent};
use win_platform::window_tracker::active_foreground_app_name;

use crate::dynamic_island::{Action, Island, Notice};
use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{
    GlassPanelParams, HoverPillSpring, push_perf_hud_pill, push_top_bar_header, push_top_bar_zone,
    render_header,
};
use crate::state::VelorAppState;
use config::AnimationPreset;
mod desktops;
#[cfg(all(test, debug_assertions))]
mod frames;
#[cfg(all(test, debug_assertions))]
mod fx_frames;
mod interaction;
mod layout;
#[cfg(all(test, debug_assertions))]
mod polish_frames;
mod popup;
mod privacy;
mod signals;
mod tooltips;
mod wheel;
mod widgets;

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
    Desktops,
    Notifications,
    Widget,
}

pub enum TopBarAction {
    OpenMenu(TopZone, i32, i32),
    OpenDockMenu(i32, i32),
    ToggleControlCenter,
    ToggleSpotlight,
    ToggleCalendar,
    ToggleNotifications,
    OpenSettings,
    ShowOutputs,
    ToggleTray(i32),
    DismissPopups,
}

pub struct TopBarController {
    popup: Option<crate::island_popup::IslandPopup>,
    tips: Option<win_platform::tooltips::Tooltips>,
    tip_labels: [String; 5],
    widgets: widgets::Widgets,
    desktops: win_platform::virtual_desktop::Status,
    shell_buttons: [bool; 2],
    island: Island,
    island_drag_x: Option<f32>,
    feed: signals::Feed,
    privacy: win_platform::privacy::Usage,
    wheel: wheel::Wheel,
    contrast: overlay::LocalInk,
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
    desktop_label: String,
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
    pub(crate) hovering: bool,
    zones: Vec<(TopZone, f32, f32)>,
    last_poll: Instant,
    widget_deadline: Instant,
    foreground_revision: u64,
    power_revision: u64,
    language_revision: u64,
    audio_frame: Option<Instant>,
    needs_redraw: bool,
}

impl TopBarController {
    #[allow(
        clippy::too_many_lines,
        reason = "Initialize per-monitor surface state in one literal"
    )]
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
            tips: win_platform::tooltips::Tooltips::create(host.hwnd()),
            tip_labels: [
                "notifications-title",
                "topbar-desktops-tip",
                "widget-note",
                "topbar-search-tip",
                "topbar-cc-tip",
            ]
            .map(|key| i18n.text(key)),
            popup: None,
            widgets: widgets::Widgets::default(),
            desktops: win_platform::virtual_desktop::snapshot(),
            shell_buttons: [
                guard.config.desktop_pill_enabled,
                guard.config.notifications_button_enabled,
            ],
            island: Island::default(),
            island_drag_x: None,
            privacy: guard.privacy,
            feed: signals::Feed::new(mon.is_primary && !smoke_test),
            wheel: Default::default(),
            contrast: Default::default(),
            host,
            ev_rx,
            dcomp,
            capture,
            bounds,
            mon_bounds: mon.bounds,
            scale,
            monitor: mon.id,
            visible,
            active_app: String::new(),
            desktop_label: i18n.text("top-desktop"),
            last_theme_id: guard.config.active_theme.clone(),
            last_locale: i18n.active_locale().to_owned(),
            last_transparent: guard.config.top_bar_transparent,
            file_label: i18n.text("topbar-file"),
            view_label: i18n.text("topbar-view"),
            win_label: i18n.text("topbar-windows"),
            clock_text: String::new(),
            layout_tag: String::new(),
            audio: guard.master_audio,
            net_connected: guard.internet_connected,
            battery_pct: None,
            tray_count: guard.tray_icon_count,
            hovered: None,
            hover_pill: HoverPillSpring::new(),
            hovering: false,
            zones: Vec::new(),
            last_poll: Instant::now(),
            widget_deadline: Instant::now(),
            foreground_revision: 0,
            power_revision: 0,
            language_revision: 0,
            audio_frame: None,
            needs_redraw: true,
        };
        bar.poll_widgets(i18n);
        Ok(bar)
    }

    pub fn poll_widgets(&mut self, i18n: &I18nService) {
        let ru = i18n.active_locale().starts_with("ru");
        let app = active_foreground_app_name().unwrap_or_else(|| self.desktop_label.clone());
        let clock = read_local_clock().format_macos_bar(ru);
        let battery = read_battery_widget().and_then(|b| b.battery_percent);
        let tag = read_keyboard_layout().short_tag;
        if !self.layout_tag.is_empty() && self.layout_tag != tag {
            self.island
                .notify(Notice::Layout(tag.clone()), Instant::now());
        }
        self.needs_redraw |= self.active_app != app
            || self.clock_text != clock
            || self.battery_pct != battery
            || self.layout_tag != tag;
        self.active_app = app;
        self.clock_text = clock;
        self.battery_pct = battery;
        self.layout_tag = tag;
        if self.needs_redraw {
            self.compute_zones();
        }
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
        desktops::place(&mut self.zones, self.shell_buttons);
        self.widgets.place(&mut self.zones);
        self.sync_tooltips();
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
                    self.hovering = false;
                    self.wheel = Default::default();
                    self.island.set_expanded(false);
                    self.popup = None;
                    if let Some(tips) = &self.tips {
                        tips.hide();
                    }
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

        self.sync_style(i18n, guard, rctx);
        let buttons = [
            guard.config.desktop_pill_enabled,
            guard.config.notifications_button_enabled,
        ];
        if self.shell_buttons != buttons {
            self.shell_buttons = buttons;
            self.compute_zones();
            self.needs_redraw = true;
        }
        if self.widgets.sync(&guard.config.widgets.note) {
            self.compute_zones();
            self.needs_redraw = true;
        }
        if self.tray_count != guard.tray_icon_count {
            self.tray_count = guard.tray_icon_count;
            self.compute_zones();
            self.needs_redraw = true;
        }
        let desktops = win_platform::virtual_desktop::snapshot();
        if self.desktops != desktops {
            self.desktops = desktops;
            self.needs_redraw = true;
        }
        while let Ok(ev) = self.ev_rx.try_recv() {
            self.handle_event(ev, &mut actions, i18n, &guard.config);
        }
        self.hovering = self.hover_pill.step(dt);
        if self.hovering {
            self.needs_redraw = true;
        }

        self.poll_on_event(i18n, guard.config.perf_hud_enabled);
        if !smoke_test {
            self.observe_signals(guard.master_audio);
        }
        self.step_island(Instant::now(), dt, guard);
        if !smoke_test {
            self.tick_popup(dt, guard, rctx, i18n, &mut actions);
        }
        if rctx.refresh_backdrop(&self.host, &mut self.capture, self.bounds, guard) {
            self.needs_redraw = true;
        }
        self.needs_redraw |= self.contrast.map.collect(&rctx.gpu);
        self.needs_redraw |= self.audio_due(guard);
        if self.needs_redraw {
            self.needs_redraw = false;
            self.render(time_sec, theme, guard, rctx, i18n);
        }
        actions
    }

    fn sync_style(&mut self, i18n: &I18nService, guard: &mut VelorAppState, rctx: &RenderContext) {
        if self.last_theme_id
            != *guard
                .runtime_theme
                .as_ref()
                .unwrap_or(&guard.config.active_theme)
            || self.last_locale != i18n.active_locale()
            || self.last_transparent != guard.config.top_bar_transparent
        {
            self.last_theme_id = guard
                .runtime_theme
                .clone()
                .unwrap_or_else(|| guard.config.active_theme.clone());
            self.last_locale = i18n.active_locale().to_owned();
            self.tip_labels = [
                "notifications-title",
                "topbar-desktops-tip",
                "widget-note",
                "topbar-search-tip",
                "topbar-cc-tip",
            ]
            .map(|key| i18n.text(key));
            self.desktop_label = i18n.text("top-desktop");
            self.file_label = i18n.text("topbar-file");
            self.view_label = i18n.text("topbar-view");
            self.win_label = i18n.text("topbar-windows");
            self.needs_redraw = true;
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
    }

    fn render(
        &mut self,
        time_sec: f32,
        theme: &ThemeConfig,
        guard: &VelorAppState,
        rctx: &mut RenderContext,
        i18n: &I18nService,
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
        self.contrast
            .prepare(&rctx.gpu, self.capture.as_ref(), guard, bar_tint);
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
        self.compose(time_sec, theme, guard, rctx, i18n);
        #[cfg(all(test, debug_assertions))]
        frames::capture(self, rctx);
        #[cfg(all(test, debug_assertions))]
        crate::popup_frames::capture(&self.dcomp, rctx);
        let _ = self.dcomp.present_immediate();
    }

    pub fn refresh_static_capture(&mut self, gpu: &GpuDevice, guard: &mut VelorAppState) {
        if let Some(ref mut cap) = self.capture {
            capture_static_roi(self.bounds, self.mon_bounds, cap, gpu, guard);
            self.needs_redraw = true;
        }
    }
}
mod header;
mod overlay;
