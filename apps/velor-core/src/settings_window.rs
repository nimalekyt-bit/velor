use config::ThemeConfig;
use core_types::{DockPosition, LayoutMode, MaterialKind, MonitorInfo, PhysicalRect, TaskbarMode};
use i18n::I18nService;
use physics::Spring;
use render_engine::DCompSurface;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::icon_atlas::IconGpuCache;
use std::path::Path;
use std::sync::mpsc::Receiver;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{
    FLOATING_SHADOW_PAD, GlassPanelParams, offset_overlay_cmds, render_glass_panel_with_icons,
};
use crate::settings_controls::{ControlAction, ControlRegion, ThemePalette};
use crate::settings_pages::{apply_control_action, build_tab_ui};
use crate::settings_theme_cards::push_settings_chrome;
use crate::state::VelorAppState;

const WIN_W: f32 = 780.0;
const WIN_H: f32 = 516.0;

pub struct SettingsWindow {
    host: HostWindow,
    ev_rx: Receiver<HostWindowEvent>,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    bounds: PhysicalRect,
    scale: f32,
    thumb_cache: IconGpuCache,
    active_tab: usize,
    hovered_tab: Option<usize>,
    hovered_hit: Option<usize>,
    tab_pill_y: Spring,
    open_spring: Spring,
    closing: bool,
    lights_hovered: bool,
    dragging_window: Option<(i32, i32)>,
    dragging_slider: Option<ControlAction>,
    needs_redraw: bool,
    hits: Vec<ControlRegion>,
}

impl SettingsWindow {
    pub fn open(
        mon: &MonitorInfo,
        guard: &mut VelorAppState,
        rctx: &RenderContext,
    ) -> Result<Self, String> {
        let scale = mon.scale_factor().factor();
        let w_px = (WIN_W * scale).round() as i32;
        let h_px = (WIN_H * scale).round() as i32;
        let pad_px = (FLOATING_SHADOW_PAD * scale).round() as i32;
        let inner_left = mon.bounds.left + (mon.bounds.width() - w_px) / 2;
        let inner_top = mon.bounds.top + (mon.bounds.height() - h_px) / 2;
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
        let mut open_spring = Spring::new(0.84);
        open_spring.set_target(1.0);
        Ok(Self {
            host,
            ev_rx,
            dcomp,
            capture,
            bounds,
            scale,
            thumb_cache: IconGpuCache::new(16),
            active_tab: 0,
            hovered_tab: None,
            hovered_hit: None,
            tab_pill_y: Spring::new(142.0),
            open_spring,
            closing: false,
            lights_hovered: false,
            dragging_window: None,
            dragging_slider: None,
            needs_redraw: true,
            hits: Vec::new(),
        })
    }

    pub fn bring_to_front(&self) {
        self.host.show_activated();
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
        let had_event = self.process_events(locales_dir, i18n, guard, theme);
        let target = if self.closing { 0.0 } else { 1.0 };
        self.open_spring.set_target(target);
        let tuning = guard.config.animation_preset.tuning().into();
        let mut dirty = had_event || self.open_spring.step(dt, tuning);
        self.tab_pill_y
            .set_target(142.0 + self.active_tab as f32 * 34.0);
        dirty |= self.tab_pill_y.step(dt, tuning);

        if self.closing && self.open_spring.value <= 0.14 {
            self.host.hide();
            return true;
        }
        if rctx.use_capture
            && let Some(ref mut cap) = self.capture
            && cap.try_acquire_roi(&rctx.gpu.device, &rctx.gpu.context, self.bounds)
        {
            dirty = true;
        }
        if self.needs_redraw || dirty {
            self.needs_redraw = false;
            self.render(time_sec, i18n, guard, theme, rctx);
        }
        false
    }

    fn process_events(
        &mut self,
        locales_dir: &Path,
        i18n: &mut I18nService,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
    ) -> bool {
        let mut had_any = false;
        while let Ok(ev) = self.ev_rx.try_recv() {
            had_any = true;
            match ev {
                HostWindowEvent::LeftDown(px, py) => {
                    let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    if (0.0..=50.0).contains(&ly) && (276.0..=WIN_W).contains(&lx) {
                        self.dragging_window = Some((px, py));
                        self.host.set_mouse_capture(true);
                    } else if let Some(hit) = self
                        .hits
                        .iter()
                        .find(|h| lx >= h.x && lx <= h.x + h.w && ly >= h.y && ly <= h.y + h.h)
                        && matches!(
                            hit.action,
                            ControlAction::SliderIconSize
                                | ControlAction::SliderMag
                                | ControlAction::SliderSpacing
                                | ControlAction::SliderGlowIntensity
                        )
                    {
                        self.dragging_slider = Some(hit.action.clone());
                        apply_control_action(&hit.action, lx, guard, theme, i18n, locales_dir);
                    }
                }
                HostWindowEvent::CursorMoved(px, py) => {
                    let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                    let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                    self.lights_hovered =
                        (12.0..=76.0).contains(&lx) && (12.0..=34.0).contains(&ly);
                    self.hovered_tab = if (12.0..=196.0).contains(&lx) {
                        (0..5).find(|&t| {
                            let ty = 142.0 + t as f32 * 34.0;
                            ly >= ty && ly < ty + 30.0
                        })
                    } else {
                        None
                    };
                    self.hovered_hit = self
                        .hits
                        .iter()
                        .position(|h| lx >= h.x && lx <= h.x + h.w && ly >= h.y && ly <= h.y + h.h);
                    if let Some((ox, oy)) = self.dragging_window {
                        let (w, h) = (self.bounds.width(), self.bounds.height());
                        self.bounds.left += px - ox;
                        self.bounds.top += py - oy;
                        self.bounds.right = self.bounds.left + w;
                        self.bounds.bottom = self.bounds.top + h;
                        self.host.move_to(self.bounds.left, self.bounds.top);
                    } else if let Some(ref action) = self.dragging_slider {
                        apply_control_action(action, lx, guard, theme, i18n, locales_dir);
                    }
                }
                HostWindowEvent::CursorLeft => {
                    self.lights_hovered = false;
                    self.hovered_tab = None;
                    self.hovered_hit = None;
                }
                HostWindowEvent::LeftClick(px, py) => {
                    self.host.set_mouse_capture(false);
                    let was_drag = self.dragging_window.take().is_some()
                        || self.dragging_slider.take().is_some();
                    if !was_drag {
                        self.handle_click(
                            px as f32 / self.scale - FLOATING_SHADOW_PAD,
                            py as f32 / self.scale - FLOATING_SHADOW_PAD,
                            locales_dir,
                            i18n,
                            guard,
                            theme,
                        );
                    }
                }
                HostWindowEvent::Closed => self.closing = true,
                _ => {}
            }
        }
        had_any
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
        if (14.0..=32.0).contains(&ly) {
            if (14.0..=32.0).contains(&lx) || (34.0..=52.0).contains(&lx) {
                self.closing = true;
                return;
            }
            if (54.0..=72.0).contains(&lx) {
                guard.config.layout = LayoutMode::DualBar;
                guard.config.position = DockPosition::Bottom;
                guard.config.taskbar_mode = TaskbarMode::ReplaceWindows;
                guard.config_dirty = true;
                let _ = win_platform::taskbar_hider::hide_explorer_taskbar();
                return;
            }
        }
        if (12.0..=36.0).contains(&ly) && (222.0..=272.0).contains(&lx) {
            if lx < 247.0 {
                self.active_tab = self.active_tab.saturating_sub(1);
            } else {
                self.active_tab = (self.active_tab + 1).min(4);
            }
            return;
        }
        if (12.0..=196.0).contains(&lx) {
            for t in 0..5 {
                let ty = 142.0 + t as f32 * 34.0;
                if ly >= ty && ly < ty + 30.0 {
                    self.active_tab = t;
                    return;
                }
            }
        }
        if let Some(hit) = self
            .hits
            .iter()
            .find(|h| lx >= h.x && lx <= h.x + h.w && ly >= h.y && ly <= h.y + h.h)
        {
            apply_control_action(&hit.action, lx, guard, theme, i18n, locales_dir);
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
            [0.07, 0.09, 0.14, 0.56]
        } else {
            [0.90, 0.92, 0.96, 0.68]
        };
        let icons = if self.active_tab == 1 {
            crate::settings_wallpapers::collect_wallpaper_icons(
                &mut self.thumb_cache,
                self.scale,
                alpha,
                rctx,
            )
        } else {
            Vec::new()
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
                corner_radius_dip: 16.0,
                squircle_power: 3.0,
                refraction_ior: 1.06,
                chromatic_aberration: 0.0,
                specular_strength: 0.22,
                tint_color: tint,
                rim_color: [1.0, 1.0, 1.0, 0.18],
                size_k: 0.90 + 0.10 * alpha,
                alpha,
                time_sec,
            },
            &icons,
            &rctx.gpu,
            &mut rctx.render_engine,
        );
        self.draw_overlay(alpha, i18n, guard, theme, rctx);
        let _ = self.dcomp.present_immediate();
    }

    fn draw_overlay(
        &mut self,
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
        let dark = is_dark_luma(theme.tint_color);
        let fg = if dark {
            [0.96, 0.98, 1.0, alpha]
        } else {
            [0.10, 0.11, 0.15, alpha]
        };
        let sub = [fg[0], fg[1], fg[2], 0.62 * alpha];
        let accent = [0.04, 0.48, 1.00, 0.94 * alpha];

        let mut cmds = Vec::new();
        push_settings_chrome(
            i18n,
            WIN_W,
            WIN_H,
            s,
            alpha,
            dark,
            fg,
            sub,
            self.active_tab,
            self.hovered_tab,
            self.tab_pill_y.value,
            self.lights_hovered,
            &mut cmds,
        );
        self.hits.clear();
        let palette = ThemePalette {
            s,
            dark,
            fg,
            sub,
            accent,
            alpha,
            theme,
        };
        build_tab_ui(
            self.active_tab,
            palette,
            i18n,
            guard,
            &mut cmds,
            &mut self.hits,
        );
        push_hover_highlight(
            self.hovered_hit.and_then(|idx| self.hits.get(idx)),
            dark,
            s,
            alpha,
            &mut cmds,
        );
        cmds.push(render_engine::OverlayDrawCmd::PopClip);
        cmds.push(render_engine::OverlayDrawCmd::RoundedPill {
            x: 0.0,
            y: 0.0,
            w: WIN_W * s,
            h: WIN_H * s,
            radius: 16.0 * s,
            fill: [0.0; 4],
            border: if dark {
                [1.0, 1.0, 1.0, 0.16 * alpha]
            } else {
                [0.0, 0.0, 0.0, 0.10 * alpha]
            },
        });
        let pad_px = FLOATING_SHADOW_PAD * s;
        offset_overlay_cmds(&mut cmds, pad_px, pad_px);
        overlay.draw_on_surface(&surface, &cmds);
    }
}

fn push_hover_highlight(
    hit: Option<&ControlRegion>,
    dark: bool,
    s: f32,
    alpha: f32,
    cmds: &mut Vec<render_engine::OverlayDrawCmd>,
) {
    if let Some(hit) = hit
        && !matches!(
            hit.action,
            ControlAction::SliderIconSize
                | ControlAction::SliderMag
                | ControlAction::SliderSpacing
                | ControlAction::SliderGlowIntensity
                | ControlAction::SelectTheme(_)
                | ControlAction::SelectWallpaper(_)
        )
    {
        let hcol = if dark {
            [1.0, 1.0, 1.0, 0.05 * alpha]
        } else {
            [0.0, 0.0, 0.0, 0.04 * alpha]
        };
        cmds.push(render_engine::OverlayDrawCmd::RoundedPill {
            x: hit.x * s,
            y: hit.y * s,
            w: hit.w * s,
            h: hit.h * s,
            radius: 8.0 * s,
            fill: hcol,
            border: [0.0; 4],
        });
    }
}

fn is_dark_luma(tint: [f32; 4]) -> bool {
    0.2126 * tint[0] + 0.7152 * tint[1] + 0.0722 * tint[2] < 0.46
}
