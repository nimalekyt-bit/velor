#[derive(Debug, Default)]
pub struct RenderScheduler {
    pub sleeping: bool,
    pub target_hz: u32,
}

impl RenderScheduler {
    #[must_use]
    pub const fn new(target_hz: u32) -> Self {
        Self {
            sleeping: false,
            target_hz: if target_hz == 0 { 60 } else { target_hz },
        }
    }

    pub fn update_activity(
        &mut self,
        animations_active: bool,
        dirty_rects: usize,
        cursor_inside: bool,
        game_paused: bool,
    ) -> bool {
        if game_paused {
            self.sleeping = true;
            return false;
        }
        let should_render = animations_active || dirty_rects > 0 || cursor_inside;
        self.sleeping = !should_render;
        should_render
    }
}
