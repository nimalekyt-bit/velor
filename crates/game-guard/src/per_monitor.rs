use core_types::MonitorId;
use std::collections::HashSet;

#[derive(Debug, Default)]
pub struct GameGuardMonitorState {
    paused_monitors: HashSet<MonitorId>,
}

impl GameGuardMonitorState {
    pub fn set_paused(&mut self, monitor: MonitorId, paused: bool) {
        if paused {
            self.paused_monitors.insert(monitor);
        } else {
            self.paused_monitors.remove(&monitor);
        }
    }

    pub fn clear(&mut self) {
        self.paused_monitors.clear();
    }

    #[must_use]
    pub fn is_paused(&self, monitor: MonitorId) -> bool {
        self.paused_monitors.contains(&monitor)
    }

    #[must_use]
    pub fn any_paused(&self) -> bool {
        !self.paused_monitors.is_empty()
    }
}
