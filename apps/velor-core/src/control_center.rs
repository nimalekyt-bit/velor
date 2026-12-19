use config::ThemeConfig;
use config::schema::GlowEffect;
use core_types::{LayoutMode, MonitorInfo, PhysicalRect, TaskbarMode};
use i18n::I18nService;
use physics::Spring;
use render_engine::DCompSurface;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::materials::{LiquidBubblesRequest, LiquidBubblesUniforms};
use std::sync::mpsc::Receiver;
use std::time::Instant;
use tray_widgets::audio_mixer::{
    AppAudioSession, adjust_master_volume, list_audio_sessions, read_master_audio,
    set_master_volume, set_session_volume, toggle_master_mute,
};
use tray_widgets::media_smtc::{
    MediaNowPlaying, read_now_playing, send_media_next, send_media_play_pause, send_media_prev,
};
use tray_widgets::network::read_network_status;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::control_center_ui::{
    CC_H_DIP, CC_W_DIP, CcDrawCtx, build_cc_bubble_layout, build_control_center_cmds, hit_cc_bubble,
};
use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{FLOATING_SHADOW_PAD, offset_overlay_cmds};
use crate::ipc_handler::load_active_theme;
use crate::state::VelorAppState;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SliderTarget {
    Glow,
    Sound,
    Mixer(usize),
}

pub struct ControlCenterPopup {
    host: HostWindow,
    ev_rx: Receiver<HostWindowEvent>,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    bounds: PhysicalRect,
    scale: f32,
    open_spring: Spring,
    closing: bool,
    dragging_slider: Option<SliderTarget>,
    cursor_local: Option<(f32, f32)>,
    hover_bubble: Option<usize>,
    volume: f32,
    muted: bool,
    net_online: bool,
    desktop_hidden: bool,
    mixer_open: bool,
    sessions: Vec<AppAudioSession>,
    now_playing: Option<MediaNowPlaying>,
    last_media_poll: Instant,
    last_eq_frame: Instant,
    needs_redraw: bool,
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
        let mut open_spring = Spring::new(0.80);
        open_spring.set_target(1.0);
        let audio = read_master_audio();
        let volume = audio.map_or(0.5, |a| a.volume_scalar);
        let muted = audio.is_some_and(|a| a.muted);
        let net_online = read_network_status().connected;
        let desktop_hidden = !win_platform::desktop_icons::are_desktop_icons_visible();
        let now_playing = read_now_playing();
        Ok(Self {
            host,
            ev_rx,
            dcomp,
            capture,
            bounds,
            scale,
            open_spring,
            closing: false,
            dragging_slider: None,
            cursor_local: None,
            hover_bubble: None,
            volume,
            muted,
            net_online,
            desktop_hidden,
            mixer_open: false,
            sessions: Vec::new(),
            now_playing,
            last_media_poll: Instant::now(),
            last_eq_frame: Instant::now(),
            needs_redraw: true,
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
        let mut dirty = self.now_playing.as_ref().is_some_and(|n| n.is_playing)
            && self.last_eq_frame.elapsed().as_millis() >= 33;
        if dirty {
            self.last_eq_frame = Instant::now();
        }
        if self.last_media_poll.elapsed().as_millis() >= 1200 {
            self.last_media_poll = Instant::now();
            self.now_playing = read_now_playing();
            if self.mixer_open {
                self.sessions = list_audio_sessions();
            }
            dirty = true;
        }
        while let Ok(ev) = self.ev_rx.try_recv() {
            dirty = true;
            self.handle_event(ev, guard, theme);
        }
        let target = if self.closing { 0.0 } else { 1.0 };
        self.open_spring.set_target(target);
        dirty |= self
            .open_spring
            .step(dt, guard.config.animation_preset.tuning().into());
        if self.closing && self.open_spring.value <= 0.12 {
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

    fn handle_event(
        &mut self,
        ev: HostWindowEvent,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
    ) {
        match ev {
            HostWindowEvent::LeftDown(px, py) => {
                let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                if self.mixer_open {
                    for idx in 0..self.sessions.len().min(4) {
                        let ry = 296.0 + idx as f32 * 40.0;
                        if (ry..=ry + 36.0).contains(&ly) && (26.0..=332.0).contains(&lx) {
                            self.dragging_slider = Some(SliderTarget::Mixer(idx));
                            self.update_slider(SliderTarget::Mixer(idx), lx, guard);
                            break;
                        }
                    }
                } else if (254.0..=312.0).contains(&ly) && (44.0..=312.0).contains(&lx) {
                    self.dragging_slider = Some(SliderTarget::Glow);
                    self.update_slider(SliderTarget::Glow, lx, guard);
                } else if (328.0..=386.0).contains(&ly) && (44.0..=284.0).contains(&lx) {
                    self.dragging_slider = Some(SliderTarget::Sound);
                    self.update_slider(SliderTarget::Sound, lx, guard);
                }
            }
            HostWindowEvent::CursorMoved(px, py) => {
                let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                self.cursor_local = Some((lx, ly));
                self.hover_bubble = hit_cc_bubble(lx, ly, self.mixer_open);
                if let Some(target) = self.dragging_slider {
                    self.update_slider(target, lx, guard);
                }
            }
            HostWindowEvent::CursorLeft => {
                self.cursor_local = None;
                self.hover_bubble = None;
            }
            HostWindowEvent::LeftClick(px, py) => {
                let was_slider = self.dragging_slider.take().is_some();
                if !was_slider {
                    self.handle_click(
                        px as f32 / self.scale - FLOATING_SHADOW_PAD,
                        py as f32 / self.scale - FLOATING_SHADOW_PAD,
                        guard,
                        theme,
                    );
                }
            }
            HostWindowEvent::RightClick { .. } => {
                if let Some(a) = toggle_master_mute() {
                    self.volume = a.volume_scalar;
                    self.muted = a.muted;
                }
            }
            HostWindowEvent::MouseWheel { delta, .. } => {
                let step = if delta >= 0 { 0.05 } else { -0.05 };
                if let Some(a) = adjust_master_volume(step) {
                    self.volume = a.volume_scalar;
                    self.muted = a.muted;
                }
            }
            HostWindowEvent::FocusLost | HostWindowEvent::Closed => self.closing = true,
            _ => {}
        }
    }

    fn update_slider(&mut self, target: SliderTarget, lx: f32, guard: &mut VelorAppState) {
        match target {
            SliderTarget::Glow => {
                let ratio = ((lx - 56.0) / 248.0).clamp(0.0, 1.0);
                guard.config.glow_intensity = ratio * 1.5;
                guard.config_dirty = true;
            }
            SliderTarget::Sound => {
                let ratio = ((lx - 56.0) / 216.0).clamp(0.0, 1.0);
                if let Some(a) = set_master_volume(ratio) {
                    self.volume = a.volume_scalar;
                    self.muted = a.muted;
                } else {
                    self.volume = ratio;
                    self.muted = false;
                }
            }
            SliderTarget::Mixer(idx) => {
                let ratio = ((lx - 30.0) / 298.0).clamp(0.0, 1.0);
                if let Some(sess) = self.sessions.get_mut(idx) {
                    let _ = set_session_volume(sess.pid, ratio);
                    sess.volume = ratio;
                    sess.muted = ratio <= 0.005;
                }
            }
        }
    }

    fn handle_click(
        &mut self,
        lx: f32,
        ly: f32,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
    ) {
        if hit_circle(lx, ly, 49.0, 125.0, 37.0) {
            guard.config.game_guard.enabled = !guard.config.game_guard.enabled;
            guard.config_dirty = true;
        } else if hit_circle(lx, ly, 139.0, 125.0, 37.0) {
            toggle_replace_taskbar(guard);
        } else if (188.0..=346.0).contains(&lx) && (12.0..=162.0).contains(&ly) {
            handle_studio_click(lx, ly, self.now_playing.is_some(), guard, theme);
            self.now_playing = read_now_playing();
        } else if (12.0..=176.0).contains(&lx)
            && (174.0..=238.0).contains(&ly)
            && win_platform::desktop_icons::toggle_desktop_icons()
        {
            self.desktop_hidden = !self.desktop_hidden;
        } else if hit_circle(lx, ly, 224.0, 206.0, 36.0) {
            guard.config.smart_autohide = !guard.config.smart_autohide;
            guard.config_dirty = true;
        } else if hit_circle(lx, ly, 310.0, 206.0, 36.0) {
            guard.config.window_previews_enabled = !guard.config.window_previews_enabled;
            guard.config_dirty = true;
        } else if self.mixer_open {
            if hit_circle(lx, ly, 320.0, 275.0, 16.0) {
                self.mixer_open = false;
            }
        } else if hit_circle(lx, ly, 316.0, 360.0, 20.0) {
            self.mixer_open = true;
            self.sessions = list_audio_sessions();
        } else if (400.0..=466.0).contains(&ly) {
            self.handle_bottom_click(lx, guard);
        }
    }

    fn handle_bottom_click(&mut self, lx: f32, guard: &mut VelorAppState) {
        if hit_circle(lx, 433.0, 49.0, 433.0, 33.0) {
            guard.open_settings_requested = true;
            self.closing = true;
        } else if hit_circle(lx, 433.0, 134.0, 433.0, 33.0) {
            guard.toggle_tray_requested = Some(-1);
            self.closing = true;
        } else if hit_circle(lx, 433.0, 224.0, 433.0, 33.0) {
            win_platform::window_tracker::open_terminal();
            self.closing = true;
        } else if hit_circle(lx, 433.0, 309.0, 433.0, 33.0) {
            win_platform::window_tracker::minimize_all_windows();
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
        let dark = is_dark_tint(theme.tint_color);
        let tint = if dark {
            [0.08, 0.11, 0.16, 0.18]
        } else {
            [0.92, 0.96, 1.00, 0.26]
        };
        let (sw, sh) = self.dcomp.size();
        let has_bg = self.capture.as_ref().is_some_and(|c| c.has_valid_frame);
        let bg_srv = has_bg
            .then(|| self.capture.as_ref().map(|c| c.srv()))
            .flatten();
        let pad_px = FLOATING_SHADOW_PAD * self.scale;
        let (rects, radii_flags, count) = build_cc_bubble_layout(
            self.scale,
            pad_px,
            guard.config.game_guard.enabled,
            guard.config.taskbar_mode == TaskbarMode::ReplaceWindows,
            guard.config.smart_autohide,
            guard.config.window_previews_enabled,
            self.hover_bubble,
            self.mixer_open,
        );
        let cursor_px = self
            .cursor_local
            .map_or([sw as f32 * 0.5, sh as f32 * 0.5], |(cx, cy)| {
                [pad_px + cx * self.scale, pad_px + cy * self.scale]
            });
        rctx.render_engine.render_liquid_bubbles(
            &rctx.gpu.device,
            &rctx.gpu.context,
            &LiquidBubblesRequest {
                rtv: self.dcomp.rtv(),
                width: sw,
                height: sh,
                bg_srv,
                bg_generation: self.capture.as_ref().map_or(0, |c| c.generation),
                uniforms: LiquidBubblesUniforms {
                    surface_size: [sw as f32, sh as f32],
                    count: count as f32,
                    alpha,
                    tint_color: tint,
                    rim_color: [1.0, 1.0, 1.0, 0.78],
                    time_sec,
                    has_live_bg: if has_bg { 1.0 } else { 0.0 },
                    cursor_px,
                    rects,
                    radii_flags,
                },
            },
        );
        self.draw_overlay(alpha, dark, time_sec, i18n, guard, theme, rctx);
        let _ = self.dcomp.present_immediate();
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_overlay(
        &self,
        alpha: f32,
        dark: bool,
        time_sec: f32,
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
        let fg = if dark || guard.background_luma < 0.62 {
            [1.0, 1.0, 1.0, 0.98 * alpha]
        } else {
            [0.09, 0.11, 0.16, 0.96 * alpha]
        };
        let mut cmds = build_control_center_cmds(&CcDrawCtx {
            s: self.scale,
            alpha,
            time_sec,
            fg,
            sub: [fg[0], fg[1], fg[2], 0.76 * alpha],
            net_online: self.net_online,
            desktop_hidden: self.desktop_hidden,
            volume: self.volume,
            muted: self.muted,
            mixer_open: self.mixer_open,
            sessions: &self.sessions,
            now_playing: self.now_playing.as_ref(),
            i18n,
            guard,
            theme,
        });
        let pad_px = FLOATING_SHADOW_PAD * self.scale;
        offset_overlay_cmds(&mut cmds, pad_px, pad_px);
        overlay.draw_on_surface(&surface, &cmds);
    }
}

fn hit_circle(lx: f32, ly: f32, cx: f32, cy: f32, r: f32) -> bool {
    let (dx, dy) = (lx - cx, ly - cy);
    dx * dx + dy * dy <= r * r
}

fn is_dark_tint(tint: [f32; 4]) -> bool {
    0.2126 * tint[0] + 0.7152 * tint[1] + 0.0722 * tint[2] < 0.46
}

fn toggle_replace_taskbar(guard: &mut VelorAppState) {
    guard.config.taskbar_mode = if guard.config.taskbar_mode == TaskbarMode::ReplaceWindows {
        let _ = win_platform::taskbar_hider::restore_explorer_taskbar();
        TaskbarMode::KeepWindows
    } else {
        guard.config.layout = LayoutMode::DualBar;
        let _ = win_platform::taskbar_hider::hide_explorer_taskbar();
        TaskbarMode::ReplaceWindows
    };
    guard.config_dirty = true;
}

fn handle_studio_click(
    lx: f32,
    ly: f32,
    has_media: bool,
    guard: &mut VelorAppState,
    theme: &mut ThemeConfig,
) {
    if has_media && ly >= 114.0 {
        if lx < 242.0 {
            send_media_prev();
        } else if lx < 292.0 {
            send_media_play_pause();
        } else {
            send_media_next();
        }
        return;
    }
    if ly < 114.0 {
        shift_theme(1, guard, theme);
        return;
    }
    if lx < 242.0 {
        shift_theme(-1, guard, theme);
    } else if lx < 292.0 {
        guard.config.glow_effect = match guard.config.glow_effect {
            GlowEffect::Auto => GlowEffect::SoftBloom,
            GlowEffect::SoftBloom => GlowEffect::LiquidFlow,
            GlowEffect::LiquidFlow => GlowEffect::NeonRing,
            GlowEffect::NeonRing => GlowEffect::AuroraPrism,
            GlowEffect::AuroraPrism => GlowEffect::Off,
            GlowEffect::Off => GlowEffect::Auto,
        };
        guard.config_dirty = true;
    } else {
        shift_theme(1, guard, theme);
    }
}

fn shift_theme(delta: isize, guard: &mut VelorAppState, theme: &mut ThemeConfig) {
    let ids = ThemeConfig::builtin_ids();
    let len = ids.len() as isize;
    let cur = ids
        .iter()
        .position(|&id| id == guard.config.active_theme)
        .unwrap_or(0) as isize;
    let next = (cur + delta).rem_euclid(len) as usize;
    guard.config.active_theme = ids[next].to_owned();
    *theme = load_active_theme(&guard.config, guard.safe_mode);
    guard.backdrop_refresh_requested = true;
    guard.config_dirty = true;
}
