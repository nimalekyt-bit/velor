use config::ThemeConfig;
use core_types::{LayoutMode, MonitorInfo, PhysicalRect, TaskbarMode};
use i18n::I18nService;
use physics::Spring;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::{DCompSurface, OverlayDrawCmd, OverlayTextAlign};
use std::sync::mpsc::Receiver;
use tray_widgets::audio_mixer::{read_master_audio, set_master_volume};
use tray_widgets::network::read_network_status;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{GlassPanelParams, render_glass_panel};
use crate::ipc_handler::load_active_theme;
use crate::state::VelorAppState;

const CC_W_DIP: f32 = 316.0;
const CC_H_DIP: f32 = 264.0;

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
        theme: &ThemeConfig,
        guard: &mut VelorAppState,
        rctx: &RenderContext,
    ) -> Result<Self, String> {
        let _ = theme;
        let scale = mon.scale_factor().factor();
        let w_px = (CC_W_DIP * scale).round() as i32;
        let h_px = (CC_H_DIP * scale).round() as i32;
        let left = (mon.bounds.right - w_px - (12.0 * scale) as i32).max(mon.bounds.left + 8);
        let top = mon.bounds.top + (38.0 * scale) as i32;
        let bounds = PhysicalRect {
            left,
            top,
            right: left + w_px,
            bottom: top + h_px,
        };
        let (tx, ev_rx) = std::sync::mpsc::channel();
        let host = HostWindow::create_popup(bounds, rctx.use_capture, tx)?;
        let dcomp = DCompSurface::create(&rctx.gpu.device, host.hwnd(), bounds)?;
        let mut capture =
            DesktopCaptureRoi::new(&rctx.gpu.device, w_px.max(1) as u32, h_px.max(1) as u32).ok();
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
                    let lx = px as f32 / self.scale;
                    let ly = py as f32 / self.scale;
                    if (148.0..=204.0).contains(&ly) && (16.0..=CC_W_DIP - 16.0).contains(&lx) {
                        self.dragging_slider = true;
                        self.update_volume_from_x(lx);
                    }
                }
                HostWindowEvent::CursorMoved(px, _) if self.dragging_slider => {
                    self.update_volume_from_x(px as f32 / self.scale);
                }
                HostWindowEvent::LeftClick(px, py) => {
                    let was_slider = self.dragging_slider;
                    self.dragging_slider = false;
                    if !was_slider {
                        self.handle_click(
                            px as f32 / self.scale,
                            py as f32 / self.scale,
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
        if (44.0..=92.0).contains(&ly) && (160.0..=300.0).contains(&lx) {
            guard.config.game_guard.enabled = !guard.config.game_guard.enabled;
            guard.config_dirty = true;
        } else if (98.0..=142.0).contains(&ly) && (16.0..=154.0).contains(&lx) {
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
        } else if (98.0..=142.0).contains(&ly) && (160.0..=300.0).contains(&lx) {
            let ids = ThemeConfig::builtin_ids();
            let cur = ids
                .iter()
                .position(|&id| id == guard.config.active_theme)
                .unwrap_or(0);
            guard.config.active_theme = ids[(cur + 1) % ids.len()].to_owned();
            *theme = load_active_theme(&guard.config, guard.safe_mode);
            guard.config_dirty = true;
        } else if (214.0..=250.0).contains(&ly) && (16.0..=CC_W_DIP - 16.0).contains(&lx) {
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
        render_glass_panel(
            GlassPanelParams {
                dcomp: &self.dcomp,
                capture: self.capture.as_ref(),
                theme,
                background_luma: guard.background_luma,
                scale: self.scale,
                corner_radius_dip: 18.0,
                squircle_power: 3.0,
                refraction_ior: theme.refraction_ior,
                chromatic_aberration: theme.chromatic_aberration * 0.5,
                specular_strength: theme.specular_strength,
                tint_color: theme.tint_color,
                rim_color: theme.rim_color,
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
        let fg = if theme.tint_color[0] < 0.45 {
            [0.96, 0.98, 1.0, alpha]
        } else {
            [0.08, 0.10, 0.14, alpha]
        };
        let ac = [
            theme.accent_color[0],
            theme.accent_color[1],
            theme.accent_color[2],
            0.85 * alpha,
        ];
        let idle = [1.0, 1.0, 1.0, 0.10 * alpha];
        let border = [1.0, 1.0, 1.0, 0.22 * alpha];

        let mut cmds = Vec::new();
        self.push_cc_cards(
            &mut cmds, s, alpha, idle, border, ac, fg, i18n, guard, theme,
        );
        self.push_cc_slider(&mut cmds, s, alpha, idle, border, ac, fg, i18n);
        push_cc_tile(
            &mut cmds,
            s,
            [16.0, 214.0, CC_W_DIP - 32.0, 36.0],
            idle,
            border,
            fg,
            i18n.text("menu-settings"),
        );
        overlay.draw_on_surface(&surface, &cmds);
    }

    #[allow(clippy::too_many_arguments)]
    fn push_cc_cards(
        &self,
        cmds: &mut Vec<OverlayDrawCmd>,
        s: f32,
        alpha: f32,
        idle: [f32; 4],
        border: [f32; 4],
        ac: [f32; 4],
        fg: [f32; 4],
        i18n: &I18nService,
        guard: &VelorAppState,
        theme: &ThemeConfig,
    ) {
        let _ = alpha;
        let net_txt = i18n.text(if self.net_online {
            "cc-online"
        } else {
            "cc-offline"
        });
        let rep = guard.config.taskbar_mode == TaskbarMode::ReplaceWindows;
        cmds.push(OverlayDrawCmd::Text {
            text: i18n.text("cc-title"),
            x: 16.0 * s,
            y: 12.0 * s,
            w: 240.0 * s,
            h: 24.0 * s,
            color: fg,
            size_px: 13.5 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        });
        push_cc_tile(
            cmds,
            s,
            [16.0, 44.0, 138.0, 46.0],
            if self.net_online { ac } else { idle },
            border,
            fg,
            net_txt,
        );
        push_cc_tile(
            cmds,
            s,
            [160.0, 44.0, 140.0, 46.0],
            if guard.config.game_guard.enabled {
                ac
            } else {
                idle
            },
            border,
            fg,
            i18n.text("cc-game-guard"),
        );
        push_cc_tile(
            cmds,
            s,
            [16.0, 98.0, 138.0, 44.0],
            if rep { ac } else { idle },
            border,
            fg,
            i18n.text("cc-replace-taskbar"),
        );
        push_cc_tile(
            cmds,
            s,
            [160.0, 98.0, 140.0, 44.0],
            idle,
            border,
            fg,
            theme.name.clone(),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn push_cc_slider(
        &self,
        cmds: &mut Vec<OverlayDrawCmd>,
        s: f32,
        alpha: f32,
        idle: [f32; 4],
        border: [f32; 4],
        ac: [f32; 4],
        fg: [f32; 4],
        i18n: &I18nService,
    ) {
        let slider_w = (CC_W_DIP - 52.0) * s;
        let fill_w = (slider_w * self.volume).max(6.0 * s);
        cmds.extend([
            OverlayDrawCmd::RoundedPill {
                x: 16.0 * s,
                y: 150.0 * s,
                w: (CC_W_DIP - 32.0) * s,
                h: 52.0 * s,
                radius: 12.0 * s,
                fill: idle,
                border,
            },
            OverlayDrawCmd::Text {
                text: format!(
                    "{}  {}%",
                    i18n.text("cc-sound"),
                    (self.volume * 100.0).round() as i32
                ),
                x: 26.0 * s,
                y: 154.0 * s,
                w: 180.0 * s,
                h: 20.0 * s,
                color: fg,
                size_px: 11.5 * s,
                bold: false,
                align: OverlayTextAlign::Left,
            },
            OverlayDrawCmd::RoundedPill {
                x: 26.0 * s,
                y: 180.0 * s,
                w: slider_w,
                h: 6.0 * s,
                radius: 3.0 * s,
                fill: [1.0, 1.0, 1.0, 0.20 * alpha],
                border: [0.0; 4],
            },
            OverlayDrawCmd::RoundedPill {
                x: 26.0 * s,
                y: 180.0 * s,
                w: fill_w,
                h: 6.0 * s,
                radius: 3.0 * s,
                fill: ac,
                border: [0.0; 4],
            },
            OverlayDrawCmd::Circle {
                cx: 26.0 * s + fill_w,
                cy: 183.0 * s,
                r: 7.5 * s,
                fill: [1.0, 1.0, 1.0, alpha],
            },
        ]);
    }
}

fn push_cc_tile(
    cmds: &mut Vec<OverlayDrawCmd>,
    s: f32,
    r: [f32; 4],
    fill: [f32; 4],
    border: [f32; 4],
    fg: [f32; 4],
    text: String,
) {
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: r[0] * s,
        y: r[1] * s,
        w: r[2] * s,
        h: r[3] * s,
        radius: 11.0 * s,
        fill,
        border,
    });
    cmds.push(OverlayDrawCmd::Text {
        text,
        x: (r[0] + 6.0) * s,
        y: r[1] * s,
        w: (r[2] - 12.0) * s,
        h: r[3] * s,
        color: fg,
        size_px: 11.8 * s,
        bold: true,
        align: OverlayTextAlign::Center,
    });
}
