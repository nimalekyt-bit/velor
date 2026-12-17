use config::VelorConfig;
use core_types::{LayoutMode, MaterialKind, MonitorInfo};
use diagnostics::{FlightRecorder, PerfHudMetrics, WireframeOverlayState, sample_process_handles};
use ipc::RuntimeStatsSnapshot;
use physics::Spring;
use physics::layout::LayoutFrame;

pub struct VelorAppState {
    pub config: VelorConfig,
    pub monitors: Vec<MonitorInfo>,
    pub apps: Vec<core_types::AppItem>,
    pub cursor_local_dip: Option<(f32, f32)>,
    pub hidden_by_user: bool,
    pub safe_mode: bool,
    pub wireframe: WireframeOverlayState,
    pub perf_hud_visible: bool,
    pub game_guard_paused: bool,
    pub hide_spring: Spring,
    pub island_width_spring: Spring,
    pub icon_scales: Vec<Spring>,
    pub icon_x_offsets: Vec<Spring>,
    pub background_luma: f32,
    pub flight: FlightRecorder,
    pub fps_estimate: f32,
    pub gpu_frame_ms: f32,
}

impl VelorAppState {
    pub fn new(config: VelorConfig, safe_mode: bool) -> Self {
        let monitors = win_platform::display_topology::enumerate_monitors();
        let apps = win_platform::window_tracker::enumerate_real_windows();
        let mut hide_spring = Spring::new(0.0);
        hide_spring.set_target(1.0);
        let icon_scales = vec![Spring::new(1.0); apps.len()];
        let icon_x_offsets = vec![Spring::new(0.0); apps.len()];
        Self {
            config,
            monitors,
            apps,
            cursor_local_dip: None,
            hidden_by_user: false,
            safe_mode,
            wireframe: WireframeOverlayState::default(),
            perf_hud_visible: false,
            game_guard_paused: false,
            hide_spring,
            island_width_spring: Spring::new(0.0),
            icon_scales,
            icon_x_offsets,
            background_luma: 0.25,
            flight: FlightRecorder::new(256),
            fps_estimate: 0.0,
            gpu_frame_ms: 0.0,
        }
    }

    pub fn cycle_material(&mut self) -> MaterialKind {
        let next = match self.config.active_theme.as_str() {
            "liquid_glass_dark" => ("macos_frosted", MaterialKind::FrostedGlass),
            "macos_frosted" => ("hypr_minimal", MaterialKind::FlatMinimal),
            "hypr_minimal" => ("liquid_glass_light", MaterialKind::LiquidGlass),
            _ => ("liquid_glass_dark", MaterialKind::LiquidGlass),
        };
        self.config.active_theme = next.0.to_owned();
        next.1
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
            window_count: self.apps.len(),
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
        let target = if self.hidden_by_user || self.game_guard_paused {
            0.0
        } else {
            1.0
        };
        self.hide_spring.set_target(target);
        self.hide_spring
            .step(dt_sec, self.config.animation_preset.tuning().into())
    }

    pub fn sync_icon_springs(&mut self, frame: &LayoutFrame, dt_sec: f32) -> bool {
        let count = frame.items.len();
        if self.icon_scales.len() != count {
            self.icon_scales = frame.items.iter().map(|i| Spring::new(i.scale)).collect();
            self.icon_x_offsets = frame
                .items
                .iter()
                .map(|i| Spring::new(i.rect.x + i.rect.width * 0.5))
                .collect();
        }
        let tuning = self.config.animation_preset.tuning().into();
        let mut active = false;
        let target_w = frame
            .islands
            .first()
            .map_or(frame.surface_bounds.width, |i| i.width);
        if self.island_width_spring.value <= 1.0 {
            self.island_width_spring = Spring::new(target_w);
        } else {
            self.island_width_spring.set_target(target_w);
            active |= self.island_width_spring.step(dt_sec, tuning);
        }
        for (idx, item) in frame.items.iter().enumerate() {
            let cx = item.rect.x + item.rect.width * 0.5;
            self.icon_scales[idx].set_target(item.scale);
            self.icon_x_offsets[idx].set_target(cx);
            active |= self.icon_scales[idx].step(dt_sec, tuning);
            active |= self.icon_x_offsets[idx].step(dt_sec, tuning);
        }
        active
    }

    pub fn set_layout(&mut self, layout: LayoutMode) {
        self.config.layout = layout;
    }
}
