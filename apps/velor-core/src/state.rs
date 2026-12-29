use config::VelorConfig;
use core_types::{LayoutMode, MaterialKind, MonitorInfo};
use diagnostics::{FlightRecorder, PerfHudMetrics, WireframeOverlayState, sample_process_handles};
use i18n::I18nService;
use ipc::RuntimeStatsSnapshot;
use physics::Spring;

use crate::dock_model::{
    append_downloads_stack, append_recycle_bin, merge_pinned_and_running,
    merge_pinned_and_running_stable,
};

pub struct VelorAppState {
    pub config: VelorConfig,
    pub runtime_theme: Option<String>,
    pub software_renderer: bool,
    pub loop_iterations: u64,
    pub autohide_deadline: Option<std::time::Instant>,
    pub committed_config: VelorConfig,
    pub next_config_retry: Option<std::time::Instant>,
    pub monitors: Vec<MonitorInfo>,
    pub apps: Vec<core_types::AppItem>,
    pub windows: Vec<win_platform::window_tracker::TrackedWindow>,
    pub program_index: crate::spotlight_catalog::ProgramIndex,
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
    pub drag_reveal: crate::drag_reveal::Dwell,
    pub external_drag_slot: Option<usize>,
    pub external_drag_gap: Spring,
    pub external_drag_axis_dip: Spring,
    pub drop_hint_label: String,
    pub recycle_bin_full: bool,
    pub recycle_bin_title: String,
    pub downloads_title: String,
    pub hidden_by_user: bool,
    pub auto_hidden: bool,
    pub safe_mode: bool,
    pub replacement_ready: bool,
    pub wireframe: WireframeOverlayState,
    pub perf_hud_visible: bool,
    /// Only the primary dock pauses on this flag. Other surfaces use fullscreen_on.
    pub game_guard_paused: bool,
    pub switch_game_excluded: bool,
    pub fullscreen_monitor: Option<core_types::MonitorId>,
    pub monitor_guard: game_guard::GameGuardMonitorState,
    pub secondary_pass: bool,
    pub host_visible: bool,
    pub config_dirty: bool,
    pub reload_config_requested: bool,
    pub shutdown_requested: bool,
    pub open_settings_requested: bool,
    pub backdrop_refresh_requested: bool,
    pub icon_cache_dirty: bool,
    pub toggle_control_center_requested: bool,
    pub show_outputs_requested: bool,
    pub show_history_requested: bool,
    pub history: crate::clip_history::History,
    pub privacy: win_platform::privacy::Usage,
    pub internet_connected: bool,
    pub master_audio: Option<tray_widgets::audio_mixer::AudioEndpointSnapshot>,
    pub activity: crate::activity::Sources,
    pub spotlight_shortcut: Option<core_types::SpotlightShortcut>,
    pub spotlight_registered: bool,
    pub toggle_spotlight_requested: bool,
    pub toggle_calendar_requested: bool,
    pub toggle_notifications_requested: bool,
    pub session_locked: bool,
    pub display_changed: bool,
    pub toggle_tray_requested: Option<i32>,
    pub toggle_stack_requested: Option<i32>,
    pub dismiss_popups_requested: bool,
    pub dismiss_transient_requested: bool,
    pub tray_icon_count: usize,
    pub hide_spring: Spring,
    pub tooltip: crate::dock_drop_ui::DockTooltip,
    pub hover_presence: Spring,
    pub cursor_smooth_x: Spring,
    pub cursor_smooth_y: Spring,
    pub cursor_tracker_init: bool,
    pub island_width_spring: Spring,
    pub icon_ids: Vec<String>,
    pub icon_scales: Vec<Spring>,
    pub icon_x_offsets: Vec<Spring>,
    pub icon_bounce_y: Vec<Spring>,
    pub icon_glows: Vec<Spring>,
    pub icon_focus: Vec<Spring>,
    pub gpu_recovery_needed: bool,
    pub oled_care: render_engine::oled_care::OledCareState,
    pub updater: crate::update_checker::UpdateChecker,
    pub background_luma: f32,
    pub island_activity: crate::dynamic_island::Activity,
    pub on_battery: bool,
    pub audio_peak: f32,
    pub sound: crate::sound::Response,
    pub dock_covered: bool,
    pub cover_checked: Option<std::time::Instant>,
    pub audio_devices: [u32; 2],
    pub audio_bands: [f32; 16],
    pub switch_commands: Vec<u8>,
    pub launch_pending: std::collections::HashMap<String, std::time::Instant>,
    pub click_ripples: Vec<crate::dock_fx::ClickRipple>,
    pub flight: FlightRecorder,
    pub fps_estimate: f32,
    pub gpu_frame_ms: f32,
}

impl VelorAppState {
    #[allow(clippy::too_many_lines)] // Explicit initial values for each independent UI state.
    pub fn new(mut config: VelorConfig, safe_mode: bool, i18n: &I18nService) -> Self {
        let committed_config = config.clone();
        let mut windows = Vec::new();
        let (monitors, apps, pinned_count, recycle_bin_full, recycle_bin_title, config_dirty) =
            load_initial_state(&mut config, i18n, &mut windows);
        let mut hide_spring = Spring::new(0.0);
        hide_spring.set_target(1.0);
        let icon_ids = apps.iter().map(|a| a.id.clone()).collect();
        let n_apps = apps.len();
        Self {
            config,
            runtime_theme: None,
            software_renderer: false,
            loop_iterations: 0,
            autohide_deadline: None,
            committed_config,
            next_config_retry: None,
            monitors,
            apps,
            windows,
            program_index: crate::spotlight_catalog::ProgramIndex::start(),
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
            drag_reveal: Default::default(),
            external_drag_slot: None,
            external_drag_gap: Spring::new(0.0),
            external_drag_axis_dip: Spring::new(0.0),
            drop_hint_label: i18n.text("dock-drop-add"),
            recycle_bin_full,
            recycle_bin_title,
            downloads_title: i18n.text("stack-title"),
            hidden_by_user: false,
            auto_hidden: false,
            safe_mode,
            replacement_ready: false,
            wireframe: WireframeOverlayState::default(),
            perf_hud_visible: false,
            game_guard_paused: false,
            switch_game_excluded: false,
            fullscreen_monitor: None,
            monitor_guard: game_guard::GameGuardMonitorState::default(),
            secondary_pass: false,
            host_visible: true,
            config_dirty,
            reload_config_requested: false,
            shutdown_requested: false,
            open_settings_requested: false,
            backdrop_refresh_requested: false,
            icon_cache_dirty: false,
            toggle_control_center_requested: false,
            show_outputs_requested: false,
            show_history_requested: false,
            history: Default::default(),
            privacy: Default::default(),
            internet_connected: true,
            master_audio: None,
            activity: Default::default(),
            spotlight_shortcut: None,
            spotlight_registered: false,
            toggle_spotlight_requested: false,
            toggle_calendar_requested: false,
            toggle_notifications_requested: false,
            session_locked: false,
            display_changed: false,
            toggle_tray_requested: None,
            toggle_stack_requested: None,
            dismiss_popups_requested: false,
            dismiss_transient_requested: false,
            tray_icon_count: 0,
            hide_spring,
            tooltip: crate::dock_drop_ui::DockTooltip::default(),
            hover_presence: Spring::new(0.0),
            cursor_smooth_x: Spring::new(0.0),
            cursor_smooth_y: Spring::new(0.0),
            cursor_tracker_init: false,
            island_width_spring: Spring::new(0.0),
            icon_ids,
            icon_scales: vec![Spring::new(1.0); n_apps],
            icon_x_offsets: vec![Spring::new(0.0); n_apps],
            icon_bounce_y: vec![Spring::new(0.0); n_apps],
            icon_glows: vec![Spring::new(0.0); n_apps],
            icon_focus: vec![Spring::new(0.0); n_apps],
            gpu_recovery_needed: false,
            oled_care: render_engine::oled_care::OledCareState::default(),
            updater: crate::update_checker::UpdateChecker::new(),
            background_luma: 0.25,
            island_activity: Default::default(),
            on_battery: false,
            audio_peak: 0.0,
            sound: Default::default(),
            dock_covered: false,
            cover_checked: None,
            audio_devices: [0; 2],
            audio_bands: [0.0; 16],
            switch_commands: Vec::new(),
            launch_pending: Default::default(),
            click_ripples: Vec::new(),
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
        let snapshot = win_platform::window_tracker::snapshot_windows(
            filter_bounds,
            self.config.virtual_desktop_filter,
        );
        self.windows = snapshot.windows;
        let running = snapshot.apps;
        let prev_order: Vec<String> = self
            .apps
            .iter()
            .skip(self.pinned_count)
            .filter(|a| !matches!(a.id.as_str(), "velor:stack_downloads" | "velor:recycle_bin"))
            .map(|a| a.id.clone())
            .collect();
        let (mut merged, pinned_count) =
            merge_pinned_and_running_stable(&self.config.pinned_apps, running, &prev_order);
        append_downloads_stack(
            &mut merged,
            &self.downloads_title,
            !self.config.stacks.folders.is_empty(),
        );
        append_recycle_bin(&mut merged, &self.recycle_bin_title, self.recycle_bin_full);
        if merged == self.apps && pinned_count == self.pinned_count {
            return false;
        }
        crate::window_transition::reconcile(self, &merged);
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
        if matches!(
            self.apps[from].id.as_str(),
            "velor:recycle_bin" | "velor:stack_downloads"
        ) || matches!(
            self.apps[to].id.as_str(),
            "velor:recycle_bin" | "velor:stack_downloads"
        ) {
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
            if self.icon_glows.len() == len {
                self.icon_glows.swap(from, to);
                self.icon_focus.swap(from, to);
            }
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

    pub fn process_rules(&self) -> game_guard::ProcessRules {
        game_guard::ProcessRules {
            force_pause: self.config.game_guard.force_game_processes.clone(),
            force_ignore: self.config.game_guard.ignore_processes.clone(),
        }
    }

    pub fn snapshot(&self, active_material: MaterialKind) -> RuntimeStatsSnapshot {
        // Working set changes slowly; audio snapshots still carry each new packet.
        use std::time::{Duration, Instant};
        thread_local! {static MEMORY:std::cell::Cell<Option<(Instant,f32)>>=const{std::cell::Cell::new(None)};}
        let working_set_mb = MEMORY.with(|slot| {
            if let Some((at, mb)) = slot.get()
                && at.elapsed() < Duration::from_millis(500)
            {
                return mb;
            }
            let mb = sample_process_handles().working_set_mb;
            slot.set(Some((Instant::now(), mb)));
            mb
        });
        RuntimeStatsSnapshot {
            software_renderer: self.software_renderer,
            loop_iterations: self.loop_iterations,
            pid: std::process::id(),
            active_theme: self
                .runtime_theme
                .clone()
                .unwrap_or_else(|| self.config.active_theme.clone()),
            active_material,
            active_layout: self.config.layout,
            fps_estimate: self.fps_estimate,
            audio_peak: self.audio_peak,
            audio_raw_peak: self.sound.input,
            audio_energy: self.sound.energy,
            sound_palette: self.sound.palette,
            sound_origin: self.sound.origin,
            sound_phase: self.sound.phase,
            sound_album: self.sound.album.is_some(),
            audio_devices: self.audio_devices,
            audio_bands: self.audio_bands,
            gpu_frame_ms: self.gpu_frame_ms,
            working_set_mb,
            window_count: self.windows.len(),
            spotlight_shortcut: self.spotlight_shortcut,
            spotlight_registered: self.spotlight_registered,
            safe_mode: self.safe_mode,
            replacement_ready: Some(self.replacement_ready),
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

    pub fn set_layout(&mut self, layout: LayoutMode) {
        self.config.layout = layout;
        self.config_dirty = true;
    }

    pub fn update_perf_metrics(&mut self, dt: f32, render_start: std::time::Instant) {
        let render_ms = render_start.elapsed().as_secs_f32() * 1000.0;
        let inst_fps = (1.0 / dt).clamp(1.0, 480.0);
        self.fps_estimate = if self.fps_estimate <= 0.1 {
            inst_fps
        } else {
            self.fps_estimate * 0.85 + inst_fps * 0.15
        };
        self.gpu_frame_ms = if self.gpu_frame_ms <= 0.001 {
            render_ms
        } else {
            self.gpu_frame_ms * 0.85 + render_ms * 0.15
        };
    }
}

fn load_initial_state(
    config: &mut VelorConfig,
    i18n: &I18nService,
    windows: &mut Vec<win_platform::window_tracker::TrackedWindow>,
) -> (
    Vec<MonitorInfo>,
    Vec<core_types::AppItem>,
    usize,
    bool,
    String,
    bool,
) {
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
    let filter_bounds = primary_filter_bounds(config, &monitors);
    let snapshot = win_platform::window_tracker::snapshot_windows(
        filter_bounds,
        config.virtual_desktop_filter,
    );
    *windows = snapshot.windows;
    let running = snapshot.apps;
    let recycle_bin_full = win_platform::recycle_bin::query_recycle_bin_count() > 0;
    let recycle_bin_title = i18n.text("tray-recycle-bin");
    let (mut apps, pinned_count) = merge_pinned_and_running(&config.pinned_apps, running);
    append_downloads_stack(
        &mut apps,
        &i18n.text("stack-title"),
        !config.stacks.folders.is_empty(),
    );
    append_recycle_bin(&mut apps, &recycle_bin_title, recycle_bin_full);
    (
        monitors,
        apps,
        pinned_count,
        recycle_bin_full,
        recycle_bin_title,
        config_dirty,
    )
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

mod fullscreen;
