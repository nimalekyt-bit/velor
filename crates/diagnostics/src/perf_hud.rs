use serde::{Deserialize, Serialize};

use crate::handle_leak_watch::HandleSnapshot;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PerfHudMetrics {
    pub visible: bool,
    pub fps: f32,
    pub gpu_frame_ms: f32,
    pub dirty_rects: usize,
    pub game_guard_paused: bool,
    pub handles: HandleSnapshot,
}

impl PerfHudMetrics {
    #[must_use]
    pub fn format_summary(&self) -> String {
        format!(
            "FPS: {:.1} | GPU: {:.2} ms | RAM: {:.1} MB | GDI: {} | Handles: {} | Dirty: {} | GamePause: {}",
            self.fps,
            self.gpu_frame_ms,
            self.handles.working_set_mb,
            self.handles.gdi_objects,
            self.handles.os_handles,
            self.dirty_rects,
            self.game_guard_paused
        )
    }
}
