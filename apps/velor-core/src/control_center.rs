use config::ThemeConfig;
use core_types::{LayoutMode, MaterialKind, MonitorInfo, PhysicalRect, TaskbarMode};
use i18n::I18nService;
use physics::Spring;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::{DCompSurface, OverlayDrawCmd, OverlayTextAlign};
use std::sync::mpsc::Receiver;
use tray_widgets::audio_mixer::{read_master_audio, set_master_volume};
use tray_widgets::network::read_network_status;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{
    FLOATING_SHADOW_PAD, GlassPanelParams, offset_overlay_cmds, render_glass_panel,
};
use crate::ipc_handler::load_active_theme;
use crate::macos_icons::{push_badge_tile, push_speaker_icon, push_wifi_icon};
use crate::state::VelorAppState;

const CC_W_DIP: f32 = 330.0;
const CC_H_DIP: f32 = 282.0;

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
    volume: f32,
    net_online: bool,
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
        let inner_top = mon.bounds.top + (38.0 * scale) as i32;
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
            capture_static_roi(bounds, cap, &rctx.gpu, guard);
        }
        host.show_activated();
        let mut open_spring = Spring::new(0.78);
        open_spring.set_target(1.0);
        let volume = read_master_audio().map_or(0.5, |a| a.volume_scalar);
        let net_online = read_network_status().connected;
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
            volume,
            net_online,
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
                    if (154.0..=220.0).contains(&ly) && (16.0..=CC_W_DIP - 16.0).contains(&lx) {
                        self.dragging_slider = true;
                        self.update_volume_from_x(lx);
                    }
                }
                HostWindowEvent::CursorMoved(px, _) if self.dragging_slider => {
                    self.update_volume_from_x(px as f32 / self.scale - FLOATING_SHADOW_PAD);
                }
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
        if (42.0..=94.0).contains(&ly) && (168.0..=CC_W_DIP - 16.0).contains(&lx) {
            guard.config.game_guard.enabled = !guard.config.game_guard.enabled;
            guard.config_dirty = true;
        } else if (100.0..=150.0).contains(&ly) && (16.0..=162.0).contains(&lx) {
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
        } else if (100.0..=150.0).contains(&ly) && (168.0..=CC_W_DIP - 16.0).contains(&lx) {
            let ids = ThemeConfig::builtin_ids();
            let cur = ids
                .iter()
                .position(|&id| id == guard.config.active_theme)
                .unwrap_or(0);
            guard.config.active_theme = ids[(cur + 1) % ids.len()].to_owned();
            *theme = load_active_theme(&guard.config, guard.safe_mode);
            guard.config_dirty = true;
        } else if (230.0..=268.0).contains(&ly) && (16.0..=CC_W_DIP - 16.0).contains(&lx) {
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
            [0.09, 0.11, 0.16, 0.80]
        } else {
            [0.94, 0.96, 0.99, 0.86]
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
                specular_strength: 0.25,
                tint_color: tint,
                rim_color: [1.0, 1.0, 1.0, 0.26],
                size_k: 0.90 + 0.10 * alpha,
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
            0.90 * alpha,
        ];
        let card = [1.0, 1.0, 1.0, 0.09 * alpha];
        let border = [1.0, 1.0, 1.0, 0.16 * alpha];

        let mut cmds = vec![OverlayDrawCmd::Text {
            text: i18n.text("cc-title"),
            x: 18.0 * s,
            y: 12.0 * s,
            w: 260.0 * s,
            h: 24.0 * s,
            color: fg,
            size_px: 14.0 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        }];
        self.push_cc_tiles(
            &mut cmds, s, alpha, card, border, ac, fg, sub, i18n, guard, theme,
        );
        self.push_cc_slider(&mut cmds, s, alpha, card, border, ac, fg, i18n);
        cmds.extend([
            OverlayDrawCmd::RoundedPill {
                x: 16.0 * s,
                y: 230.0 * s,
                w: (CC_W_DIP - 32.0) * s,
                h: 36.0 * s,
                radius: 10.0 * s,
                fill: card,
                border,
            },
            OverlayDrawCmd::Text {
                text: i18n.text("menu-settings"),
                x: 24.0 * s,
                y: 230.0 * s,
                w: (CC_W_DIP - 48.0) * s,
                h: 36.0 * s,
                color: fg,
                size_px: 12.5 * s,
                bold: true,
                align: OverlayTextAlign::Center,
            },
        ]);
        offset_overlay_cmds(&mut cmds, FLOATING_SHADOW_PAD * s, FLOATING_SHADOW_PAD * s);
        overlay.draw_on_surface(&surface, &cmds);
    }

    #[allow(clippy::too_many_arguments)]
    fn push_cc_tiles(
        &self,
        cmds: &mut Vec<OverlayDrawCmd>,
        s: f32,
        alpha: f32,
        card: [f32; 4],
        border: [f32; 4],
        ac: [f32; 4],
        fg: [f32; 4],
        sub: [f32; 4],
        i18n: &I18nService,
        guard: &VelorAppState,
        theme: &ThemeConfig,
    ) {
        let rep = guard.config.taskbar_mode == TaskbarMode::ReplaceWindows;
        let net_sub = i18n.text(if self.net_online {
            "cc-online"
        } else {
            "cc-offline"
        });
        let gg_sub = i18n.text(if guard.config.game_guard.enabled {
            "cc-active"
        } else {
            "cc-off"
        });
        let rep_sub = i18n.text(if rep { "cc-hidden" } else { "cc-shown" });

        let tiles = [
            (
                [16.0, 42.0, 146.0, 50.0],
                self.net_online,
                i18n.text("cc-network"),
                net_sub,
            ),
            (
                [168.0, 42.0, 146.0, 50.0],
                guard.config.game_guard.enabled,
                i18n.text("cc-game-guard"),
                gg_sub,
            ),
            (
                [16.0, 100.0, 146.0, 50.0],
                rep,
                i18n.text("cc-taskbar-short"),
                rep_sub,
            ),
            (
                [168.0, 100.0, 146.0, 50.0],
                false,
                i18n.text("menu-theme"),
                theme.name.clone(),
            ),
        ];
        for (rect, active, title, subtitle) in tiles {
            push_badge_tile(
                cmds, s, rect, active, card, border, ac, fg, sub, title, subtitle,
            );
        }
        push_wifi_icon(34.0 * s, 67.0 * s, s * 0.9, self.net_online, fg, cmds);
        cmds.extend([
            OverlayDrawCmd::Text {
                text: "🎮".to_owned(),
                x: 174.0 * s,
                y: 55.0 * s,
                w: 24.0 * s,
                h: 24.0 * s,
                color: fg,
                size_px: 12.5 * s,
                bold: false,
                align: OverlayTextAlign::Center,
            },
            OverlayDrawCmd::Text {
                text: "⌘".to_owned(),
                x: 22.0 * s,
                y: 113.0 * s,
                w: 24.0 * s,
                h: 24.0 * s,
                color: fg,
                size_px: 13.0 * s,
                bold: true,
                align: OverlayTextAlign::Center,
            },
            OverlayDrawCmd::Circle {
                cx: 186.0 * s,
                cy: 125.0 * s,
                r: 7.0 * s,
                fill: [
                    theme.accent_color[0],
                    theme.accent_color[1],
                    theme.accent_color[2],
                    alpha,
                ],
            },
        ]);
    }

    #[allow(clippy::too_many_arguments)]
    fn push_cc_slider(
        &self,
        cmds: &mut Vec<OverlayDrawCmd>,
        s: f32,
        alpha: f32,
        card: [f32; 4],
        border: [f32; 4],
        _ac: [f32; 4],
        fg: [f32; 4],
        i18n: &I18nService,
    ) {
        let track_w = (CC_W_DIP - 56.0) * s;
        let fill_w = (track_w * self.volume).max(26.0 * s);
        cmds.extend([
            OverlayDrawCmd::RoundedPill {
                x: 16.0 * s,
                y: 158.0 * s,
                w: (CC_W_DIP - 32.0) * s,
                h: 64.0 * s,
                radius: 13.0 * s,
                fill: card,
                border,
            },
            OverlayDrawCmd::Text {
                text: format!(
                    "{}  {}%",
                    i18n.text("cc-sound"),
                    (self.volume * 100.0).round() as i32
                ),
                x: 28.0 * s,
                y: 162.0 * s,
                w: 220.0 * s,
                h: 20.0 * s,
                color: fg,
                size_px: 12.0 * s,
                bold: true,
                align: OverlayTextAlign::Left,
            },
            OverlayDrawCmd::RoundedPill {
                x: 28.0 * s,
                y: 186.0 * s,
                w: track_w,
                h: 26.0 * s,
                radius: 13.0 * s,
                fill: [1.0, 1.0, 1.0, 0.14 * alpha],
                border,
            },
            OverlayDrawCmd::RoundedPill {
                x: 28.0 * s,
                y: 186.0 * s,
                w: fill_w,
                h: 26.0 * s,
                radius: 13.0 * s,
                fill: [0.95, 0.97, 1.0, 0.88 * alpha],
                border: [0.0; 4],
            },
        ]);
        push_speaker_icon(
            42.0 * s,
            199.0 * s,
            s * 0.78,
            self.volume,
            false,
            [0.10, 0.12, 0.18, alpha],
            cmds,
        );
    }
}
