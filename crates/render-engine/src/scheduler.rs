#[derive(Debug)]
pub struct RenderScheduler {
    pub sleeping: bool,
    pub target_hz: u32,
    force_redraw: bool,
}

impl Default for RenderScheduler {
    fn default() -> Self {
        Self::new(60)
    }
}

impl RenderScheduler {
    #[must_use]
    pub const fn new(target_hz: u32) -> Self {
        Self {
            sleeping: false,
            target_hz: if target_hz == 0 { 60 } else { target_hz },
            force_redraw: true,
        }
    }

    pub fn request_redraw(&mut self) {
        self.force_redraw = true;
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
            self.force_redraw = false;
            return false;
        }
        let forced = self.force_redraw;
        self.force_redraw = false;
        let should_render = forced || animations_active || dirty_rects > 0 || cursor_inside;
        self.sleeping = !should_render;
        should_render
    }
}
