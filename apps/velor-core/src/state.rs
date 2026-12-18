use config::VelorConfig;
use core_types::{DockPosition, LayoutMode, MaterialKind, MonitorInfo};
use diagnostics::{FlightRecorder, PerfHudMetrics, WireframeOverlayState, sample_process_handles};
use i18n::I18nService;
use ipc::RuntimeStatsSnapshot;
use physics::Spring;
use physics::layout::LayoutFrame;
use std::collections::HashMap;

use crate::dock_model::{append_recycle_bin, merge_pinned_and_running};

pub struct VelorAppState {
    pub config: VelorConfig,
    pub monitors: Vec<MonitorInfo>,
    pub apps: Vec<core_types::AppItem>,
    pub pinned_count: usize,
    pub cursor_local_dip: Option<(f32, f32)>,
    pub hovered_index: Option<usize>,
    pub hovered_anchor_screen: Option<(i32, i32)>,
    pub preview_open: bool,
    pub pressed_index: Option<usize>,
    pub drag_origin_dip: Option<(f32, f32)>,
    pub dragging_index: Option<usize>,
    pub drag_cursor_dip: Option<(f32, f32)>,
    pub drag_poof_alpha: f32,
    pub external_drag_active: bool,
    pub external_drag_slot: Option<usize>,
    pub external_drag_gap: Spring,
    pub external_drag_axis_dip: Spring,
    pub drop_hint_label: String,
    pub recycle_bin_full: bool,
    pub recycle_bin_title: String,
    pub hidden_by_user: bool,
    pub auto_hidden: bool,
    pub safe_mode: bool,
    pub wireframe: WireframeOverlayState,
    pub perf_hud_visible: bool,
    pub game_guard_paused: bool,
    pub host_visible: bool,
    pub config_dirty: bool,
    pub open_settings_requested: bool,
    pub backdrop_refresh_requested: bool,
    pub icon_cache_dirty: bool,
    pub toggle_control_center_requested: bool,
    pub toggle_tray_requested: Option<i32>,
    pub tray_icon_count: usize,
    pub hide_spring: Spring,
    pub tooltip_alpha: Spring,
    pub island_width_spring: Spring,
    pub icon_ids: Vec<String>,
    pub icon_scales: Vec<Spring>,
    pub icon_x_offsets: Vec<Spring>,
    pub icon_bounce_y: Vec<Spring>,
    pub background_luma: f32,
    pub flight: FlightRecorder,
    pub fps_estimate: f32,
    pub gpu_frame_ms: f32,
}

impl VelorAppState {
    pub fn new(mut config: VelorConfig, safe_mode: bool, i18n: &I18nService) -> Self {
        let mut config_dirty = false;
        if !config.pins_imported && config.pinned_apps.is_empty() {
            let imported = win_platform::taskbar_pins::read_windows_taskbar_pins();
            if !imported.is_empty() {
                config.pinned_apps = imported;
            }
            config.pins_imported = true;
            config_dirty = true;
        }
        let monitors = win_platform::display_topology::enumerate_monitors();
        let filter_bounds = primary_filter_bounds(&config, &monitors);
        let running = win_platform::window_tracker::enumerate_real_windows_in_bounds(filter_bounds);
        let recycle_bin_full = win_platform::recycle_bin::query_recycle_bin_count() > 0;
        let recycle_bin_title = i18n.text("tray-recycle-bin");
        let drop_hint_label = i18n.text("dock-drop-add");
        let (mut apps, pinned_count) = merge_pinned_and_running(&config.pinned_apps, running);
        append_recycle_bin(&mut apps, &recycle_bin_title, recycle_bin_full);
        let mut hide_spring = Spring::new(0.0);
        hide_spring.set_target(1.0);
        let icon_ids = apps.iter().map(|a| a.id.clone()).collect();
        let icon_scales = vec![Spring::new(1.0); apps.len()];
        let icon_x_offsets = vec![Spring::new(0.0); apps.len()];
        let icon_bounce_y = vec![Spring::new(0.0); apps.len()];
        Self {
            config,
            monitors,
            apps,
            pinned_count,
            cursor_local_dip: None,
            hovered_index: None,
            hovered_anchor_screen: None,
            preview_open: false,
            pressed_index: None,
            drag_origin_dip: None,
            dragging_index: None,
            drag_cursor_dip: None,
            drag_poof_alpha: 1.0,
            external_drag_active: false,
            external_drag_slot: None,
            external_drag_gap: Spring::new(0.0),
            external_drag_axis_dip: Spring::new(0.0),
            drop_hint_label,
            recycle_bin_full,
            recycle_bin_title,
            hidden_by_user: false,
            auto_hidden: false,
            safe_mode,
            wireframe: WireframeOverlayState::default(),
            perf_hud_visible: false,
            game_guard_paused: false,
            host_visible: true,
            config_dirty,
            open_settings_requested: false,
            backdrop_refresh_requested: false,
            icon_cache_dirty: false,
            toggle_control_center_requested: false,
            toggle_tray_requested: None,
            tray_icon_count: 0,
            hide_spring,
            tooltip_alpha: Spring::new(0.0),
            island_width_spring: Spring::new(0.0),
            icon_ids,
            icon_scales,
            icon_x_offsets,
            icon_bounce_y,
            background_luma: 0.25,
            flight: FlightRecorder::new(256),
            fps_estimate: 0.0,
            gpu_frame_ms: 0.0,
        }
    }

    pub fn refresh_apps(&mut self) -> bool {
        if self.dragging_index.is_some() {
            return false;
        }
        let filter_bounds = primary_filter_bounds(&self.config, &self.monitors);
        let running = win_platform::window_tracker::enumerate_real_windows_in_bounds(filter_bounds);
        let (mut merged, pinned_count) =
            merge_pinned_and_running(&self.config.pinned_apps, running);
        append_recycle_bin(&mut merged, &self.recycle_bin_title, self.recycle_bin_full);
        if merged == self.apps && pinned_count == self.pinned_count {
            return false;
        }
        self.apps = merged;
        self.pinned_count = pinned_count;
        true
    }

    pub fn poll_recycle_bin(&mut self) -> bool {
        let full = win_platform::recycle_bin::query_recycle_bin_count() > 0;
        if full == self.recycle_bin_full {
            return false;
        }
        self.recycle_bin_full = full;
        self.refresh_apps()
    }

    pub fn trigger_launch_bounce(&mut self, idx: usize) {
        if let Some(spring) = self.icon_bounce_y.get_mut(idx) {
            spring.velocity = 260.0;
        }
    }

    pub fn swap_apps_live(&mut self, from: usize, to: usize) {
        let len = self.apps.len();
        if from == to || from >= len || to >= len {
            return;
        }
        if self.apps[from].id == "velor:recycle_bin" || self.apps[to].id == "velor:recycle_bin" {
            return;
        }
        self.apps.swap(from, to);
        if self.icon_scales.len() == len {
            if self.icon_ids.len() == len {
                self.icon_ids.swap(from, to);
            }
            self.icon_scales.swap(from, to);
            self.icon_x_offsets.swap(from, to);
            self.icon_bounce_y.swap(from, to);
        }
        let p = self.pinned_count;
        if from >= p && to < p {
            self.apps[to].pinned = true;
            self.pinned_count = p + 1;
        } else if from < p && to >= p {
            self.apps[to].pinned = false;
            self.pinned_count = p.saturating_sub(1);
        } else if from >= p && to >= p {
            let new_p = from.max(to) + 1;
            for item in &mut self.apps[..new_p] {
                item.pinned = true;
            }
            self.pinned_count = new_p;
        }
        self.config.pinned_apps = self.apps[..self.pinned_count]
            .iter()
            .map(|a| a.exe_path.clone())
            .collect();
        self.config_dirty = true;
    }

    pub fn toggle_pin(&mut self, exe_path: &str) {
        let key = exe_path.to_lowercase();
        if let Some(pos) = self
            .config
            .pinned_apps
            .iter()
            .position(|p| p.to_lowercase() == key)
        {
            self.config.pinned_apps.remove(pos);
        } else {
            self.config.pinned_apps.push(exe_path.to_owned());
        }
        self.config_dirty = true;
        self.refresh_apps();
    }

    pub fn snapshot(&self, active_material: MaterialKind) -> RuntimeStatsSnapshot {
        let handles = sample_process_handles();
        RuntimeStatsSnapshot {
            pid: std::process::id(),
            active_theme: self.config.active_theme.clone(),
            active_material,
            active_layout: self.config.layout,
            fps_estimate: self.fps_estimate,
            gpu_frame_ms: self.gpu_frame_ms,
            working_set_mb: handles.working_set_mb,
            window_count: self.apps.len().saturating_sub(1),
            safe_mode: self.safe_mode,
        }
    }

    pub fn perf_metrics(&self, dirty_rects: usize) -> PerfHudMetrics {
        PerfHudMetrics {
            visible: self.perf_hud_visible,
            fps: self.fps_estimate,
            gpu_frame_ms: self.gpu_frame_ms,
            dirty_rects,
            game_guard_paused: self.game_guard_paused,
            handles: sample_process_handles(),
        }
    }

    pub fn tick_hide_spring(&mut self, dt_sec: f32) -> bool {
        let target = if self.hidden_by_user || self.game_guard_paused || self.auto_hidden {
            0.0
        } else {
            1.0
        };
        self.hide_spring.set_target(target);
        self.hide_spring
            .step(dt_sec, self.config.animation_preset.tuning().into())
    }

    fn reconcile_icon_springs(&mut self, frame: &LayoutFrame, horizontal: bool) {
        let mut prev: HashMap<String, (Spring, Spring, Spring)> = HashMap::new();
        for (idx, id) in self.icon_ids.drain(..).enumerate() {
            if let (Some(&sc), Some(&ax), Some(&bn)) = (
                self.icon_scales.get(idx),
                self.icon_x_offsets.get(idx),
                self.icon_bounce_y.get(idx),
            ) {
                prev.insert(id, (sc, ax, bn));
            }
        }
        let had_any = !prev.is_empty();
        let n = frame.items.len();
        let mut new_ids = Vec::with_capacity(n);
        let mut new_scales = Vec::with_capacity(n);
        let mut new_axes = Vec::with_capacity(n);
        let mut new_bounces = Vec::with_capacity(n);

        for (idx, item) in frame.items.iter().enumerate() {
            let id = self
                .apps
                .get(idx)
                .map_or_else(|| format!("slot-{idx}"), |a| a.id.clone());
            let target_axis = if horizontal {
                item.rect.x + item.rect.width * 0.5
            } else {
                item.rect.y + item.rect.height * 0.5
            };
            if let Some((sc, ax, bn)) = prev.remove(&id) {
                new_scales.push(sc);
                new_axes.push(ax);
                new_bounces.push(bn);
            } else if had_any {
                let mut sc = Spring::new(0.05);
                sc.velocity = 11.0;
                sc.set_target(item.scale);
                let mut bn = Spring::new(-16.0);
                bn.velocity = 340.0;
                new_scales.push(sc);
                new_axes.push(Spring::new(target_axis));
                new_bounces.push(bn);
            } else {
                new_scales.push(Spring::new(item.scale));
                new_axes.push(Spring::new(target_axis));
                new_bounces.push(Spring::new(0.0));
            }
            new_ids.push(id);
        }
        self.icon_ids = new_ids;
        self.icon_scales = new_scales;
        self.icon_x_offsets = new_axes;
        self.icon_bounce_y = new_bounces;
    }

    pub fn sync_icon_springs(&mut self, frame: &LayoutFrame, dt_sec: f32) -> bool {
        let horizontal = matches!(
            self.config.position,
            DockPosition::Bottom | DockPosition::Top
        );
        let ids_mismatch = self.icon_ids.len() != frame.items.len()
            || self
                .icon_ids
                .iter()
                .zip(self.apps.iter())
                .any(|(id, app)| id != &app.id);
        if ids_mismatch || self.icon_scales.len() != frame.items.len() {
            self.reconcile_icon_springs(frame, horizontal);
        }
        let tuning = self.config.animation_preset.tuning().into();
        let mut active = false;
        let tip_target = if self.hovered_index.is_some()
            && self.dragging_index.is_none()
            && !self.external_drag_active
        {
            1.0
        } else {
            0.0
        };
        self.tooltip_alpha.set_target(tip_target);
        active |= self.tooltip_alpha.step(dt_sec, tuning);

        let prev_gap = self.external_drag_gap.value;
        self.external_drag_gap
            .set_target(if self.external_drag_active { 1.0 } else { 0.0 });
        active |= self.external_drag_gap.step(dt_sec, tuning);
        let gap_px = (frame.effective_icon_size + self.config.icon_spacing_dip)
            * self.external_drag_gap.value.clamp(0.0, 1.0);
        let drop_slot = self
            .external_drag_slot
            .unwrap_or(self.pinned_count)
            .min(frame.items.len());

        active |= self.step_island_and_gap(frame, horizontal, gap_px, prev_gap, drop_slot, dt_sec);

        for (idx, item) in frame.items.iter().enumerate() {
            let mut axis_c = if horizontal {
                item.rect.x + item.rect.width * 0.5
            } else {
                item.rect.y + item.rect.height * 0.5
            };
            if gap_px > 0.1 {
                axis_c += if idx < drop_slot {
                    -gap_px * 0.5
                } else {
                    gap_px * 0.5
                };
            }
            self.icon_scales[idx].set_target(item.scale);
            self.icon_x_offsets[idx].set_target(axis_c);
            let bounce_target = if self.pressed_index == Some(idx) {
                -4.0
            } else {
                0.0
            };
            self.icon_bounce_y[idx].set_target(bounce_target);
            active |= self.icon_scales[idx].step(dt_sec, tuning);
            active |= self.icon_x_offsets[idx].step(dt_sec, tuning);
            active |= self.icon_bounce_y[idx].step(dt_sec, tuning);
        }
        active
    }

    fn step_island_and_gap(
        &mut self,
        frame: &LayoutFrame,
        horizontal: bool,
        gap_px: f32,
        prev_gap: f32,
        drop_slot: usize,
        dt_sec: f32,
    ) -> bool {
        let tuning = self.config.animation_preset.tuning().into();
        let mut active = false;
        let island_idx = match self.config.layout {
            LayoutMode::SplitIslands | LayoutMode::DualBar => 1,
            _ => 0,
        };
        let island = frame
            .islands
            .get(island_idx)
            .or_else(|| frame.islands.first())
            .copied()
            .unwrap_or(frame.surface_bounds);
        let base_span = if horizontal {
            island.width
        } else {
            island.height
        };
        let target_span = base_span + gap_px;
        if self.island_width_spring.value <= 1.0 {
            self.island_width_spring = Spring::new(target_span);
        } else {
            self.island_width_spring.set_target(target_span);
            active |= self.island_width_spring.step(dt_sec, tuning);
        }
        let step_px = frame.effective_icon_size + self.config.icon_spacing_dip;
        let item_c = |i: usize| {
            let r = frame.items[i].rect;
            if horizontal {
                r.x + r.width * 0.5
            } else {
                r.y + r.height * 0.5
            }
        };
        let gap_c = if frame.items.is_empty() {
            if horizontal {
                island.x + island.width * 0.5
            } else {
                island.y + island.height * 0.5
            }
        } else if drop_slot == 0 {
            item_c(0) - step_px * 0.5
        } else if drop_slot < frame.items.len() {
            (item_c(drop_slot - 1) + item_c(drop_slot)) * 0.5
        } else {
            item_c(frame.items.len() - 1) + step_px * 0.5
        };
        if self.external_drag_active && prev_gap <= 0.02 {
            self.external_drag_axis_dip = Spring::new(gap_c);
        } else {
            self.external_drag_axis_dip.set_target(gap_c);
            active |= self.external_drag_axis_dip.step(dt_sec, tuning);
        }
        active
    }

    pub fn set_layout(&mut self, layout: LayoutMode) {
        self.config.layout = layout;
    }
}

fn primary_filter_bounds(
    cfg: &VelorConfig,
    monitors: &[MonitorInfo],
) -> Option<core_types::PhysicalRect> {
    if cfg.display.show_windows_all_monitors {
        return None;
    }
    monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
        .map(|m| m.bounds)
}
