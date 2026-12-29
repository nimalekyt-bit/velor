//! Share immutable resources and the application model, while each display
//! owns its swapchain, capture and interaction state on the same UI thread.
use super::{
    Instant, MonitorInfo, PhysicalRect, RenderContext, ThemeConfig, TopBarAction, VelorAppState,
};
use crate::{
    actions, device_recovery::frame_to_abs_rect, dock_model::build_layout_frame,
    intellihide::IntelliHideController,
};
use physics::Spring;
use render_engine::{DCompSurface, capture_dxgi::DesktopCaptureRoi};
use std::{
    mem::swap,
    sync::mpsc::{Receiver, channel},
    time::Duration,
};
use win_platform::window_host::{HostWindow, HostWindowEvent};
struct Local {
    cursor_local_dip: Option<(f32, f32)>,
    hovered_index: Option<usize>,
    hovered_anchor_screen: Option<(i32, i32)>,
    preview_open: bool,
    pressed_index: Option<usize>,
    drag_origin_dip: Option<(f32, f32)>,
    dragging_index: Option<usize>,
    drag_cursor_dip: Option<(f32, f32)>,
    drag_poof_alpha: f32,
    external_drag_active: bool,
    drag_reveal: crate::drag_reveal::Dwell,
    external_drag_slot: Option<usize>,
    external_drag_gap: Spring,
    external_drag_axis_dip: Spring,
    auto_hidden: bool,
    game_guard_paused: bool,
    hide_spring: Spring,
    tooltip: crate::dock_drop_ui::DockTooltip,
    hover_presence: Spring,
    cursor_smooth_x: Spring,
    cursor_smooth_y: Spring,
    cursor_tracker_init: bool,
    island_width_spring: Spring,
    icon_ids: Vec<String>,
    icon_scales: Vec<Spring>,
    icon_x_offsets: Vec<Spring>,
    icon_bounce_y: Vec<Spring>,
    icon_glows: Vec<Spring>,
    icon_focus: Vec<Spring>,
    background_luma: f32,
    dock_covered: bool,
    cover_checked: Option<std::time::Instant>,
    click_ripples: Vec<crate::dock_fx::ClickRipple>,
}
impl Local {
    fn new() -> Self {
        Self {
            cursor_local_dip: Default::default(),
            hovered_index: Default::default(),
            hovered_anchor_screen: Default::default(),
            preview_open: Default::default(),
            pressed_index: Default::default(),
            drag_origin_dip: Default::default(),
            dragging_index: Default::default(),
            drag_cursor_dip: Default::default(),
            drag_poof_alpha: 1.,
            external_drag_active: Default::default(),
            drag_reveal: Default::default(),
            external_drag_slot: Default::default(),
            external_drag_gap: Spring::new(0.),
            external_drag_axis_dip: Spring::new(0.),
            auto_hidden: Default::default(),
            game_guard_paused: Default::default(),
            hide_spring: Spring::new(0.),
            tooltip: Default::default(),
            hover_presence: Spring::new(0.),
            cursor_smooth_x: Spring::new(0.),
            cursor_smooth_y: Spring::new(0.),
            cursor_tracker_init: Default::default(),
            island_width_spring: Spring::new(0.),
            icon_ids: Default::default(),
            icon_scales: Default::default(),
            icon_x_offsets: Default::default(),
            icon_bounce_y: Default::default(),
            icon_glows: Default::default(),
            icon_focus: Default::default(),
            background_luma: 0.25,
            dock_covered: Default::default(),
            cover_checked: Default::default(),
            click_ripples: Default::default(),
        }
    }
    fn exchange(&mut self, g: &mut VelorAppState) {
        swap(&mut self.cursor_local_dip, &mut g.cursor_local_dip);
        swap(&mut self.hovered_index, &mut g.hovered_index);
        swap(
            &mut self.hovered_anchor_screen,
            &mut g.hovered_anchor_screen,
        );
        swap(&mut self.preview_open, &mut g.preview_open);
        swap(&mut self.pressed_index, &mut g.pressed_index);
        swap(&mut self.drag_origin_dip, &mut g.drag_origin_dip);
        swap(&mut self.dragging_index, &mut g.dragging_index);
        swap(&mut self.drag_cursor_dip, &mut g.drag_cursor_dip);
        swap(&mut self.drag_poof_alpha, &mut g.drag_poof_alpha);
        swap(&mut self.external_drag_active, &mut g.external_drag_active);
        swap(&mut self.drag_reveal, &mut g.drag_reveal);
        swap(&mut self.external_drag_slot, &mut g.external_drag_slot);
        swap(&mut self.external_drag_gap, &mut g.external_drag_gap);
        swap(
            &mut self.external_drag_axis_dip,
            &mut g.external_drag_axis_dip,
        );
        swap(&mut self.auto_hidden, &mut g.auto_hidden);
        swap(&mut self.game_guard_paused, &mut g.game_guard_paused);
        swap(&mut self.hide_spring, &mut g.hide_spring);
        swap(&mut self.tooltip, &mut g.tooltip);
        swap(&mut self.hover_presence, &mut g.hover_presence);
        swap(&mut self.cursor_smooth_x, &mut g.cursor_smooth_x);
        swap(&mut self.cursor_smooth_y, &mut g.cursor_smooth_y);
        swap(&mut self.cursor_tracker_init, &mut g.cursor_tracker_init);
        swap(&mut self.island_width_spring, &mut g.island_width_spring);
        swap(&mut self.icon_ids, &mut g.icon_ids);
        swap(&mut self.icon_scales, &mut g.icon_scales);
        swap(&mut self.icon_x_offsets, &mut g.icon_x_offsets);
        swap(&mut self.icon_bounce_y, &mut g.icon_bounce_y);
        swap(&mut self.icon_glows, &mut g.icon_glows);
        swap(&mut self.icon_focus, &mut g.icon_focus);
        swap(&mut self.background_luma, &mut g.background_luma);
        swap(&mut self.dock_covered, &mut g.dock_covered);
        swap(&mut self.cover_checked, &mut g.cover_checked);
        swap(&mut self.click_ripples, &mut g.click_ripples);
    }
}
#[derive(Default)]
pub(super) struct Docks {
    items: Vec<Dock>,
    pub next: Option<Instant>,
    retry: Option<Instant>,
}
struct Dock {
    surface: DCompSurface,
    host: HostWindow,
    events: Receiver<HostWindowEvent>,
    mon: MonitorInfo,
    bounds: PhysicalRect,
    capture: Option<DesktopCaptureRoi>,
    local: Local,
    hide: IntelliHideController,
    shown: bool,
    dirty: bool,
    last: Option<Instant>,
    due: Instant,
    settled: bool,
}
fn permitted(smoke: bool, safe: bool, opt: bool, locked: bool) -> bool {
    opt && !smoke && !safe && !locked
}
impl Docks {
    pub fn invalidate(&mut self) {
        for d in &mut self.items {
            d.dirty = true;
        }
    }
    #[allow(clippy::too_many_lines)]
    pub fn tick(
        &mut self,
        smoke: bool,
        dt: f32,
        time: f32,
        g: &mut VelorAppState,
        theme: &ThemeConfig,
        r: &mut RenderContext,
    ) -> Vec<(MonitorInfo, TopBarAction)> {
        self.next = None;
        let mut actions = vec![];
        if !permitted(
            smoke,
            g.safe_mode,
            g.config.display.multi_monitor_docks,
            g.session_locked,
        ) {
            self.items.clear();
            return actions;
        }
        let now = Instant::now();
        let primary = g
            .monitors
            .iter()
            .find(|m| m.is_primary)
            .or_else(|| g.monitors.first())
            .map(|m| m.id);
        self.items.retain(|d| {
            g.monitors.iter().any(|m| {
                Some(m.id) != primary && super::monitor_sig(m) == super::monitor_sig(&d.mon)
            })
        });
        if self.retry.is_none_or(|t| now >= t) {
            for m in g.monitors.iter().filter(|m| Some(m.id) != primary) {
                if !self.items.iter().any(|d| d.mon.id == m.id) {
                    match Dock::create(m, g, r) {
                        Ok(d) => self.items.push(d),
                        Err(e) => {
                            tracing::warn!(%e,"secondary dock unavailable");
                            self.retry = Some(now + Duration::from_secs(3));
                        }
                    }
                }
            }
        }
        for d in &mut self.items {
            if g.fullscreen_on(d.mon.id) || g.hidden_by_user || g.gpu_recovery_needed {
                if d.shown {
                    d.host.hide();
                    d.shown = false;
                    d.local = Local::new();
                }
                while d.events.try_recv().is_ok() {}
                continue;
            }
            if let Some(m) = g.monitors.iter().find(|m| m.id == d.mon.id) {
                d.mon.work_area = m.work_area;
            }
            d.local.exchange(g);
            swap(&mut d.surface, &mut r.dcomp);
            swap(&mut d.capture, &mut r.capture);
            g.secondary_pass = true;
            let action = d.draw(dt, time, g, theme, r);
            g.secondary_pass = false;
            swap(&mut d.capture, &mut r.capture);
            swap(&mut d.surface, &mut r.dcomp);
            d.local.exchange(g);
            if let Some(a) = action {
                actions.push((d.mon.clone(), a));
            }
            let next = d.due;
            self.next = Some(self.next.map_or(next, |v| v.min(next)));
        }
        actions
    }
}
impl Dock {
    fn create(mon: &MonitorInfo, g: &VelorAppState, r: &RenderContext) -> Result<Self, String> {
        let (tx, events) = channel();
        let bounds = frame_to_abs_rect(mon, &build_layout_frame(mon, g));
        let host = HostWindow::create_no_activate(bounds, r.use_capture, tx)?;
        let surface = DCompSurface::create(&r.gpu.device, host.hwnd(), bounds)?;
        let capture = DesktopCaptureRoi::new(
            &r.gpu.device,
            bounds.width().max(1) as u32,
            bounds.height().max(1) as u32,
        )
        .ok();
        Ok(Self {
            mon: mon.clone(),
            bounds,
            events,
            host,
            surface,
            capture,
            local: Local::new(),
            hide: IntelliHideController::new(),
            shown: false,
            dirty: true,
            last: None,
            due: Instant::now(),
            settled: false,
        })
    }
    fn input(&mut self, g: &mut VelorAppState) -> Option<TopBarAction> {
        let mut action = None;
        let frame = build_layout_frame(&self.mon, g);
        let scale = self.mon.scale_factor().factor();
        let to_dip = |x: i32, y: i32| {
            (
                frame.surface_bounds.x + x as f32 / scale,
                frame.surface_bounds.y + y as f32 / scale,
            )
        };
        for ev in self.events.try_iter() {
            self.due = Instant::now();
            match ev {
                HostWindowEvent::CursorMoved(x, y) => {
                    let (x, y) = to_dip(x, y);
                    g.cursor_local_dip = Some((x, y));
                    g.hovered_index = actions::hit_test_dock_visual(g, &frame, x, y);
                }
                HostWindowEvent::CursorLeft => {
                    g.cursor_local_dip = None;
                    g.hovered_index = None;
                    g.pressed_index = None;
                }
                HostWindowEvent::LeftDown(x, y) => {
                    let (x, y) = to_dip(x, y);
                    actions::handle_left_down(g, &frame, x, y);
                }
                HostWindowEvent::LeftClick(x, y) => {
                    let (x, y) = to_dip(x, y);
                    if g.pressed_index.is_some()
                        && actions::hit_test_dock_visual(g, &frame, x, y) == g.pressed_index
                    {
                        actions::handle_left_click(g, &self.host, &frame, x, y);
                    }
                    g.pressed_index = None;
                }
                HostWindowEvent::MiddleClick(x, y) => {
                    let (x, y) = to_dip(x, y);
                    actions::handle_middle_click(g, &frame, x, y);
                }
                HostWindowEvent::RightClick {
                    screen_x, screen_y, ..
                } => action = Some(TopBarAction::OpenDockMenu(screen_x, screen_y)),
                _ => {}
            }
        }
        action
    }
    fn resize(&mut self, next: PhysicalRect, r: &mut RenderContext) -> bool {
        if next != self.bounds {
            let (w, h) = (next.width().max(1) as u32, next.height().max(1) as u32);
            if r.dcomp.resize(&r.gpu.device, w, h).is_err() {
                self.host.hide();
                self.shown = false;
                return false;
            }
            self.host.set_bounds(next);
            self.bounds = next;
            self.dirty = true;
            if let Some(cap) = &mut r.capture {
                let _ = cap.resize(&r.gpu.device, w, h);
            }
        }
        true
    }

    fn needs_present(
        &mut self,
        next: PhysicalRect,
        was_settled: bool,
        frame: &physics::layout::LayoutFrame,
        g: &mut VelorAppState,
        r: &mut RenderContext,
    ) -> bool {
        let mut cap = r.capture.take();
        if self.dirty
            && !r.use_capture
            && let Some(c) = &mut cap
        {
            crate::frame_render::capture_static_roi(next, self.mon.bounds, c, &r.gpu, g);
        }
        let changed = r.refresh_backdrop(&self.host, &mut cap, next, g);
        r.capture = cap;
        let covered = g.dock_covered;
        crate::frame_render::check_dock_cover(g, &self.mon, frame, r, Instant::now());
        if self.shown
            && was_settled
            && self.settled
            && !self.dirty
            && !changed
            && covered == g.dock_covered
            && r.scheduler.sleeping
            && !g.backdrop_refresh_requested
        {
            return false;
        }
        self.dirty = false;
        true
    }

    fn draw(
        &mut self,
        dt: f32,
        time: f32,
        g: &mut VelorAppState,
        theme: &ThemeConfig,
        r: &mut RenderContext,
    ) -> Option<TopBarAction> {
        let action = self.input(g);
        let now = Instant::now();
        let reactive = crate::sound::dock_active(g) || g.sound.repaint;
        if self.shown
            && now < self.due
            && !self.dirty
            && !(self.settled
                && (reactive || !r.scheduler.sleeping || g.backdrop_refresh_requested))
        {
            return action;
        }
        let dt = self.last.replace(now).map_or(dt, |last| {
            now.saturating_duration_since(last).as_secs_f32().min(0.05)
        });
        self.due = now
            + Duration::from_secs_f64(
                1. / f64::from(if g.cursor_local_dip.is_some() {
                    self.mon.refresh_hz.clamp(30, 144)
                } else {
                    30
                }),
            );
        let frame = build_layout_frame(&self.mon, g);
        self.hide.update(
            Instant::now(),
            &self.mon,
            &frame,
            g,
            &[self.host.hwnd().0 as isize],
            false,
        );
        g.auto_hidden = self.hide.is_auto_hidden;
        let hiding = g.tick_hide_spring(dt);
        let frame = build_layout_frame(&self.mon, g);
        let icons = g.sync_icon_springs(&frame, dt);
        let ripples = crate::dock_fx::step_click_ripples(g, dt);
        let was_settled = self.settled;
        self.settled = !(hiding
            || icons
            || ripples
            || reactive
            || g.cursor_local_dip.is_some()
            || crate::glow_style::is_animated_glow(&g.config, theme)
            || g.config.live_wallpaper_mode != config::schema::LiveWallpaperMode::Off);
        if self.settled {
            self.due = now
                + Duration::from_millis(if g.config.smart_autohide {
                    32
                } else if r.use_capture {
                    100
                } else {
                    900
                });
        }
        let next = frame_to_abs_rect(&self.mon, &frame);
        if !self.resize(next, r) {
            return action;
        }
        if !self.needs_present(next, was_settled, &frame, g, r) {
            return action;
        }
        crate::frame_render::render_single_frame(&self.mon, &frame, theme, time, dt, g, r);
        if !self.shown {
            self.host.show();
            self.shown = true;
        }
        action
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_state_starts_without_hover_or_press() {
        let a = Local::new();
        assert!(a.cursor_local_dip.is_none() && a.pressed_index.is_none());
        assert!(a.click_ripples.is_empty() && a.icon_ids.is_empty());
        assert!(!a.game_guard_paused && !a.external_drag_active);
    }
    #[test]
    fn additional_outputs_require_explicit_opt_in() {
        for mask in 0..16 {
            assert_eq!(
                permitted(mask & 1 != 0, mask & 2 != 0, mask & 4 != 0, mask & 8 != 0),
                mask == 4
            );
        }
    }
}
