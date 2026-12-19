use config::ThemeConfig;
use core_types::{MaterialKind, MonitorInfo, PhysicalRect, TaskbarMode};
use i18n::I18nService;
use physics::Spring;
use render_engine::DCompSurface;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use std::path::Path;
use std::sync::mpsc::Receiver;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::control_center_anim::{new_bloom_spring, step_popup_bloom};
use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{
    FLOATING_SHADOW_PAD, GlassPanelParams, offset_overlay_cmds, render_glass_panel_with_icons,
};
use crate::ipc_handler::load_active_theme;
use crate::onboarding_ui::{OnboardingHover, STYLE_IDS, WIN_H, WIN_W, build_onboarding_cmds};
use crate::settings_theme_cards::is_dark_luma;
use crate::state::VelorAppState;

pub struct OnboardingWindow {
    host: HostWindow,
    ev_rx: Receiver<HostWindowEvent>,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    bounds: PhysicalRect,
    mon_bounds: PhysicalRect,
    backdrop_moved: bool,
    dragging_window: Option<(i32, i32)>,
    scale: f32,
    hover: OnboardingHover,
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
            bounds,
            mon_bounds: mon.bounds,
            backdrop_moved: false,
            dragging_window: None,
            scale,
            hover: OnboardingHover::default(),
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
        let mut anim = step_popup_bloom(
            &mut self.open_spring,
            self.closing,
            dt,
            guard.config.animation_preset,
        );
        if self.closing && self.open_spring.value <= 0.025 {
            self.host.hide();
            return true;
        }
        if self.backdrop_moved
            && !rctx.use_capture
            && let Some(ref mut cap) = self.capture
        {
            self.backdrop_moved = false;
            capture_static_roi(self.bounds, self.mon_bounds, cap, &rctx.gpu, guard);
            anim = true;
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
                HostWindowEvent::LeftDown(px, py) => {
                    let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    if (0.0..=72.0).contains(&ly) && !(10.0..=78.0).contains(&lx) {
                        self.dragging_window = Some((px, py));
                        self.host.set_mouse_capture(true);
                    }
                }
                HostWindowEvent::CursorMoved(px, py) => {
                    let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    self.update_hover(lx, ly);
                    if let Some((ox, oy)) = self.dragging_window {
                        let (w, h) = (self.bounds.width(), self.bounds.height());
                        self.bounds.left += px - ox;
                        self.bounds.top += py - oy;
                        self.bounds.right = self.bounds.left + w;
                        self.bounds.bottom = self.bounds.top + h;
                        self.host.move_to(self.bounds.left, self.bounds.top);
                        self.backdrop_moved = true;
                    }
                }
                HostWindowEvent::CursorLeft => self.hover = OnboardingHover::default(),
                HostWindowEvent::LeftClick(px, py) => {
                    self.host.set_mouse_capture(false);
                    if self.dragging_window.take().is_none() {
                        let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                        let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                        self.handle_click(lx, ly, locales_dir, i18n, guard, theme);
                    }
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

    fn update_hover(&mut self, lx: f32, ly: f32) {
        let cw = (WIN_W - 84.0) * 0.5;
        let bw = 264.0;
        let bx = (WIN_W - bw) * 0.5;
        self.hover = OnboardingHover {
            lights: (12.0..=76.0).contains(&lx) && (12.0..=34.0).contains(&ly),
            lang: (172.0..=208.0)
                .contains(&ly)
                .then(|| ((lx - 36.0) / ((WIN_W - 72.0) / 3.0)).floor())
                .filter(|&v| (0.0..3.0).contains(&v))
                .map(|v| v as usize),
            style: (238.0..=312.0)
                .contains(&ly)
                .then(|| {
                    (0..STYLE_IDS.len()).find(|&i| {
                        let sx = 36.0 + i as f32 * 144.0;
                        lx >= sx && lx <= sx + 135.0
                    })
                })
                .flatten(),
            mode: (364.0..=422.0)
                .contains(&ly)
                .then_some(if lx >= 36.0 && lx <= 36.0 + cw {
                    Some(0)
                } else if lx >= 48.0 + cw && lx <= 48.0 + cw * 2.0 {
                    Some(1)
                } else {
                    None
                })
                .flatten(),
            cta: (bx..=bx + bw).contains(&lx) && (440.0..=484.0).contains(&ly),
        };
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
        self.update_hover(lx, ly);
        if let Some(idx) = self.hover.lang {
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
        } else if let Some(idx) = self.hover.style
            && let Some(&id) = STYLE_IDS.get(idx)
        {
            guard.config.active_theme = id.to_owned();
            *theme = load_active_theme(&guard.config, guard.safe_mode);
            guard.backdrop_refresh_requested = true;
            guard.config_dirty = true;
        } else if let Some(idx) = self.hover.mode {
            guard.config.taskbar_mode = if idx == 0 {
                TaskbarMode::ReplaceWindows
            } else {
                TaskbarMode::KeepWindows
            };
            guard.config_dirty = true;
        } else if self.hover.cta {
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
            [0.055, 0.075, 0.135, 0.72]
        } else {
            [0.92, 0.94, 0.98, 0.80]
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
                specular_strength: 0.28,
                tint_color: tint,
                rim_color: [1.0, 1.0, 1.0, 0.24],
                size_k: 0.90 + 0.10 * alpha,
                alpha,
                time_sec,
            },
            &[],
            &rctx.gpu,
            &mut rctx.render_engine,
        );
        if let Some(ref overlay) = rctx.overlay
            && let Ok(surface) = self.dcomp.backbuffer_surface()
        {
            let mut cmds = build_onboarding_cmds(self.scale, alpha, dark, self.hover, i18n, guard);
            let pad_px = FLOATING_SHADOW_PAD * self.scale;
            offset_overlay_cmds(&mut cmds, pad_px, pad_px);
            overlay.draw_on_surface(&surface, &cmds);
        }
        let _ = self.dcomp.present_immediate();
    }
}
