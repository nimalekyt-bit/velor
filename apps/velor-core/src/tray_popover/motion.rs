use crate::tray_chrome::{COLS, ROWS};
use config::schema::AnimationPreset;
use physics::{Spring, SpringParams};

pub(super) struct Motion {
    tiles: [Spring; COLS * ROWS],
    refresh: Spring,
    rotation: f32,
    pub reduced: bool,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            tiles: [Spring::new(0.); COLS * ROWS],
            refresh: Spring::new(0.),
            rotation: 1.,
            reduced: false,
        }
    }
}

impl Motion {
    pub fn animating(&self) -> bool {
        self.rotation < 1.
            || !self.refresh.is_settled()
            || self.tiles.iter().any(|s| !s.is_settled())
    }
    pub fn step(
        &mut self,
        dt: f32,
        hover: Option<usize>,
        refresh: bool,
        preset: AnimationPreset,
    ) -> bool {
        self.reduced = preset == AnimationPreset::ReduceMotion;
        let mut active = false;
        for (idx, tile) in self.tiles.iter_mut().enumerate() {
            active |= step(tile, hover == Some(idx), dt, self.reduced);
        }
        active |= step(&mut self.refresh, refresh, dt, self.reduced);
        if self.rotation < 1. {
            self.rotation = if self.reduced {
                1.
            } else {
                (self.rotation + dt / 0.45).min(1.)
            };
            active = true;
        }
        active
    }
    pub fn level(&self, idx: usize) -> f32 {
        self.tiles[idx].value.clamp(0., 1.)
    }
    pub fn levels(&self) -> [f32; COLS * ROWS] {
        self.tiles.map(|tile| tile.value.clamp(0., 1.))
    }
    pub fn refresh(&mut self) {
        if !self.reduced && self.rotation >= 1. {
            self.rotation = 0.;
        }
    }
    pub fn refresh_level(&self) -> f32 {
        self.refresh.value.clamp(0., 1.)
    }
    pub fn turn(&self) -> f32 {
        let t = self.rotation;
        t * t * (3. - 2. * t)
    }
    pub fn slide(&self, alpha: f32) -> f32 {
        if self.reduced {
            0.
        } else {
            (alpha.clamp(0., 1.) - 1.) * 8.
        }
    }
}

fn step(s: &mut Spring, on: bool, dt: f32, reduced: bool) -> bool {
    let target = f32::from(on);
    if reduced {
        let changed = s.value != target;
        *s = Spring::new(target);
        return changed;
    }
    s.set_target(target);
    let old = s.value;
    let active = s.step(
        dt,
        SpringParams {
            stiffness: 970.,
            damping: 54.,
        },
    );
    active || old != s.value
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_source_and_destination_animate_during_fast_diagonal_moves() {
        let mut m = Motion::default();
        for _ in 0..24 {
            m.step(1. / 60., Some(0), false, AnimationPreset::MacOs);
        }
        assert!(m.level(0) > 0.99);
        m.step(1. / 60., Some(24), false, AnimationPreset::MacOs);
        assert!(m.level(0) > 0. && m.level(24) > 0.);
        assert_eq!(m.level(12), 0.);
        for _ in 0..40 {
            m.step(1. / 60., None, false, AnimationPreset::MacOs);
        }
        assert_eq!(m.levels(), [0.; COLS * ROWS]);
    }
    #[test]
    fn hover_and_refresh_can_be_reduced_immediately() {
        let mut m = Motion::default();
        m.refresh();
        assert_eq!(m.turn(), 0.);
        assert!(m.step(0.016, Some(1), false, AnimationPreset::ReduceMotion));
        assert_eq!(m.level(1), 1.);
        assert_eq!(m.turn(), 1.);
        assert_eq!(m.slide(0.1), 0.);
        assert!(!m.step(0.016, Some(1), false, AnimationPreset::ReduceMotion));
        assert!(m.step(0.016, None, false, AnimationPreset::ReduceMotion));
        assert_eq!(m.level(1), 0.);
    }
}
