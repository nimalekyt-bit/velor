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
    AppAudioSession, adjust_master_volume, read_master_audio, set_master_volume, toggle_master_mute,
};
use tray_widgets::brightness::{read_primary_brightness, set_primary_brightness};
use tray_widgets::media_smtc::{MediaNowPlaying, read_now_playing};
mod devices;
mod input;
mod panel;
mod tiles;
use crate::spotlight::icons::SearchIcons;
use config::schema::AnimationPreset;
use devices::{Devices, Job, Worker};
use panel::{Page, Panel};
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
    visible_bounds: PhysicalRect,
    scale: f32,
    open_spring: Spring,
    anim: CcAnimState,
    closing: bool,
    dragging_slider: Option<SliderTarget>,
    pressed_bubble: Option<usize>,
    pressed_target: Option<input::Press>,
    cursor_local: Option<(f32, f32)>,
    hover_bubble: Option<usize>,
    brightness: Option<f32>,
    audio: Option<tray_widgets::audio_mixer::AudioEndpointSnapshot>,
    desktop_hidden: bool,
    worker: Worker,
    devices: Devices,
    panel: Panel,
    failed: bool,
    icons: SearchIcons,
    requested: std::collections::HashSet<String>,
    now_playing: Option<MediaNowPlaying>,
    art_cache: IconGpuCache,
    art_key: String,
    media_revision: u64,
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
        #[cfg(all(test, debug_assertions))]
        let fixture = crate::popup_frames::enabled();
        #[cfg(not(all(test, debug_assertions)))]
        let fixture = false;
        let desktop_hidden = !fixture && !win_platform::desktop_icons::are_desktop_icons_visible();
        let now_playing = (!fixture).then(read_now_playing).flatten();
        let brightness = (!fixture).then(read_primary_brightness).flatten();
        Ok(Self {
            host,
            ev_rx,
            dcomp,
            capture,
            bounds,
            visible_bounds: bounds,
            scale,
            open_spring,
            anim: CcAnimState::new(),
            closing: false,
            dragging_slider: None,
            pressed_bubble: None,
            pressed_target: None,
            cursor_local: None,
            hover_bubble: None,
            brightness,
            audio: None,
            desktop_hidden,
            worker: Worker::start(),
            devices: Devices::default(),
            panel: Panel::default(),
            failed: false,
            icons: SearchIcons::default(),
            requested: Default::default(),
            now_playing,
            art_cache: IconGpuCache::new(4),
            art_key: String::new(),
            media_revision: 0,
            last_eq_frame: Instant::now(),
            needs_redraw: true,
        })
    }

    pub const fn is_closing(&self) -> bool {
        self.closing
    }
    pub fn animating(&self) -> bool {
        !self.open_spring.is_settled() || self.anim.animating()
    }

    pub fn dismiss_rect(&self) -> (isize, PhysicalRect) {
        (self.host.hwnd().0 as isize, self.visible_bounds)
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
        let reduced = guard.config.animation_preset == AnimationPreset::ReduceMotion;
        let mut dirty = self.collect(rctx, guard.config.uniform_macos_icons);
        if let Some(media) = tray_widgets::media_smtc::media_change(&mut self.media_revision) {
            self.now_playing = media;
            dirty = true;
        }
        if !reduced
            && guard.config.audio_header
            && self.now_playing.as_ref().is_some_and(|m| m.is_playing)
            && self.last_eq_frame.elapsed().as_millis() >= 33
        {
            self.last_eq_frame = Instant::now();
            dirty = true;
        }
        while let Ok(ev) = self.ev_rx.try_recv() {
            if !self.closing {
                dirty = true;
                self.handle_event(ev, guard, theme);
            }
        }
        dirty |= step_popup_bloom(
            &mut self.open_spring,
            self.closing,
            dt,
            guard.config.animation_preset,
        );
        dirty |= self.anim.step(
            dt,
            self.hover_bubble,
            self.pressed_bubble,
            self.panel.expanded(),
            reduced,
        );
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

    fn mixer_icons<'a>(
        &mut self,
        cache: &'a IconGpuCache,
        art_icons: &mut Vec<IconDrawItem<'a>>,
        pad_px: f32,
        alpha: f32,
        uniform: bool,
    ) {
        if self.panel.page == Page::Mixer {
            for (row, app) in self
                .devices
                .sessions
                .iter()
                .skip(self.panel.offset)
                .take(panel::ROWS)
                .enumerate()
            {
                let Some(path) = &app.path else { continue };
                if let Some(srv) = cache.get(path) {
                    let y = panel::LIST_Y + row as f32 * panel::ROW_H + 4.;
                    art_icons.push(IconDrawItem::plain(
                        [
                            pad_px + 28. * self.scale,
                            pad_px + (y - (1. - alpha) * 14.) * self.scale,
                        ],
                        [28. * self.scale; 2],
                        0.,
                        alpha * self.anim.mixer.value.clamp(0., 1.),
                        srv,
                    ));
                } else if self.requested.insert(path.clone()) {
                    self.icons.request(path, uniform);
                }
            }
        }
    }

    fn sync_card_bounds(&mut self) {
        let bottom = self.card_bottom().unwrap_or(CC_H_DIP);
        let mut next = self.bounds;
        next.bottom = next.top + ((bottom + 2. * FLOATING_SHADOW_PAD) * self.scale).round() as i32;
        if self.visible_bounds != next {
            self.host.set_bounds(next);
            self.visible_bounds = next;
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
        self.sync_card_bounds();
        let alpha = self.open_spring.value.clamp(0.0, 1.0);
        let dark = is_dark_tint(theme.tint_color);
        let tint = popup_tint(dark);
        let (sw, sh) = self.dcomp.size();
        let has_bg = self.capture.as_ref().is_some_and(|c| c.has_valid_frame);
        let pad_px = FLOATING_SHADOW_PAD * self.scale;
        let detail_bottom = self.card_bottom();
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
            detail_bottom,
            dark,
        );
        crate::control_center_media::sync_album_art_cache(
            self.now_playing.as_ref(),
            &rctx.gpu,
            &mut self.art_cache,
            &mut self.art_key,
        );
        let mut art_icons = Vec::new();
        self.mixer_icons(
            &rctx.icon_cache,
            &mut art_icons,
            pad_px,
            alpha,
            guard.config.uniform_macos_icons,
        );
        art_icons.extend(art_icon_items(
            &self.art_cache,
            &self.art_key,
            pad_px,
            self.scale,
            alpha,
        ));
        let bg_srv = has_bg
            .then(|| self.capture.as_ref().map(|c| c.srv()))
            .flatten();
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
        #[cfg(all(test, debug_assertions))]
        crate::popup_frames::capture(&self.dcomp, rctx);
        let _ = self.dcomp.present_immediate();
    }
}

mod overlay;
use overlay::art_icon_items;

#[cfg(all(test, debug_assertions))]
mod frames;

fn popup_tint(dark: bool) -> [f32; 4] {
    if dark {
        [0.035, 0.055, 0.095, 0.72]
    } else {
        [0.94, 0.96, 1.00, 0.72]
    }
}
