use super::{DesktopCaptureRoi, GpuDevice, PhysicalRect, RenderContext, VelorAppState};
use config::schema::LiveWallpaperMode;
use win_platform::window_host::HostWindow;

pub fn capture_static_roi(
    bounds: PhysicalRect,
    mon_bounds: PhysicalRect,
    cap: &mut DesktopCaptureRoi,
    gpu: &GpuDevice,
    guard: &mut VelorAppState,
) {
    if guard.config.live_wallpaper_mode != LiveWallpaperMode::Off {
        cap.invalidate();
        return;
    }
    let bgra = win_platform::image_decode::sample_wallpaper_roi_bgra(bounds, mon_bounds)
        .or_else(|| win_platform::desktop_snapshot::capture_desktop_roi_bgra(bounds));
    if let Some(bgra) = bgra {
        let w = bounds.width().max(1) as u32;
        let h = bounds.height().max(1) as u32;
        if cap.upload_bgra_fallback(&gpu.context, w, h, &bgra) {
            guard.background_luma =
                render_engine::luminance::estimate_luma_from_rgba_sample(&bgra).background_luma;
        }
    }
}

impl RenderContext {
    /// Keep the ROI, host affinity and source in sync even for windows already open on a mode switch.
    pub fn refresh_backdrop(
        &mut self,
        host: &HostWindow,
        capture: &mut Option<DesktopCaptureRoi>,
        bounds: PhysicalRect,
        guard: &VelorAppState,
    ) -> bool {
        let Some(cap) = capture else { return false };
        let center = (
            bounds.left + bounds.width() / 2,
            bounds.top + bounds.height() / 2,
        );
        if guard.session_locked
            || guard.monitors.iter().any(|m| {
                guard.fullscreen_on(m.id)
                    && (m.bounds.left..m.bounds.right).contains(&center.0)
                    && (m.bounds.top..m.bounds.bottom).contains(&center.1)
            })
        {
            return false;
        }
        let live = guard.config.live_wallpaper_mode != LiveWallpaperMode::Off;
        let switched = cap.sync_source(self.use_capture, live);
        if switched {
            host.set_exclude_from_capture(self.use_capture);
        }
        if self.use_capture {
            let changed = cap.try_acquire_roi(&self.gpu.device, &self.gpu.context, bounds);
            if cap.desktop_frame || !live {
                return changed || switched;
            }
        }
        if live {
            return self.wallpapers.sample(&self.gpu, cap, bounds) || switched;
        }
        if switched || !cap.has_valid_frame {
            let cx = bounds.left + bounds.width() / 2;
            let cy = bounds.top + bounds.height() / 2;
            if let Some(mon) = guard.monitors.iter().find(|m| {
                (m.bounds.left..m.bounds.right).contains(&cx)
                    && (m.bounds.top..m.bounds.bottom).contains(&cy)
            }) && let Some(bytes) =
                win_platform::image_decode::sample_wallpaper_roi_bgra(bounds, mon.bounds)
            {
                return cap.upload_bgra_fallback(
                    &self.gpu.context,
                    bounds.width().max(1) as u32,
                    bounds.height().max(1) as u32,
                    &bytes,
                );
            }
        }
        switched
    }
}

pub fn check_dock_cover(
    guard: &mut VelorAppState,
    mon: &core_types::MonitorInfo,
    frame: &physics::layout::LayoutFrame,
    r: &mut RenderContext,
    now: std::time::Instant,
) {
    if guard.game_guard_paused
        || guard.session_locked
        || guard.hidden_by_user
        || r.capture.as_ref().is_none_or(|c| c.desktop_frame)
    {
        return;
    }
    if guard
        .cover_checked
        .is_some_and(|t| now.duration_since(t).as_millis() < 55)
    {
        return;
    }
    guard.cover_checked = Some(now);
    let island = super::main_dock_island(frame, guard.config.layout);
    let scale = mon.scale_factor().factor();
    let x = mon.bounds.left + (island.x * scale).round() as i32;
    let y = mon.bounds.top + (island.y * scale).round() as i32;
    let rect = PhysicalRect {
        left: x,
        top: y,
        right: x + (island.width * scale) as i32,
        bottom: y + (island.height * scale) as i32,
    };
    let covered = win_platform::window_tracker::covered_by_app(rect);
    if covered != guard.dock_covered {
        guard.dock_covered = covered;
        r.scheduler.request_redraw();
    }
}
