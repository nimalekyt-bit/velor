use config::ThemeConfig;
use core_types::{DockPosition, LayoutMode, MaterialKind, MonitorInfo, PhysicalRect, TaskbarMode};
use i18n::I18nService;
use physics::{Spring, SpringParams};
use render_engine::DCompSurface;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::icon_atlas::IconGpuCache;
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::Receiver;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::control_center_anim::{new_bloom_spring, step_popup_bloom};
use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{
    FLOATING_SHADOW_PAD, GlassPanelParams, offset_overlay_cmds, render_glass_panel_with_icons,
};
use crate::settings_controls::{ControlAction, ControlRegion, ThemePalette};
use crate::settings_pages::{apply_control_action, build_tab_ui};
use crate::settings_theme_cards::{
    is_dark_luma, push_outer_rim, push_settings_chrome, push_settings_hover_highlight,
};
use crate::state::VelorAppState;

const WIN_W: f32 = 780.0;
const WIN_H: f32 = 516.0;

pub struct SettingsWindow {
    host: HostWindow,
    ev_rx: Receiver<HostWindowEvent>,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    bounds: PhysicalRect,
    mon_bounds: PhysicalRect,
    backdrop_moved: bool,
    scale: f32,
    thumb_cache: IconGpuCache,
    active_tab: usize,
    prev_tab: usize,
    tab_fade: Spring,
    hovered_tab: Option<usize>,
    hovered_hit: Option<usize>,
    tab_pill_y: Spring,
    toggle_springs: HashMap<u8, Spring>,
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
        let open_spring = new_bloom_spring();
        Ok(Self {
            host,
            ev_rx,
            dcomp,
            capture,
            bounds,
            mon_bounds: mon.bounds,
            backdrop_moved: false,
            scale,
            thumb_cache: IconGpuCache::new(16),
            active_tab: 0,
            prev_tab: 0,
            tab_fade: Spring::new(1.0),
            hovered_tab: None,
            hovered_hit: None,
            tab_pill_y: Spring::new(142.0),
            toggle_springs: HashMap::new(),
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
        if self.active_tab != self.prev_tab {
            self.prev_tab = self.active_tab;
            self.tab_fade = Spring::new(0.35);
            self.tab_fade.set_target(1.0);
        }
        let mut dirty = had_event
            || step_popup_bloom(
                &mut self.open_spring,
                self.closing,
                dt,
                guard.config.animation_preset,
            );
        let tuning = guard.config.animation_preset.tuning().into();
        self.tab_pill_y
            .set_target(142.0 + self.active_tab as f32 * 34.0);
        dirty |= self.tab_pill_y.step(dt, tuning);
        dirty |= self.tab_fade.step(dt, tuning);
        dirty |= self.step_toggle_springs(dt, guard);

        if self.closing && self.open_spring.value <= 0.025 {
            self.host.hide();
            return true;
        }
        if self.backdrop_moved
            && !rctx.use_capture
            && let Some(ref mut cap) = self.capture
        {
            self.backdrop_moved = false;
            let cx = (self.bounds.left + self.bounds.right) / 2;
            let cy = (self.bounds.top + self.bounds.bottom) / 2;
            if let Some(m) = guard.monitors.iter().find(|m| {
                cx >= m.bounds.left
                    && cx < m.bounds.right
                    && cy >= m.bounds.top
                    && cy < m.bounds.bottom
            }) {
                self.mon_bounds = m.bounds;
            }
            capture_static_roi(self.bounds, self.mon_bounds, cap, &rctx.gpu, guard);
            dirty = true;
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

    #[allow(clippy::too_many_lines)]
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
                                | ControlAction::SliderGlowHue
                                | ControlAction::SliderGlowSat
                                | ControlAction::SliderGlowRadius
                                | ControlAction::SliderGlowSpeed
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
                        self.backdrop_moved = true;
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
        let content_alpha = alpha * self.tab_fade.value.clamp(0.0, 1.0);
        let toggle_vals: HashMap<u8, f32> = self
            .toggle_springs
            .iter()
            .map(|(&k, s)| (k, s.value))
            .collect();
        let palette = ThemePalette {
            s,
            dark,
            fg: [
                fg[0],
                fg[1],
                fg[2],
                fg[3] * self.tab_fade.value.clamp(0.0, 1.0),
            ],
            sub: [
                sub[0],
                sub[1],
                sub[2],
                sub[3] * self.tab_fade.value.clamp(0.0, 1.0),
            ],
            accent: [accent[0], accent[1], accent[2], 0.94 * content_alpha],
            alpha: content_alpha,
            theme,
            toggle_states: Some(&toggle_vals),
        };
        build_tab_ui(
            self.active_tab,
            palette,
            i18n,
            guard,
            &mut cmds,
            &mut self.hits,
        );
        push_settings_hover_highlight(
            self.hovered_hit.and_then(|idx| self.hits.get(idx)),
            dark,
            s,
            alpha,
            &mut cmds,
        );
        cmds.push(render_engine::OverlayDrawCmd::PopClip);
        push_outer_rim(WIN_W, WIN_H, s, alpha, dark, &mut cmds);
        let pad_px = FLOATING_SHADOW_PAD * s;
        offset_overlay_cmds(&mut cmds, pad_px, pad_px);
        overlay.draw_on_surface(&surface, &cmds);
    }

    fn step_toggle_springs(&mut self, dt: f32, guard: &VelorAppState) -> bool {
        let p = SpringParams {
            stiffness: 420.0,
            damping: 30.0,
        };
        let mut active = false;
        let targets = [
            (1_u8, guard.config.glow_idle_flow),
            (2, guard.config.taskbar_mode == TaskbarMode::ReplaceWindows),
            (3, guard.config.smart_autohide),
            (4, guard.config.window_previews_enabled),
            (5, guard.config.top_bar_transparent),
            (6, guard.config.screenshot_friendly),
            (7, guard.config.uniform_macos_icons),
            (8, guard.config.game_guard.enabled),
            (9, guard.config.display.oled_care_enabled),
            (10, guard.config.display.multi_monitor_bars),
            (11, guard.config.display.show_windows_all_monitors),
            (12, guard.config.perf_hud_enabled),
            (13, guard.config.virtual_desktop_filter),
            (14, guard.config.auto_profiles.day_night_enabled),
        ];
        for (id, on) in targets {
            let t = if on { 1.0 } else { 0.0 };
            let sp = self
                .toggle_springs
                .entry(id)
                .or_insert_with(|| Spring::new(t));
            sp.set_target(t);
            active |= sp.step(dt, p);
        }
        active
    }
}
