use config::ThemeConfig;
use core_types::{MonitorInfo, PhysicalRect, TaskbarMode};
use i18n::I18nService;
use physics::Spring;
use render_engine::DCompSurface;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::icon_atlas::IconGpuCache;
use render_engine::materials::{IconDrawItem, LiquidBubblesRequest, LiquidBubblesUniforms};
use std::sync::mpsc::Receiver;
use std::time::Instant;
use tray_widgets::audio_mixer::{
    AppAudioSession, adjust_master_volume, list_audio_sessions, read_master_audio,
    set_master_volume, set_session_volume, toggle_master_mute,
};
use tray_widgets::brightness::{read_primary_brightness, set_primary_brightness};
use tray_widgets::media_smtc::{MediaNowPlaying, read_now_playing};
use tray_widgets::network::read_network_status;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::control_center_anim::{
    CcAnimState, handle_studio_click, hit_circle, is_dark_tint, new_bloom_spring, step_popup_bloom,
    toggle_replace_taskbar,
};
use crate::control_center_ui::{
    CC_H_DIP, CC_W_DIP, CcDrawCtx, build_cc_bubble_layout, build_control_center_cmds, hit_cc_bubble,
};
use crate::frame_render::RenderContext;
use crate::glass_panel::{FLOATING_SHADOW_PAD, offset_overlay_cmds};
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
    anim: CcAnimState,
    closing: bool,
    dragging_slider: Option<SliderTarget>,
    pressed_bubble: Option<usize>,
    cursor_local: Option<(f32, f32)>,
    hover_bubble: Option<usize>,
    brightness: Option<f32>,
    volume: f32,
    muted: bool,
    net_online: bool,
    desktop_hidden: bool,
    mixer_open: bool,
    sessions: Vec<AppAudioSession>,
    now_playing: Option<MediaNowPlaying>,
    art_cache: IconGpuCache,
    art_key: String,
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
        let (scale, bounds) = crate::popup_host::top_right(
            mon.bounds,
            mon.scale_factor().factor(),
            CC_W_DIP,
            CC_H_DIP,
        );
        let crate::popup_host::PopupHost {
            host,
            ev_rx,
            dcomp,
            capture,
        } = crate::popup_host::PopupHost::open(mon, bounds, guard, rctx)?;
        let open_spring = new_bloom_spring();
        let audio = read_master_audio();
        let volume = audio.map_or(0.5, |a| a.volume_scalar);
        let muted = audio.is_some_and(|a| a.muted);
        let net_online = read_network_status().connected;
        let desktop_hidden = !win_platform::desktop_icons::are_desktop_icons_visible();
        let now_playing = read_now_playing();
        let brightness = read_primary_brightness();
        Ok(Self {
            host,
            ev_rx,
            dcomp,
            capture,
            bounds,
            scale,
            open_spring,
            anim: CcAnimState::new(),
            closing: false,
            dragging_slider: None,
            pressed_bubble: None,
            cursor_local: None,
            hover_bubble: None,
            brightness,
            volume,
            muted,
            net_online,
            desktop_hidden,
            mixer_open: false,
            sessions: Vec::new(),
            now_playing,
            art_cache: IconGpuCache::new(4),
            art_key: String::new(),
            last_media_poll: Instant::now(),
            last_eq_frame: Instant::now(),
            needs_redraw: true,
        })
    }

    pub const fn is_closing(&self) -> bool {
        self.closing
    }

    pub fn dismiss_rect(&self) -> (isize, PhysicalRect) {
        (self.host.hwnd().0 as isize, self.bounds)
    }

    pub fn request_close(&mut self) {
        if !self.closing {
            self.closing = true;
            self.needs_redraw = true;
        }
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
        let mut dirty = self.now_playing.is_some()
            && guard.config.audio_header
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
        dirty |= step_popup_bloom(
            &mut self.open_spring,
            self.closing,
            dt,
            guard.config.animation_preset,
        );
        dirty |= self
            .anim
            .step(dt, self.hover_bubble, self.pressed_bubble, self.mixer_open);
        if self.closing && self.open_spring.value <= 0.025 {
            self.host.hide();
            return true;
        }
        if rctx.refresh_backdrop(&self.host, &mut self.capture, self.bounds, guard) {
            dirty = true;
        }
        if self.needs_redraw || dirty || guard.sound.repaint {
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
                self.pressed_bubble = hit_cc_bubble(lx, ly, self.mixer_open);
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
                self.pressed_bubble = None;
            }
            HostWindowEvent::LeftClick(px, py) => {
                self.pressed_bubble = None;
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
            HostWindowEvent::RightClick { local_y, .. } => {
                if !(326.0..=395.0).contains(&(local_y as f32 / self.scale - FLOATING_SHADOW_PAD)) {
                    self.closing = true;
                    win_platform::window_tracker::open_quick_settings();
                } else if let Some(a) = toggle_master_mute() {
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
            HostWindowEvent::KeyDown(key) => self.handle_key(key, guard, theme),
            ref event if crate::popup_host::dismiss(event) => self.closing = true,
            _ => {}
        }
    }

    fn handle_key(&mut self, key: u16, guard: &mut VelorAppState, theme: &mut ThemeConfig) {
        if key == 27 {
            self.request_close();
        } else if matches!(key, 13 | 32) {
            if let Some(i) = self.hover_bubble {
                let (x, y, w, h, _) = crate::control_center_ui::BASE_SPECS[i];
                let point = match i {
                    0 => {
                        win_platform::window_tracker::open_quick_settings();
                        self.request_close();
                        return;
                    }
                    7 if self.mixer_open => (320., 275.),
                    8 => (316., 360.),
                    _ => (x + w / 2., y + h / 2.),
                };
                self.handle_click(point.0, point.1, guard, theme);
            }
        } else if let Some(i) = crate::popup_host::navigate(
            key,
            self.hover_bubble,
            if self.mixer_open {
                8
            } else {
                crate::control_center_anim::CC_BUBBLE_COUNT
            },
            1,
        ) {
            self.hover_bubble = Some(i);
        }
    }

    fn update_slider(&mut self, target: SliderTarget, lx: f32, guard: &mut VelorAppState) {
        match target {
            SliderTarget::Glow => {
                let ratio = ((lx - 56.0) / 248.0).clamp(0.0, 1.0);
                if self.brightness.is_some() {
                    if let Some(b) = set_primary_brightness(ratio) {
                        self.brightness = Some(b);
                    }
                } else {
                    guard.config.glow_intensity = ratio * 1.5;
                    guard.config_dirty = true;
                }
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
        &mut self,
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
        let mixer_t = self.anim.mixer.value.clamp(0.0, 1.0);
        let (rects, radii_flags, count) = build_cc_bubble_layout(
            self.scale,
            pad_px,
            alpha,
            guard.config.game_guard.enabled,
            guard.config.taskbar_mode == TaskbarMode::ReplaceWindows,
            guard.config.smart_autohide,
            guard.config.window_previews_enabled,
            &self.anim.hover_vals(),
            &self.anim.press_vals(),
            mixer_t,
        );
        crate::control_center_media::sync_album_art_cache(
            self.now_playing.as_ref(),
            &rctx.gpu,
            &mut self.art_cache,
            &mut self.art_key,
        );
        let art_icons = art_icon_items(&self.art_cache, &self.art_key, pad_px, self.scale, alpha);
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
                    sound: rctx.sound,
                    sound_glass: rctx.sound_glass,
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
                icons: &art_icons,
            },
        );
        self.draw_overlay(alpha, dark, i18n, guard, theme, rctx);
        let _ = self.dcomp.present_immediate();
    }
}

mod overlay;
use overlay::art_icon_items;
