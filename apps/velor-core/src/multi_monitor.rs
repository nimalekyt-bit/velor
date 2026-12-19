use config::ThemeConfig;
use core_types::{LayoutMode, MonitorInfo, PhysicalRect, TaskbarMode};
use i18n::I18nService;
use render_engine::GpuDevice;
use std::time::Instant;

use crate::frame_render::RenderContext;
use crate::state::VelorAppState;
use crate::top_bar::{TopBarAction, TopBarController};

pub struct MultiMonitorManager {
    secondary_bars: Vec<(MonitorInfo, TopBarController)>,
    last_topology_check: Instant,
    force_rebuild: bool,
}

impl MultiMonitorManager {
    pub fn new() -> Self {
        Self {
            secondary_bars: Vec::new(),
            last_topology_check: Instant::now(),
            force_rebuild: true,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sync_and_tick(
        &mut self,
        smoke_test: bool,
        i18n: &I18nService,
        dt: f32,
        time_sec: f32,
        guard: &mut VelorAppState,
        theme: &ThemeConfig,
        rctx: &mut RenderContext,
    ) -> Vec<(MonitorInfo, TopBarAction)> {
        if self.last_topology_check.elapsed().as_millis() >= 2000 {
            self.last_topology_check = Instant::now();
            let latest = win_platform::display_topology::enumerate_monitors();
            if !latest.is_empty() && !monitors_match(&guard.monitors, &latest) {
                guard.monitors = latest;
                self.force_rebuild = true;
            }
        }

        let enabled = !smoke_test
            && guard.config.layout == LayoutMode::DualBar
            && guard.config.display.multi_monitor_bars;
        if !enabled {
            if !self.secondary_bars.is_empty() {
                self.secondary_bars.clear();
                self.force_rebuild = true;
            }
            return Vec::new();
        }

        self.sync_secondary_bars(smoke_test, i18n, guard, rctx);

        let mut actions = Vec::new();
        for (mon, bar) in &mut self.secondary_bars {
            for act in bar.tick(i18n, dt, time_sec, theme, guard, rctx, smoke_test) {
                actions.push((mon.clone(), act));
            }
        }
        actions
    }

    fn sync_secondary_bars(
        &mut self,
        smoke_test: bool,
        i18n: &I18nService,
        guard: &mut VelorAppState,
        rctx: &RenderContext,
    ) {
        let primary_id = guard
            .monitors
            .iter()
            .find(|m| m.is_primary)
            .or_else(|| guard.monitors.first())
            .map(|m| m.id);
        let secondaries: Vec<MonitorInfo> = guard
            .monitors
            .iter()
            .filter(|m| Some(m.id) != primary_id)
            .cloned()
            .collect();

        let same_set = !self.force_rebuild
            && self.secondary_bars.len() == secondaries.len()
            && self
                .secondary_bars
                .iter()
                .zip(secondaries.iter())
                .all(|((a, _), b)| monitor_sig(a) == monitor_sig(b));
        if same_set {
            return;
        }

        self.secondary_bars.clear();
        self.force_rebuild = false;
        if !smoke_test
            && !guard.game_guard_paused
            && guard.config.taskbar_mode == TaskbarMode::ReplaceWindows
        {
            let _ = win_platform::taskbar_hider::hide_explorer_taskbar();
        }
        for sec in secondaries {
            if let Ok(bar) = TopBarController::create(&sec, i18n, smoke_test, guard, rctx) {
                let top_px = (26.0 * sec.scale_factor().factor()).round() as i32;
                let work = PhysicalRect {
                    left: sec.bounds.left,
                    top: sec.bounds.top + top_px,
                    right: sec.bounds.right,
                    bottom: sec.bounds.bottom,
                };
                win_platform::window_tracker::clamp_windows_to_work_area(work, sec.bounds);
                self.secondary_bars.push((sec, bar));
            }
        }
    }

    pub fn refresh_backdrops(&mut self, gpu: &GpuDevice, guard: &mut VelorAppState) {
        for (_, bar) in &mut self.secondary_bars {
            bar.refresh_static_capture(gpu, guard);
        }
    }

    pub fn clear_bars(&mut self) {
        self.secondary_bars.clear();
        self.force_rebuild = true;
    }
}

fn monitors_match(a: &[MonitorInfo], b: &[MonitorInfo]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| monitor_sig(x) == monitor_sig(y))
}

fn monitor_sig(m: &MonitorInfo) -> (u64, PhysicalRect, u32, bool) {
    (m.id.0, m.bounds, m.dpi, m.is_primary)
}
