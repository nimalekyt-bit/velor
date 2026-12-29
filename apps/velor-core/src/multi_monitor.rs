mod docks;
use config::ThemeConfig;
use core_types::{LayoutMode, MonitorInfo, PhysicalRect};
use i18n::I18nService;
use render_engine::GpuDevice;
use std::time::Instant;

use crate::frame_render::RenderContext;
use crate::state::VelorAppState;
use crate::top_bar::{TopBarAction, TopBarController};

pub struct MultiMonitorManager {
    docks: docks::Docks,
    secondary_bars: Vec<(MonitorInfo, TopBarController)>,
    last_topology_check: Instant,
    force_rebuild: bool,
}

impl MultiMonitorManager {
    pub fn new() -> Self {
        Self {
            docks: Default::default(),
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
            if !latest.is_empty() {
                // Keep the old geometry until the UI loop can compare it
                // against a fresh enumeration, including for a missed hotplug.
                if !same_work_geometry(&guard.monitors, &latest) {
                    guard.display_changed = true;
                } else {
                    self.force_rebuild |= !monitors_match(&guard.monitors, &latest);
                    guard.monitors = latest;
                }
            }
        }

        let mut actions = self
            .docks
            .tick(smoke_test, dt, time_sec, guard, theme, rctx);
        let enabled = !smoke_test
            && guard.config.layout == LayoutMode::DualBar
            && guard.config.display.multi_monitor_bars;
        if !enabled {
            if !self.secondary_bars.is_empty() {
                self.secondary_bars.clear();
                self.force_rebuild = true;
            }
            return actions;
        }

        self.sync_secondary_bars(smoke_test, i18n, guard, rctx);

        for (mon, bar) in &mut self.secondary_bars {
            for act in bar.tick(i18n, dt, time_sec, theme, guard, rctx, smoke_test) {
                actions.push((mon.clone(), act));
            }
        }
        actions
    }

    pub fn next_island_event(&self) -> Option<Instant> {
        self.secondary_bars
            .iter()
            .filter_map(|(_, bar)| bar.island_deadline())
            .min()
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
        for sec in secondaries {
            if let Ok(bar) = TopBarController::create(&sec, i18n, smoke_test, guard, rctx) {
                // WorkAreaReservation owns geometry for all displays.
                self.secondary_bars.push((sec, bar));
            }
        }
    }

    pub fn refresh_backdrops(&mut self, gpu: &GpuDevice, guard: &mut VelorAppState) {
        self.docks.invalidate();
        for (_, bar) in &mut self.secondary_bars {
            bar.refresh_static_capture(gpu, guard);
        }
    }

    pub fn animating(&self) -> bool {
        self.secondary_bars.iter().any(|(_, bar)| bar.hovering)
    }

    pub fn next_dock_frame(&self) -> Option<Instant> {
        self.docks.next
    }
    pub fn clear_bars(&mut self) {
        self.docks = Default::default();
        self.secondary_bars.clear();
        self.force_rebuild = true;
    }
}

pub(crate) fn same_work_geometry(a: &[MonitorInfo], b: &[MonitorInfo]) -> bool {
    a.len() == b.len()
        && a.iter().all(|x| {
            b.iter().any(|y| {
                x.id == y.id
                    && x.device_name == y.device_name
                    && x.bounds == y.bounds
                    && x.dpi == y.dpi
                    && x.is_primary == y.is_primary
            })
        })
}

fn monitors_match(a: &[MonitorInfo], b: &[MonitorInfo]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| monitor_sig(x) == monitor_sig(y))
}

fn monitor_sig(m: &MonitorInfo) -> (u64, PhysicalRect, u32, bool, u32) {
    (m.id.0, m.bounds, m.dpi, m.is_primary, m.refresh_hz)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transient_rcwork_and_refresh_changes_are_not_a_new_topology() {
        let mut m = MonitorInfo {
            id: core_types::MonitorId(7),
            device_name: "DISPLAY1".to_owned(),
            bounds: PhysicalRect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            work_area: PhysicalRect {
                left: 0,
                top: 26,
                right: 1920,
                bottom: 1032,
            },
            dpi: 96,
            refresh_hz: 60,
            is_primary: true,
            is_hdr: false,
            is_oled_hint: false,
        };
        let monitors = [m.clone()];
        m.work_area = m.bounds;
        m.refresh_hz = 144;
        assert!(same_work_geometry(&monitors, std::slice::from_ref(&m)));
        m.dpi = 120;
        assert!(!same_work_geometry(&monitors, std::slice::from_ref(&m)));
        m.dpi = 96;
        m.bounds.right += 1;
        assert!(!same_work_geometry(&monitors, std::slice::from_ref(&m)));
        assert!(!same_work_geometry(&monitors, &[]));
    }
}
