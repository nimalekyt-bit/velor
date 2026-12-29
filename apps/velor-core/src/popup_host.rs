//! Shared allocation, positioning and input for transient shell windows.
use crate::{
    frame_render::{RenderContext, capture_static_roi},
    glass_panel::FLOATING_SHADOW_PAD,
    state::VelorAppState,
};
use config::schema::AnimationPreset;
use core_types::{MonitorInfo, PhysicalRect};
use physics::{Spring, SpringParams};
use render_engine::{DCompSurface, capture_dxgi::DesktopCaptureRoi};
use std::sync::mpsc::Receiver;
use win_platform::window_host::{HostWindow, HostWindowEvent};

pub struct PopupHost {
    pub host: HostWindow,
    pub ev_rx: Receiver<HostWindowEvent>,
    pub dcomp: DCompSurface,
    pub capture: Option<DesktopCaptureRoi>,
}

impl PopupHost {
    pub fn open(
        mon: &MonitorInfo,
        bounds: PhysicalRect,
        guard: &mut VelorAppState,
        rctx: &RenderContext,
    ) -> Result<Self, String> {
        let (tx, ev_rx) = std::sync::mpsc::channel();
        let host = HostWindow::create_popup(bounds, rctx.use_capture, tx)?;
        let dcomp = DCompSurface::create(&rctx.gpu.device, host.hwnd(), bounds)?;
        let mut capture = DesktopCaptureRoi::new(
            &rctx.gpu.device,
            bounds.width().max(1) as u32,
            bounds.height().max(1) as u32,
        )
        .ok();
        #[cfg(all(test, debug_assertions))]
        if crate::popup_frames::enabled() {
            return Ok(Self {
                host,
                ev_rx,
                dcomp,
                capture,
            });
        }
        if !rctx.use_capture
            && let Some(cap) = &mut capture
        {
            capture_static_roi(bounds, mon.bounds, cap, &rctx.gpu, guard);
        }
        host.show_activated();
        Ok(Self {
            host,
            ev_rx,
            dcomp,
            capture,
        })
    }
}

pub fn top_right(mon: PhysicalRect, dpi: f32, width: f32, height: f32) -> (f32, PhysicalRect) {
    let scale = dpi
        .min(mon.width() as f32 / (width + 2. * FLOATING_SHADOW_PAD))
        .min(mon.height() as f32 / (height + 34. + FLOATING_SHADOW_PAD));
    let pad = (FLOATING_SHADOW_PAD * scale).round() as i32;
    let right = mon.right - (12. * scale).round() as i32;
    let top = mon.top + (34. * scale).round() as i32;
    (
        scale,
        PhysicalRect {
            left: right - (width * scale).round() as i32 - pad,
            top: top - pad,
            right: right + pad,
            bottom: top + (height * scale).round() as i32 + pad,
        },
    )
}

pub fn dismiss(event: &HostWindowEvent) -> bool {
    matches!(
        event,
        HostWindowEvent::KeyDown(27)
            | HostWindowEvent::FocusLost
            | HostWindowEvent::Closed
            | HostWindowEvent::DpiChanged(_)
    )
}

pub fn navigate(key: u16, current: Option<usize>, len: usize, columns: usize) -> Option<usize> {
    let last = len.checked_sub(1)?;
    let index = current.unwrap_or(0).min(last);
    Some(match key {
        36 => 0,
        35 => last,
        37 => index.saturating_sub(1),
        38 => index.saturating_sub(columns),
        9 | 39 => current.map_or(0, |_| (index + 1) % len),
        40 => current.map_or(0, |_| (index + columns).min(last)),
        _ => return None,
    })
}

pub fn new_bloom_spring() -> Spring {
    let mut s = Spring::new(0.04);
    s.velocity = 4.2;
    s.set_target(1.0);
    s
}

pub fn step_popup_bloom(
    spring: &mut Spring,
    closing: bool,
    dt: f32,
    preset: AnimationPreset,
) -> bool {
    spring.set_target(if closing { 0.0 } else { 1.0 });
    if preset == AnimationPreset::ReduceMotion {
        let changed = spring.value != spring.target || spring.velocity != 0.;
        *spring = Spring::new(spring.target);
        return changed;
    }
    let params = if closing {
        SpringParams {
            stiffness: 420.0,
            damping: 32.0,
        }
    } else {
        SpringParams {
            stiffness: 360.0,
            damping: 27.0,
        }
    };
    spring.step(dt, params)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bloom_stops_requesting_frames_after_open_and_close() {
        for preset in [AnimationPreset::MacOs, AnimationPreset::ReduceMotion] {
            let mut spring = new_bloom_spring();
            for closing in [false, true] {
                for _ in 0..240 {
                    step_popup_bloom(&mut spring, closing, 1. / 120., preset);
                }
                assert!(spring.is_settled());
                for _ in 0..100 {
                    assert!(!step_popup_bloom(&mut spring, closing, 1. / 120., preset));
                }
            }
        }
    }
    #[test]
    fn small_high_dpi_monitor_keeps_controls_reachable() {
        let mon = PhysicalRect {
            left: -1280,
            top: -200,
            right: 0,
            bottom: 520,
        };
        for dpi in [1., 1.25, 1.5, 2.] {
            let (scale, b) = top_right(mon, dpi, 360., 560.);
            assert!(scale <= dpi && b.left >= mon.left && b.top >= mon.top);
            assert!(
                b.bottom <= mon.bottom + 1
                    && b.right - (scale * FLOATING_SHADOW_PAD) as i32 <= mon.right
            );
        }
    }
    #[test]
    fn motion_reduction_settles_in_one_frame() {
        let mut s = new_bloom_spring();
        for close in [false, true, false] {
            assert!(step_popup_bloom(
                &mut s,
                close,
                0.016,
                AnimationPreset::ReduceMotion
            ));
            assert_eq!(s.value, if close { 0. } else { 1. });
            assert_eq!(s.velocity, 0.);
        }
    }
    #[test]
    fn navigation_survives_disappearing_entries() {
        assert_eq!(navigate(40, Some(3), 0, 4), None);
        assert_eq!(navigate(40, Some(3), 6, 4), Some(5));
        assert_eq!(navigate(38, Some(9), 6, 4), Some(1));
        assert_eq!(navigate(9, Some(5), 6, 4), Some(0));
    }
}
