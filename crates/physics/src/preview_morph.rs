use core_types::DipRect;

use crate::spring::{Spring, SpringParams};

#[derive(Debug, Clone, Copy)]
pub struct PreviewMorphState {
    pub x: Spring,
    pub y: Spring,
    pub width: Spring,
    pub height: Spring,
    pub opacity: Spring,
}

impl PreviewMorphState {
    #[must_use]
    pub const fn hidden(anchor: DipRect) -> Self {
        Self {
            x: Spring::new(anchor.x),
            y: Spring::new(anchor.y),
            width: Spring::new(anchor.width),
            height: Spring::new(anchor.height),
            opacity: Spring::new(0.0),
        }
    }

    pub fn morph_to(&mut self, rect: DipRect, visible: bool) {
        self.x.set_target(rect.x);
        self.y.set_target(rect.y);
        self.width.set_target(rect.width);
        self.height.set_target(rect.height);
        self.opacity.set_target(if visible { 1.0 } else { 0.0 });
    }

    pub fn step(&mut self, dt_sec: f32, params: SpringParams) -> bool {
        let mut active = false;
        active |= self.x.step(dt_sec, params);
        active |= self.y.step(dt_sec, params);
        active |= self.width.step(dt_sec, params);
        active |= self.height.step(dt_sec, params);
        active |= self.opacity.step(dt_sec, params);
        active
    }

    #[must_use]
    pub const fn rect(&self) -> DipRect {
        DipRect::new(
            self.x.value,
            self.y.value,
            self.width.value,
            self.height.value,
        )
    }
}
