use config::ThemeConfig;
use core_types::{MonitorInfo, PhysicalRect};
use physics::{Spring, SpringParams};
use render_engine::DCompSurface;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::materials::{LiquidBubblesRequest, LiquidBubblesUniforms, MAX_GLASS_BUBBLES};
use render_engine::{OverlayDrawCmd, OverlayTextAlign};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use tray_widgets::audio_mixer::{AudioEndpointSnapshot, read_master_audio};
use win_platform::volume_watch::VolumeWatch;
use win_platform::window_host::{HostWindow, HostWindowEvent};

use crate::control_center_anim::{new_bloom_spring, step_popup_bloom};
use crate::frame_render::{RenderContext, capture_static_roi};
use crate::glass_panel::{FLOATING_SHADOW_PAD, offset_overlay_cmds};
use crate::macos_icons::push_speaker_icon;
use crate::state::VelorAppState;

const OSD_W_DIP: f32 = 228.0;
const OSD_H_DIP: f32 = 54.0;

struct OsdWindow {
    host: HostWindow,
    ev_rx: Receiver<HostWindowEvent>,
    dcomp: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    bounds: PhysicalRect,
    scale: f32,
}

pub struct VolumeOsdPopup {
    win: Option<OsdWindow>,
    open_spring: Spring,
    bar_spring: Spring,
    visible: bool,
    closing: bool,
    last_audio: Option<(i32, bool)>,
    volume: f32,
    muted: bool,
    hold_until: Instant,
    watch: Option<VolumeWatch>,
    retry: Option<Instant>,
    last_poll: Option<Instant>,
    endpoint_missing: bool,
}

impl VolumeOsdPopup {
    pub fn new() -> Self {
        Self {
            win: None,
            open_spring: Spring::new(0.0),
            bar_spring: Spring::new(0.0),
            visible: false,
            closing: false,
            last_audio: None,
            volume: 0.5,
            muted: false,
            hold_until: Instant::now(),
            watch: None,
            retry: None,
            last_poll: None,
            endpoint_missing: false,
        }
    }

    pub fn next_poll(&self) -> Option<Instant> {
        if self.watch.is_some() {
            return None;
        }
        self.last_poll.map(|t| t + Duration::from_millis(120))
    }

    pub fn reset(&mut self) {
        self.win = None;
        self.visible = false;
        self.closing = false;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        smoke_test: bool,
        bar: Option<&mut crate::top_bar::TopBarController>,
        dt: f32,
        time_sec: f32,
        mon: &MonitorInfo,
        i18n: &i18n::I18nService,
        guard: &mut VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) -> bool {
        if smoke_test || guard.session_locked {
            return false;
        }
        // Game Guard hides the primary bar, but a secondary bar can remain
        // visible. Drain endpoint events for its icon without showing an OSD.
        if guard.game_guard_paused {
            if guard.config.layout == core_types::LayoutMode::DualBar
                && guard.config.display.multi_monitor_bars
                && guard
                    .monitors
                    .iter()
                    .any(|m| !m.is_primary && !guard.fullscreen_on(m.id))
                && let Some(audio) = self.read_shared_audio(guard)
            {
                self.last_audio = Some(((audio.volume_scalar * 100.).round() as i32, audio.muted));
            }
            return false;
        }
        // The endpoint watcher also feeds every visible top bar. Reuse
        // this snapshot instead of reactivating Core Audio per monitor.
        if let Some(audio) = self.read_shared_audio(guard) {
            self.show_audio(mon, guard, rctx, bar, audio);
        }
        if !self.visible {
            return false;
        }
        if let Some(ref win) = self.win {
            while win.ev_rx.try_recv().is_ok() {}
        }
        if !self.closing && Instant::now() >= self.hold_until {
            self.closing = true;
        }
        let mut active = step_popup_bloom(
            &mut self.open_spring,
            self.closing,
            dt,
            guard.config.animation_preset,
        );
        let target_bar = if self.muted { 0.0 } else { self.volume };
        self.bar_spring.set_target(target_bar);
        active |= self.bar_spring.step(
            dt,
            SpringParams {
                stiffness: 380.0,
                damping: 30.0,
            },
        );
        if self.closing && self.open_spring.value <= 0.025 {
            if let Some(ref win) = self.win {
                win.host.hide();
            }
            self.visible = false;
            return false;
        }
        if let Some(win) = &mut self.win {
            rctx.refresh_backdrop(&win.host, &mut win.capture, win.bounds, guard);
        }
        self.render(time_sec, i18n, theme, rctx);
        active || !self.closing
    }

    fn read_shared_audio(&mut self, guard: &mut VelorAppState) -> Option<AudioEndpointSnapshot> {
        let snapshot = self.changed_audio(Instant::now());
        if snapshot.is_some() || self.endpoint_missing {
            guard.master_audio = snapshot;
        }
        snapshot
    }

    fn changed_audio(&mut self, now: Instant) -> Option<AudioEndpointSnapshot> {
        if let Some(watch) = self.watch.as_mut() {
            match watch.changed() {
                Ok(false) => return None,
                Ok(true) => {
                    if let Ok((volume_scalar, muted)) = watch.read() {
                        return Some(AudioEndpointSnapshot {
                            volume_scalar,
                            muted,
                        });
                    }
                }
                Err(_) => {}
            }
            self.watch = None;
            self.last_poll = None;
            self.retry = None;
        }
        if self.next_poll().is_some_and(|t| now < t) {
            return None;
        }
        self.last_poll = Some(now);
        if self.retry.is_none_or(|t| t <= now) {
            self.retry = Some(now + Duration::from_secs(2));
            if let Ok(watch) = VolumeWatch::subscribe()
                && let Ok((volume_scalar, muted)) = watch.read()
            {
                self.watch = Some(watch);
                self.endpoint_missing = false;
                return Some(AudioEndpointSnapshot {
                    volume_scalar,
                    muted,
                });
            }
        }
        let snapshot = read_master_audio();
        self.endpoint_missing = snapshot.is_none();
        snapshot
    }

    fn show_audio(
        &mut self,
        mon: &MonitorInfo,
        guard: &mut VelorAppState,
        rctx: &RenderContext,
        bar: Option<&mut crate::top_bar::TopBarController>,
        audio: AudioEndpointSnapshot,
    ) {
        let key = ((audio.volume_scalar * 100.0).round() as i32, audio.muted);
        if self.last_audio.is_none() {
            self.last_audio = Some(key);
            self.volume = audio.volume_scalar;
            self.muted = audio.muted;
            self.bar_spring = Spring::new(if audio.muted {
                0.0
            } else {
                audio.volume_scalar
            });
            return;
        }
        if self.last_audio == Some(key) {
            return;
        }
        self.last_audio = Some(key);
        self.volume = audio.volume_scalar;
        self.muted = audio.muted;
        if let Some(top) = bar
            && top.volume_notice(audio)
        {
            if self.visible {
                self.reset();
            }
            return;
        }
        self.hold_until = Instant::now() + Duration::from_millis(1350);
        self.closing = false;
        if self.win.is_none() {
            self.win = create_osd_window(mon, guard, rctx).ok();
        }
        if !self.visible {
            self.visible = true;
            self.open_spring = new_bloom_spring();
            if let Some(ref win) = self.win {
                win.host.show();
            }
        }
    }

    fn render(
        &mut self,
        time_sec: f32,
        i18n: &i18n::I18nService,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) {
        let Some(ref mut win) = self.win else {
            return;
        };
        let s = win.scale;
        let alpha = self.open_spring.value.clamp(0.0, 1.0);
        let scale_k = 0.88 + 0.12 * alpha;
        let lift_px = (1.0 - alpha) * 10.0 * s;
        let (sw, sh) = win.dcomp.size();
        let pad_px = FLOATING_SHADOW_PAD * s;
        let has_bg = win.capture.as_ref().is_some_and(|c| c.has_valid_frame);
        let bg_srv = has_bg
            .then(|| win.capture.as_ref().map(|c| c.srv()))
            .flatten();
        let dark = crate::control_center_anim::is_dark_tint(theme.tint_color);
        let tint = if dark {
            [0.09, 0.11, 0.16, 0.30]
        } else {
            [0.94, 0.96, 1.0, 0.42]
        };
        let mut rects = [[0.0_f32; 4]; MAX_GLASS_BUBBLES];
        let mut flags = [[0.0_f32; 4]; MAX_GLASS_BUBBLES];
        rects[0] = [
            pad_px + OSD_W_DIP * 0.5 * s,
            pad_px + OSD_H_DIP * 0.5 * s + lift_px,
            OSD_W_DIP * 0.5 * s * scale_k,
            OSD_H_DIP * 0.5 * s * scale_k,
        ];
        flags[0] = [24.0 * s * scale_k, 0.0, 0.0, 0.0];
        rctx.render_engine.render_liquid_bubbles(
            &rctx.gpu.device,
            &rctx.gpu.context,
            &LiquidBubblesRequest {
                rtv: win.dcomp.rtv(),
                width: sw,
                height: sh,
                bg_srv,
                bg_generation: win.capture.as_ref().map_or(0, |c| c.generation),
                uniforms: LiquidBubblesUniforms {
                    sound: rctx.sound,
                    sound_glass: rctx.sound_glass,
                    surface_size: [sw as f32, sh as f32],
                    count: 1.0,
                    alpha,
                    tint_color: tint,
                    rim_color: [1.0, 1.0, 1.0, 0.76],
                    time_sec,
                    has_live_bg: if has_bg { 1.0 } else { 0.0 },
                    cursor_px: [sw as f32 * 0.5, sh as f32 * 0.5],
                    rects,
                    radii_flags: flags,
                },
                icons: &[],
            },
        );
        draw_osd_overlay(
            win,
            alpha,
            lift_px,
            dark,
            self.bar_spring.value,
            self.volume,
            self.muted,
            i18n,
            rctx,
        );
        let _ = win.dcomp.present_immediate();
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_osd_overlay(
    win: &OsdWindow,
    alpha: f32,
    lift_px: f32,
    dark: bool,
    bar_val: f32,
    volume: f32,
    muted: bool,
    i18n: &i18n::I18nService,
    rctx: &RenderContext,
) {
    let Some(ref overlay) = rctx.overlay else {
        return;
    };
    let Ok(surface) = win.dcomp.backbuffer_surface() else {
        return;
    };
    let s = win.scale;
    let fg = if dark {
        [1.0, 1.0, 1.0, 0.96 * alpha]
    } else {
        [0.09, 0.11, 0.16, 0.96 * alpha]
    };
    let ratio = bar_val.clamp(0.0, 1.0);
    let track_x = 46.0 * s;
    let track_w = 124.0 * s;
    let fill_w = (track_w * ratio).max(if ratio > 0.01 { 6.0 * s } else { 0.0 });
    let mut cmds = vec![
        OverlayDrawCmd::RoundedPill {
            x: track_x,
            y: 23.5 * s,
            w: track_w,
            h: 7.0 * s,
            radius: 3.5 * s,
            fill: [fg[0], fg[1], fg[2], 0.22 * alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: track_x,
            y: 23.5 * s,
            w: fill_w,
            h: 7.0 * s,
            radius: 3.5 * s,
            fill: fg,
            border: [0.0; 4],
        },
        if muted {
            OverlayDrawCmd::Text {
                text: i18n.text("island-muted"),
                x: 168.0 * s,
                y: 16.0 * s,
                w: 50.0 * s,
                h: 22.0 * s,
                color: fg,
                size_px: 10.6 * s,
                bold: true,
                align: OverlayTextAlign::Right,
            }
        } else {
            OverlayDrawCmd::TabularText {
                text: format!("{:.0}%", volume * 100.0),
                x: 174.0 * s,
                y: 16.0 * s,
                w: 42.0 * s,
                h: 22.0 * s,
                color: fg,
                size_px: 11.4 * s,
                bold: true,
                align: OverlayTextAlign::Right,
            }
        },
    ];
    push_speaker_icon(26.0 * s, 27.0 * s, s * 0.92, volume, muted, fg, &mut cmds);
    offset_overlay_cmds(
        &mut cmds,
        FLOATING_SHADOW_PAD * s,
        FLOATING_SHADOW_PAD * s + lift_px,
    );
    overlay.draw_on_surface(&surface, &cmds);
}

fn create_osd_window(
    mon: &MonitorInfo,
    guard: &mut VelorAppState,
    rctx: &RenderContext,
) -> Result<OsdWindow, String> {
    let scale = mon.scale_factor().factor();
    let w_px = (OSD_W_DIP * scale).round() as i32;
    let h_px = (OSD_H_DIP * scale).round() as i32;
    let pad_px = (FLOATING_SHADOW_PAD * scale).round() as i32;
    let inner_left = mon.bounds.left + (mon.bounds.width() - w_px) / 2;
    let inner_top = mon.bounds.bottom - (148.0 * scale).round() as i32;
    let bounds = PhysicalRect {
        left: inner_left - pad_px,
        top: inner_top - pad_px,
        right: inner_left + w_px + pad_px,
        bottom: inner_top + h_px + pad_px,
    };
    let (tx, ev_rx) = std::sync::mpsc::channel();
    let host = HostWindow::create_no_activate(bounds, rctx.use_capture, tx)?;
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
    Ok(OsdWindow {
        host,
        ev_rx,
        dcomp,
        capture,
        bounds,
        scale,
    })
}
