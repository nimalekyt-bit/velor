use config::ThemeConfig;
use core_types::{MaterialKind, MonitorInfo, PhysicalRect, TaskbarMode};
use i18n::I18nService;
use physics::Spring;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::{DCompSurface, OverlayDrawCmd, OverlayTextAlign};
use std::path::Path;
use std::sync::mpsc::Receiver;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::control_center_anim::{new_bloom_spring, step_popup_bloom};
use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{
    FLOATING_SHADOW_PAD, GlassPanelParams, offset_overlay_cmds, render_glass_panel_with_icons,
};
use crate::ipc_handler::load_active_theme;
use crate::settings_theme_cards::is_dark_luma;
use crate::state::VelorAppState;

const WIN_W: f32 = 540.0;
const WIN_H: f32 = 430.0;
const STYLE_IDS: &[&str] = &[
    "liquid_glass_dark",
    "liquid_glass_light",
    "macos_frosted",
    "oled_stealth",
];

pub struct OnboardingWindow {
    host: HostWindow,
    ev_rx: Receiver<HostWindowEvent>,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    scale: f32,
    open_spring: Spring,
    closing: bool,
    needs_redraw: bool,
}

impl OnboardingWindow {
    pub fn open(
        mon: &MonitorInfo,
        guard: &mut VelorAppState,
        rctx: &RenderContext,
    ) -> Result<Self, String> {
        let scale = mon.scale_factor().factor();
        let w_px = (WIN_W * scale).round() as i32;
        let h_px = (WIN_H * scale).round() as i32;
        let pad_px = (FLOATING_SHADOW_PAD * scale).round() as i32;
        let left = mon.bounds.left + (mon.bounds.width() - w_px) / 2;
        let top = mon.bounds.top + (mon.bounds.height() - h_px) / 2;
        let bounds = PhysicalRect {
            left: left - pad_px,
            top: top - pad_px,
            right: left + w_px + pad_px,
            bottom: top + h_px + pad_px,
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
        Ok(Self {
            host,
            ev_rx,
            dcomp,
            capture,
            scale,
            open_spring: new_bloom_spring(),
            closing: false,
            needs_redraw: true,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_and_render(
        &mut self,
        dt: f32,
        time_sec: f32,
        locales_dir: &Path,
        i18n: &mut I18nService,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
        rctx: &mut RenderContext,
    ) -> bool {
        let had_ev = self.drain_events(locales_dir, i18n, guard, theme);
        let anim = step_popup_bloom(
            &mut self.open_spring,
            self.closing,
            dt,
            guard.config.animation_preset,
        );
        if self.closing && self.open_spring.value <= 0.025 {
            self.host.hide();
            return true;
        }
        if self.needs_redraw || had_ev || anim {
            self.needs_redraw = false;
            self.render(time_sec, i18n, guard, theme, rctx);
        }
        false
    }

    fn drain_events(
        &mut self,
        locales_dir: &Path,
        i18n: &mut I18nService,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
    ) -> bool {
        let mut any = false;
        while let Ok(ev) = self.ev_rx.try_recv() {
            any = true;
            match ev {
                HostWindowEvent::LeftClick(px, py) => {
                    let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    self.handle_click(lx, ly, locales_dir, i18n, guard, theme);
                }
                HostWindowEvent::Closed => {
                    guard.config.onboarding_completed = true;
                    guard.config_dirty = true;
                    self.closing = true;
                }
                _ => {}
            }
        }
        any
    }

    fn handle_click(
        &mut self,
        lx: f32,
        ly: f32,
        locales_dir: &Path,
        i18n: &mut I18nService,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
    ) {
        if (14.0..=32.0).contains(&ly) && (14.0..=34.0).contains(&lx) {
            guard.config.onboarding_completed = true;
            guard.config_dirty = true;
            self.closing = true;
            return;
        }
        if (114.0..=148.0).contains(&ly) && (32.0..=WIN_W - 32.0).contains(&lx) {
            let cell = (WIN_W - 64.0) / 3.0;
            let idx = ((lx - 32.0) / cell) as usize;
            let loc = match idx {
                0 => "ru",
                1 => "en",
                _ => "auto",
            };
            guard.config.locale = loc.to_owned();
            *i18n = I18nService::new(loc, Some(locales_dir));
            guard.recycle_bin_title = i18n.text("tray-recycle-bin");
            guard.downloads_title = i18n.text("stack-downloads");
            guard.drop_hint_label = i18n.text("dock-drop-add");
            guard.refresh_apps();
            guard.config_dirty = true;
            return;
        }
        if (178.0..=258.0).contains(&ly) && (32.0..=WIN_W - 32.0).contains(&lx) {
            let col = ((lx - 32.0) / 122.0) as usize;
            if let Some(&id) = STYLE_IDS.get(col) {
                guard.config.active_theme = id.to_owned();
                *theme = load_active_theme(&guard.config, guard.safe_mode);
                guard.backdrop_refresh_requested = true;
                guard.config_dirty = true;
            }
            return;
        }
        if (286.0..=328.0).contains(&ly) && (32.0..=WIN_W - 32.0).contains(&lx) {
            let mode = if lx < WIN_W * 0.5 {
                TaskbarMode::ReplaceWindows
            } else {
                TaskbarMode::KeepWindows
            };
            guard.config.taskbar_mode = mode;
            guard.config_dirty = true;
            return;
        }
        if (356.0..=400.0).contains(&ly) && (140.0..=WIN_W - 140.0).contains(&lx) {
            guard.config.onboarding_completed = true;
            guard.config_dirty = true;
            if guard.config.taskbar_mode == TaskbarMode::ReplaceWindows {
                let _ = win_platform::taskbar_hider::hide_explorer_taskbar();
            }
            self.closing = true;
        }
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
        let dark = is_dark_luma(theme.tint_color);
        let tint = if dark {
            [0.06, 0.08, 0.14, 0.68]
        } else {
            [0.92, 0.94, 0.98, 0.78]
        };
        render_glass_panel_with_icons(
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
                specular_strength: 0.24,
                tint_color: tint,
                rim_color: [1.0, 1.0, 1.0, 0.22],
                size_k: 0.90 + 0.10 * alpha,
                alpha,
                time_sec,
            },
            &[],
            &rctx.gpu,
            &mut rctx.render_engine,
        );
        self.draw_overlay(alpha, dark, i18n, guard, rctx);
        let _ = self.dcomp.present_immediate();
    }

    fn draw_overlay(
        &self,
        alpha: f32,
        dark: bool,
        i18n: &I18nService,
        guard: &VelorAppState,
        rctx: &RenderContext,
    ) {
        let Some(ref overlay) = rctx.overlay else {
            return;
        };
        let Ok(surface) = self.dcomp.backbuffer_surface() else {
            return;
        };
        let s = self.scale;
        let fg = if dark {
            [0.96, 0.98, 1.0, alpha]
        } else {
            [0.09, 0.11, 0.15, alpha]
        };
        let sub = [fg[0], fg[1], fg[2], 0.68 * alpha];
        let mut cmds = vec![
            OverlayDrawCmd::Circle {
                cx: 22.0 * s,
                cy: 22.0 * s,
                r: 6.0 * s,
                fill: [1.0, 0.37, 0.34, alpha],
            },
            OverlayDrawCmd::Text {
                text: i18n.text("onboarding-title"),
                x: 32.0 * s,
                y: 34.0 * s,
                w: (WIN_W - 64.0) * s,
                h: 32.0 * s,
                color: fg,
                size_px: 23.0 * s,
                bold: true,
                align: OverlayTextAlign::Center,
            },
            OverlayDrawCmd::Text {
                text: i18n.text("onboarding-subtitle"),
                x: 42.0 * s,
                y: 68.0 * s,
                w: (WIN_W - 84.0) * s,
                h: 32.0 * s,
                color: sub,
                size_px: 12.6 * s,
                bold: false,
                align: OverlayTextAlign::Center,
            },
        ];
        push_onboarding_controls(s, alpha, dark, fg, i18n, guard, &mut cmds);
        let pad_px = FLOATING_SHADOW_PAD * s;
        offset_overlay_cmds(&mut cmds, pad_px, pad_px);
        overlay.draw_on_surface(&surface, &cmds);
    }
}

fn push_onboarding_controls(
    s: f32,
    alpha: f32,
    dark: bool,
    fg: [f32; 4],
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let card_bg = if dark {
        [1.0, 1.0, 1.0, 0.08 * alpha]
    } else {
        [0.0, 0.0, 0.0, 0.06 * alpha]
    };
    let blue = [0.04, 0.48, 1.0, 0.96 * alpha];
    push_onboarding_lang_and_styles(s, alpha, card_bg, blue, fg, guard, cmds);
    push_onboarding_mode_and_cta(s, alpha, card_bg, blue, fg, i18n, guard, cmds);
}

#[allow(clippy::too_many_arguments)]
fn push_onboarding_lang_and_styles(
    s: f32,
    alpha: f32,
    card_bg: [f32; 4],
    blue: [f32; 4],
    fg: [f32; 4],
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let cell_w = (WIN_W - 64.0) / 3.0;
    let langs = [("Русский", "ru"), ("English", "en"), ("Auto", "auto")];
    for (i, (label, code)) in langs.iter().enumerate() {
        let active = guard.config.locale == *code;
        let x = 32.0 + i as f32 * cell_w + 3.0;
        cmds.extend([
            OverlayDrawCmd::RoundedPill {
                x: x * s,
                y: 114.0 * s,
                w: (cell_w - 6.0) * s,
                h: 34.0 * s,
                radius: 9.0 * s,
                fill: if active { blue } else { card_bg },
                border: [1.0, 1.0, 1.0, 0.14 * alpha],
            },
            OverlayDrawCmd::Text {
                text: (*label).to_owned(),
                x: x * s,
                y: 114.0 * s,
                w: (cell_w - 6.0) * s,
                h: 34.0 * s,
                color: if active { [1.0, 1.0, 1.0, alpha] } else { fg },
                size_px: 12.6 * s,
                bold: active,
                align: OverlayTextAlign::Center,
            },
        ]);
    }
    let names = ["Glass Dark", "Glass Light", "Frosted", "OLED"];
    for (i, &id) in STYLE_IDS.iter().enumerate() {
        let x = 32.0 + i as f32 * 122.0;
        let active = guard.config.active_theme == id;
        let swatch = ThemeConfig::builtin(id).map_or([0.1, 0.14, 0.22, 1.0], |t| t.tint_color);
        let text_col = if id == "liquid_glass_light" {
            [0.08, 0.10, 0.14, alpha]
        } else {
            [0.98, 0.99, 1.0, alpha]
        };
        let border = if active {
            blue
        } else {
            [1.0, 1.0, 1.0, 0.22 * alpha]
        };
        cmds.extend([
            OverlayDrawCmd::RoundedPill {
                x: x * s,
                y: 178.0 * s,
                w: 110.0 * s,
                h: 76.0 * s,
                radius: 12.0 * s,
                fill: [swatch[0], swatch[1], swatch[2], 0.90 * alpha],
                border,
            },
            OverlayDrawCmd::Text {
                text: names[i].to_owned(),
                x: x * s,
                y: 230.0 * s,
                w: 110.0 * s,
                h: 22.0 * s,
                color: text_col,
                size_px: 11.2 * s,
                bold: active,
                align: OverlayTextAlign::Center,
            },
        ]);
    }
}

#[allow(clippy::too_many_arguments)]
fn push_onboarding_mode_and_cta(
    s: f32,
    alpha: f32,
    card_bg: [f32; 4],
    blue: [f32; 4],
    fg: [f32; 4],
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let modes = [
        (i18n.text("cc-replace-taskbar"), TaskbarMode::ReplaceWindows),
        (i18n.text("taskbar-mode-keep"), TaskbarMode::KeepWindows),
    ];
    for (i, (label, mode)) in modes.into_iter().enumerate() {
        let active = guard.config.taskbar_mode == mode;
        let w = (WIN_W - 76.0) * 0.5;
        let x = 32.0 + i as f32 * (w + 12.0);
        cmds.extend([
            OverlayDrawCmd::RoundedPill {
                x: x * s,
                y: 286.0 * s,
                w: w * s,
                h: 40.0 * s,
                radius: 10.0 * s,
                fill: if active { blue } else { card_bg },
                border: [1.0, 1.0, 1.0, 0.14 * alpha],
            },
            OverlayDrawCmd::Text {
                text: label,
                x: (x + 8.0) * s,
                y: 286.0 * s,
                w: (w - 16.0) * s,
                h: 40.0 * s,
                color: if active { [1.0, 1.0, 1.0, alpha] } else { fg },
                size_px: 11.8 * s,
                bold: active,
                align: OverlayTextAlign::Center,
            },
        ]);
    }
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: 140.0 * s,
            y: 356.0 * s,
            w: (WIN_W - 280.0) * s,
            h: 44.0 * s,
            radius: 12.0 * s,
            fill: blue,
            border: [1.0, 1.0, 1.0, 0.30 * alpha],
        },
        OverlayDrawCmd::Text {
            text: i18n.text("onboarding-start"),
            x: 140.0 * s,
            y: 356.0 * s,
            w: (WIN_W - 280.0) * s,
            h: 44.0 * s,
            color: [1.0, 1.0, 1.0, alpha],
            size_px: 14.0 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        },
    ]);
}
