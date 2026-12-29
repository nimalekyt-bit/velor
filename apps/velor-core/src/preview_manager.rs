use config::ThemeConfig;
use core_types::{DipRect, DockPosition, MonitorInfo, PhysicalRect};
use i18n::I18nService;
use std::time::Instant;
use win_platform::window_tracker::AppWindowEntry;

use crate::frame_render::RenderContext;
use crate::glass_panel::FLOATING_SHADOW_PAD;
use crate::preview_popup::{CARD_GAP, CARD_H, CARD_W, OUTER_PAD, WindowPreviewPopup};
use crate::state::VelorAppState;

pub struct PreviewManager {
    pending_key: Option<String>,
    hover_since: Option<Instant>,
    leave_since: Option<Instant>,
    active: Option<WindowPreviewPopup>,
}

impl PreviewManager {
    pub fn new() -> Self {
        Self {
            pending_key: None,
            hover_since: None,
            leave_since: None,
            active: None,
        }
    }

    pub fn clear(&mut self) {
        self.active = None;
        self.pending_key = None;
        self.hover_since = None;
        self.leave_since = None;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        smoke_test: bool,
        dt: f32,
        time_sec: f32,
        mon: &MonitorInfo,
        i18n: &I18nService,
        guard: &mut VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) -> bool {
        let blocked = smoke_test
            || (!guard.config.window_previews_enabled && !guard.external_drag_active)
            || guard.dragging_index.is_some()
            || guard.hidden_by_user
            || guard.auto_hidden
            || guard.game_guard_paused;
        if blocked {
            self.active = None;
            self.pending_key = None;
            self.hover_since = None;
            guard.preview_open = false;
            return false;
        }

        self.sync_hover_target(mon, guard, rctx);
        if let Some(ref mut pop) = self.active
            && pop.update_and_render(dt, time_sec, i18n, guard, theme, rctx)
        {
            self.active = None;
            self.leave_since = None;
        }
        guard.preview_open = self.active.is_some();
        guard.preview_open
    }

    fn sync_hover_target(
        &mut self,
        mon: &MonitorInfo,
        guard: &mut VelorAppState,
        rctx: &RenderContext,
    ) {
        let cand = hover_candidate(guard);
        let inside_popup = self.active.as_ref().is_some_and(|p| p.cursor_inside);

        if let Some(exe_path) = cand {
            self.leave_since = None;
            let same_active = self
                .active
                .as_ref()
                .is_some_and(|p| p.exe_path().eq_ignore_ascii_case(&exe_path) && !p.closing);
            if same_active {
                return;
            }
            let same_pending = self
                .pending_key
                .as_deref()
                .is_some_and(|k| k.eq_ignore_ascii_case(&exe_path));
            if !same_pending {
                self.pending_key = Some(exe_path.clone());
                self.hover_since = Some(Instant::now());
            }
            let delay_ms = if guard.external_drag_active {
                520
            } else if self.active.is_some() {
                70
            } else {
                170
            };
            let ready = self
                .hover_since
                .is_some_and(|t| t.elapsed().as_millis() >= delay_ms);
            if ready && let Some(anchor) = guard.hovered_anchor_screen {
                let entries: Vec<_> = guard
                    .windows
                    .iter()
                    .filter(|w| w.exe_path.eq_ignore_ascii_case(&exe_path))
                    .map(|w| AppWindowEntry {
                        id: w.id,
                        title: w.title.clone(),
                        minimized: w.state == core_types::WindowState::Minimized,
                    })
                    .collect();
                if !entries.is_empty() {
                    let scale = mon.scale_factor().factor();
                    let mon_w_dip = mon.bounds.width() as f32 / scale - 48.0;
                    let capacity = (((mon_w_dip - OUTER_PAD * 2.0 + CARD_GAP) / (160.0 + CARD_GAP))
                        as usize)
                        .clamp(1, 6);
                    let count = entries.len().min(capacity);
                    let card_w = ((mon_w_dip - OUTER_PAD * 2.0 - (count - 1) as f32 * CARD_GAP)
                        / count as f32)
                        .clamp(160.0, CARD_W);
                    let inner_w =
                        OUTER_PAD * 2.0 + count as f32 * card_w + (count - 1) as f32 * CARD_GAP;
                    let inner_h = OUTER_PAD * 2.0 + CARD_H;
                    let target_dip =
                        compute_anchor_rect(mon, scale, anchor, inner_w, inner_h, guard);
                    let bounds = dip_to_padded_bounds(target_dip, scale);
                    let prev_morph = self.active.as_ref().map(|p| p.morph());
                    if let Ok(pop) = WindowPreviewPopup::open(
                        &exe_path, entries, count, card_w, target_dip, bounds, mon.bounds, scale,
                        prev_morph, guard, rctx,
                    ) {
                        self.active = Some(pop);
                    }
                }
            }
        } else if !inside_popup {
            self.pending_key = None;
            self.hover_since = None;
            if let Some(ref mut pop) = self.active
                && !pop.closing
            {
                let start = *self.leave_since.get_or_insert_with(Instant::now);
                if start.elapsed().as_millis() >= 280 {
                    pop.closing = true;
                }
            }
        } else {
            self.leave_since = None;
        }
    }
}

fn compute_anchor_rect(
    mon: &MonitorInfo,
    scale: f32,
    anchor: (i32, i32),
    inner_w: f32,
    inner_h: f32,
    guard: &VelorAppState,
) -> DipRect {
    let w_px = inner_w * scale;
    let h_px = inner_h * scale;
    let margin = 12.0 * scale;
    let (mut x, mut y) = match guard.config.position {
        DockPosition::Top => (anchor.0 as f32 - w_px * 0.5, anchor.1 as f32 + 12.0 * scale),
        DockPosition::Left => (anchor.0 as f32 + 18.0 * scale, anchor.1 as f32 - h_px * 0.5),
        DockPosition::Right => (
            anchor.0 as f32 - w_px - 18.0 * scale,
            anchor.1 as f32 - h_px * 0.5,
        ),
        DockPosition::Bottom => (
            anchor.0 as f32 - w_px * 0.5,
            anchor.1 as f32 - h_px - 14.0 * scale,
        ),
    };
    let min_x = mon.bounds.left as f32 + margin;
    let max_x = (mon.bounds.right as f32 - w_px - margin).max(min_x);
    let min_y = mon.bounds.top as f32 + 30.0 * scale;
    let max_y = (mon.bounds.bottom as f32 - h_px - margin).max(min_y);
    x = x.clamp(min_x, max_x);
    y = y.clamp(min_y, max_y);
    DipRect::new(x, y, w_px, h_px)
}

fn dip_to_padded_bounds(target_px: DipRect, scale: f32) -> PhysicalRect {
    let pad = (FLOATING_SHADOW_PAD * scale).round() as i32;
    PhysicalRect {
        left: target_px.x.round() as i32 - pad,
        top: target_px.y.round() as i32 - pad,
        right: (target_px.x + target_px.width).round() as i32 + pad,
        bottom: (target_px.y + target_px.height).round() as i32 + pad,
    }
}

fn hover_candidate(guard: &VelorAppState) -> Option<String> {
    guard
        .hovered_index
        .and_then(|i| guard.apps.get(i))
        .filter(|a| {
            a.window_count > 0
                && (!guard.external_drag_active || a.window_count > 1)
                && a.id != "velor:recycle_bin"
        })
        .map(|a| a.exe_path.clone())
}
