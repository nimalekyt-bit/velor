use config::ThemeConfig;
use core_types::{LayoutMode, MaterialKind, MonitorInfo, PhysicalRect, TaskbarMode};
use i18n::I18nService;
use physics::Spring;
use render_engine::DCompSurface;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use std::sync::mpsc::Receiver;
use tray_widgets::audio_mixer::{read_master_audio, set_master_volume};
use tray_widgets::network::read_network_status;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::control_center_ui::{CC_H_DIP, CC_W_DIP, CcDrawCtx, build_control_center_cmds};
use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{
    FLOATING_SHADOW_PAD, GlassPanelParams, offset_overlay_cmds, render_glass_panel,
};
use crate::ipc_handler::load_active_theme;
use crate::state::VelorAppState;

pub struct ControlCenterPopup {
    host: HostWindow,
    ev_rx: Receiver<HostWindowEvent>,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    bounds: PhysicalRect,
    scale: f32,
    open_spring: Spring,
    closing: bool,
    dragging_slider: bool,
    settings_hovered: bool,
    volume: f32,
    net_online: bool,
    desktop_hidden: bool,
}

impl ControlCenterPopup {
    pub fn open(
        mon: &MonitorInfo,
        _theme: &ThemeConfig,
        guard: &mut VelorAppState,
        rctx: &RenderContext,
    ) -> Result<Self, String> {
        let scale = mon.scale_factor().factor();
        let w_px = (CC_W_DIP * scale).round() as i32;
        let h_px = (CC_H_DIP * scale).round() as i32;
        let pad_px = (FLOATING_SHADOW_PAD * scale).round() as i32;
        let inner_left = (mon.bounds.right - w_px - (12.0 * scale) as i32).max(mon.bounds.left + 8);
        let inner_top = mon.bounds.top + (34.0 * scale) as i32;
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
        if !rctx.use_capture
            && let Some(ref mut cap) = capture
        {
            capture_static_roi(bounds, mon.bounds, cap, &rctx.gpu, guard);
        }
        host.show_activated();
        let mut open_spring = Spring::new(0.78);
        open_spring.set_target(1.0);
        let volume = read_master_audio().map_or(0.5, |a| a.volume_scalar);
        let net_online = read_network_status().connected;
        let desktop_hidden = !win_platform::desktop_icons::are_desktop_icons_visible();
        Ok(Self {
            host,
            ev_rx,
            dcomp,
            capture,
            bounds,
            scale,
            open_spring,
            closing: false,
            dragging_slider: false,
            settings_hovered: false,
            volume,
            net_online,
            desktop_hidden,
        })
    }

    pub fn update_and_render(
        &mut self,
        dt: f32,
        time_sec: f32,
        i18n: &I18nService,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
        rctx: &mut RenderContext,
    ) -> bool {
        while let Ok(ev) = self.ev_rx.try_recv() {
            match ev {
                HostWindowEvent::LeftDown(px, py) => {
                    let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    if (192.0..=228.0).contains(&ly) && (22.0..=CC_W_DIP - 22.0).contains(&lx) {
                        self.dragging_slider = true;
                        self.update_volume_from_x(lx);
                    }
                }
                HostWindowEvent::CursorMoved(px, py) => {
                    let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    self.settings_hovered =
                        (244.0..=282.0).contains(&ly) && (14.0..=CC_W_DIP - 14.0).contains(&lx);
                    if self.dragging_slider {
                        self.update_volume_from_x(lx);
                    }
                }
                HostWindowEvent::CursorLeft => self.settings_hovered = false,
                HostWindowEvent::LeftClick(px, py) => {
                    let was_slider = self.dragging_slider;
                    self.dragging_slider = false;
                    if !was_slider {
                        self.handle_click(
                            px as f32 / self.scale - FLOATING_SHADOW_PAD,
                            py as f32 / self.scale - FLOATING_SHADOW_PAD,
                            guard,
                            theme,
                        );
                    }
                }
                HostWindowEvent::FocusLost | HostWindowEvent::Closed => self.closing = true,
                _ => {}
            }
        }
        let target = if self.closing { 0.0 } else { 1.0 };
        self.open_spring.set_target(target);
        self.open_spring
            .step(dt, guard.config.animation_preset.tuning().into());
        if self.closing && self.open_spring.value <= 0.12 {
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

    fn update_volume_from_x(&mut self, lx: f32) {
        let ratio = ((lx - 26.0) / (CC_W_DIP - 52.0)).clamp(0.0, 1.0);
        self.volume = set_master_volume(ratio).map_or(ratio, |a| a.volume_scalar);
    }

    fn handle_click(
        &mut self,
        lx: f32,
        ly: f32,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
    ) {
        if (14.0..=160.0).contains(&lx) {
            if (62.0..=110.0).contains(&ly) {
                guard.config.game_guard.enabled = !guard.config.game_guard.enabled;
                guard.config_dirty = true;
            } else if (110.0..=158.0).contains(&ly) {
                let next = if guard.config.taskbar_mode == TaskbarMode::ReplaceWindows {
                    let _ = win_platform::taskbar_hider::restore_explorer_taskbar();
                    TaskbarMode::KeepWindows
                } else {
                    guard.config.layout = LayoutMode::DualBar;
                    let _ = win_platform::taskbar_hider::hide_explorer_taskbar();
                    TaskbarMode::ReplaceWindows
                };
                guard.config.taskbar_mode = next;
                guard.config_dirty = true;
            }
        } else if (168.0..=314.0).contains(&lx) {
            if (14.0..=82.0).contains(&ly) {
                let ids = ThemeConfig::builtin_ids();
                let cur = ids
                    .iter()
                    .position(|&id| id == guard.config.active_theme)
                    .unwrap_or(0);
                guard.config.active_theme = ids[(cur + 1) % ids.len()].to_owned();
                *theme = load_active_theme(&guard.config, guard.safe_mode);
                guard.backdrop_refresh_requested = true;
                guard.config_dirty = true;
            } else if (90.0..=158.0).contains(&ly)
                && win_platform::desktop_icons::toggle_desktop_icons()
            {
                self.desktop_hidden = !self.desktop_hidden;
            }
        } else if (244.0..=282.0).contains(&ly) && (14.0..=CC_W_DIP - 14.0).contains(&lx) {
            guard.open_settings_requested = true;
            self.closing = true;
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
        let alpha = self.open_spring.value.clamp(0.0, 1.0);
        let dark = theme.tint_color[0] < 0.45;
        let tint = if dark {
            [0.07, 0.09, 0.14, 0.54]
        } else {
            [0.95, 0.96, 0.99, 0.74]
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
                corner_radius_dip: 18.0,
                squircle_power: 3.0,
                refraction_ior: 1.06,
                chromatic_aberration: 0.0,
                specular_strength: 0.22,
                tint_color: tint,
                rim_color: [1.0, 1.0, 1.0, 0.20],
                size_k: 0.91 + 0.09 * alpha,
                alpha,
                time_sec,
            },
            rctx,
        );
        self.draw_overlay(alpha, i18n, guard, theme, rctx);
        let _ = self.dcomp.present();
    }

    fn draw_overlay(
        &self,
        alpha: f32,
        i18n: &I18nService,
        guard: &VelorAppState,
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
        let ac = [
            theme.accent_color[0],
            theme.accent_color[1],
            theme.accent_color[2],
            0.94 * alpha,
        ];
        let ctx = CcDrawCtx {
            s,
            alpha,
            card: [1.0, 1.0, 1.0, 0.075 * alpha],
            border: [1.0, 1.0, 1.0, 0.10 * alpha],
            ac,
            fg,
            sub,
            net_online: self.net_online,
            desktop_hidden: self.desktop_hidden,
            settings_hovered: self.settings_hovered,
            volume: self.volume,
            i18n,
            guard,
            theme,
        };
        let mut cmds = build_control_center_cmds(&ctx);
        offset_overlay_cmds(&mut cmds, FLOATING_SHADOW_PAD * s, FLOATING_SHADOW_PAD * s);
        overlay.draw_on_surface(&surface, &cmds);
    }
}
