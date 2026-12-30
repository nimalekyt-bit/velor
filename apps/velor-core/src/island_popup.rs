//! Per-monitor card. It owns no timer thread or media poller.
use crate::{
    dynamic_island::{Action, Island, Preset, TimerView},
    frame_render::{RenderContext, capture_static_roi},
    glass_panel::FLOATING_SHADOW_PAD,
    state::VelorAppState,
};
use core_types::{MonitorInfo, PhysicalRect};
use i18n::I18nService;
use render_engine::{DCompSurface, capture_dxgi::DesktopCaptureRoi};
use std::{
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};
use win_platform::window_host::{HostWindow, HostWindowEvent};
mod draw;
#[cfg(all(test, debug_assertions))]
pub(crate) mod frames;
mod layout;
mod motion;
use motion::Motion;
const WIDTH: f32 = 344.;
pub struct IslandPopup {
    host: HostWindow,
    events: Receiver<HostWindowEvent>,
    surface: DCompSurface,
    capture: Option<DesktopCaptureRoi>,
    bounds: PhysicalRect,
    scale: f32,
    anchor: PhysicalRect,
    monitor: MonitorInfo,
    motion: Motion,
    closing: bool,
    dirty: bool,
    timer_page: bool,
    hover: Option<usize>,
    press: Option<usize>,
    seek_armed: bool,
    next: Option<Instant>,
    progress_at: Option<Instant>,
    opened_at: Instant,
    stamp: (u64, TimerView, [u8; 5]),
    dismiss: Option<win_platform::popup_events::Watch>,
}
impl IslandPopup {
    pub fn open(
        mon: &MonitorInfo,
        anchor: PhysicalRect,
        island: &Island,
        g: &mut VelorAppState,
        rctx: &RenderContext,
    ) -> Result<Self, String> {
        let timer_page = island.timer_page();
        let height = layout::height(timer_page);
        let (scale, bounds) = layout::place(mon, anchor, height);
        let (tx, events) = std::sync::mpsc::channel();
        let host = HostWindow::create_no_activate(
            bounds,
            !g.config.screenshot_friendly && rctx.use_capture,
            tx,
        )?;
        let surface = DCompSurface::create(&rctx.gpu.device, host.hwnd(), bounds)?;
        let mut capture = DesktopCaptureRoi::new(
            &rctx.gpu.device,
            bounds.width() as u32,
            bounds.height() as u32,
        )
        .ok();
        let fixture = fixture();
        if !fixture
            && !rctx.use_capture
            && let Some(cap) = &mut capture
        {
            capture_static_roi(bounds, mon.bounds, cap, &rctx.gpu, g);
        }
        let dismiss = if fixture {
            None
        } else {
            host.show();
            win_platform::popup_events::Watch::subscribe(host.hwnd(), bounds, anchor)
        };
        Ok(Self {
            host,
            events,
            surface,
            capture,
            bounds,
            scale,
            anchor,
            monitor: mon.clone(),
            motion: Motion::new(88., island.accent()),
            closing: false,
            dirty: true,
            timer_page,
            hover: None,
            press: None,
            seek_armed: false,
            next: None,
            progress_at: None,
            opened_at: Instant::now(),
            stamp: (island.revision(), island.timer_view(), island.equalizer()),
            dismiss,
        })
    }
    pub fn deadline(&self) -> Option<Instant> {
        self.next
    }
    pub fn tick(
        &mut self,
        island: &mut Island,
        dt: f32,
        now: Instant,
        g: &mut VelorAppState,
        rctx: &mut RenderContext,
        i18n: &I18nService,
    ) -> (bool, bool) {
        let outputs = self.input(island, now);
        self.closing = !island.expanded();
        if self.timer_page != island.timer_page() {
            self.timer_page = island.timer_page();
            self.resize(g, rctx);
            self.dirty = true;
        }
        let stamp = (island.revision(), island.timer_view(), island.equalizer());
        self.dirty |= self.stamp != stamp;
        self.stamp = stamp;
        let playing = island.media().is_some_and(|m| m.is_playing);
        self.dirty |= self.motion.tick(
            dt,
            g.config.animation_preset == config::AnimationPreset::ReduceMotion,
            self.closing,
            WIDTH,
            layout::height(self.timer_page),
            island.accent(),
            playing,
            self.hover,
            self.press,
        );
        if self.closing && self.motion.settled() {
            return (true, outputs);
        }
        let progress = playing
            && !self.timer_page
            && !self.closing
            && island.media().is_some_and(|m| {
                m.timeline
                    .as_ref()
                    .is_some_and(|t| t.position_at(now, true) < t.duration)
            });
        if !progress {
            self.progress_at = None;
        }
        if self.progress_at.is_some_and(|t| now >= t) {
            self.progress_at = None;
            self.dirty = true;
        }
        if self.dirty {
            self.dirty = false;
            island.sync_art(&rctx.gpu);
            self.render(island, now, g, rctx, i18n);
        }
        if progress && self.progress_at.is_none() {
            self.progress_at = Some(now + Duration::from_secs(1));
        }
        self.next = [
            (!self.motion.settled()).then_some(
                now + if g.on_battery {
                    Duration::from_millis(33)
                } else {
                    motion::FRAME
                },
            ),
            self.progress_at,
        ]
        .into_iter()
        .flatten()
        .min();
        (false, outputs)
    }
    fn resize(&mut self, g: &mut VelorAppState, rctx: &mut RenderContext) {
        let (scale, bounds) =
            layout::place(&self.monitor, self.anchor, layout::height(self.timer_page));
        if self
            .surface
            .resize(
                &rctx.gpu.device,
                bounds.width() as u32,
                bounds.height() as u32,
            )
            .is_err()
        {
            return;
        }
        self.dismiss = None;
        self.bounds = bounds;
        self.scale = scale;
        self.host.set_bounds(bounds);
        if let Some(cap) = &mut self.capture {
            let _ = cap.resize(
                &rctx.gpu.device,
                bounds.width() as u32,
                bounds.height() as u32,
            );
            if !fixture() {
                capture_static_roi(bounds, self.monitor.bounds, cap, &rctx.gpu, g);
            }
        }
        if !fixture() {
            self.dismiss =
                win_platform::popup_events::Watch::subscribe(self.host.hwnd(), bounds, self.anchor);
        }
    }
    fn input(&mut self, island: &mut Island, now: Instant) -> bool {
        let mut outputs = false;
        while let Ok(event) = self.events.try_recv() {
            match event {
                HostWindowEvent::CursorMoved(x, y) => {
                    self.hover = self.hit(x, y);
                }
                HostWindowEvent::CursorLeft => {
                    self.hover = None;
                    self.press = None;
                }
                HostWindowEvent::LeftDown(x, y) => {
                    self.press = self.hit(x, y);
                    self.seek_armed = self.seek_fraction(x, y).is_some();
                }
                HostWindowEvent::LeftClick(x, y) => {
                    if self.seek_armed {
                        self.seek_at(x, y, island);
                    }
                    self.seek_armed = false;
                    let hit = self.hit(x, y);
                    if let Some(id) = hit
                        && hit == self.press
                    {
                        outputs |= self.activate(id, island, now);
                    }
                    self.press = None;
                }
                HostWindowEvent::MouseWheel { delta, .. } => {
                    if self.timer_page && !self.closing && delta != 0 {
                        let step = if delta > 0 { 60 } else { -60 };
                        island.adjust_timer(step, now);
                        self.dirty = true;
                    }
                }
                ref event if crate::popup_host::dismiss(event) => {
                    island.set_expanded(false);
                }
                _ => {}
            }
        }
        outputs
    }
    fn seek_at(&self, x: i32, y: i32, island: &Island) {
        let Some(fraction) = self.seek_fraction(x, y) else {
            return;
        };
        if let Some(media) = island.media()
            && media.can_seek
            && let Some(timeline) = &media.timeline
        {
            tray_widgets::media_smtc::seek(timeline.duration.mul_f32(fraction), media);
        }
    }
    fn seek_fraction(&self, x: i32, y: i32) -> Option<f32> {
        if self.timer_page
            || self.closing
            || self.motion.controls_alpha(layout::height(false)) < 0.9
        {
            return None;
        }
        let [left, top, _, _] = self.body();
        let x = (x as f32 - left) / self.scale;
        let y = (y as f32 - top) / self.scale;
        if !(18.0..=WIDTH - 18.).contains(&x) || !(80.0..=96.).contains(&y) {
            return None;
        }
        Some(((x - 18.) / (WIDTH - 36.)).clamp(0., 1.))
    }
    fn hit(&self, x: i32, y: i32) -> Option<usize> {
        if self.closing || self.motion.controls_alpha(layout::height(self.timer_page)) < 0.7 {
            return None;
        }
        let [left, top, _, _] = self.body();
        let x = (x as f32 - left) / self.scale;
        let y = (y as f32 - top) / self.scale;
        layout::buttons(self.timer_page)
            .into_iter()
            .find(|b| b.contains(x, y))
            .map(|b| b.id)
    }
    fn activate(&mut self, id: usize, island: &mut Island, now: Instant) -> bool {
        if id == 8 {
            island.set_expanded(false);
            return false;
        }
        if self.timer_page {
            match id {
                0 => island.start_timer(Preset::Five, now),
                1 => island.start_timer(Preset::Fifteen, now),
                2 => island.start_timer(Preset::Focus, now),
                3 => island.toggle_timer(now),
                4 => island.reset_timer(),
                7 => island.player_page(),
                9 => island.adjust_timer(-5 * 60, now),
                10 => island.adjust_timer(-60, now),
                11 => island.adjust_timer(60, now),
                12 => island.adjust_timer(5 * 60, now),
                _ => {}
            }
        } else {
            match id {
                0 => send(Action::Previous),
                1 => send(Action::PlayPause),
                2 => send(Action::Next),
                3 => island.show_timer(),
                4 => {
                    island.set_expanded(false);
                    return true;
                }
                _ => {}
            }
        }
        false
    }
    fn body(&self) -> [f32; 4] {
        let s = self.scale;
        let w = self.motion.width.value.max(22.) * s;
        [
            self.surface.size().0 as f32 * 0.5 - w * 0.5,
            FLOATING_SHADOW_PAD * s,
            w,
            self.motion.height.value.max(22.) * s,
        ]
    }
}
impl Drop for IslandPopup {
    fn drop(&mut self) {
        self.dismiss = None;
    }
}
fn send(action: Action) {
    use tray_widgets::media_smtc::*;
    match action {
        Action::Previous => send_media_prev(),
        Action::PlayPause => send_media_play_pause(),
        Action::Next => send_media_next(),
    }
}
fn fixture() -> bool {
    #[cfg(all(test, debug_assertions))]
    {
        crate::popup_frames::enabled()
    }
    #[cfg(not(all(test, debug_assertions)))]
    {
        false
    }
}
