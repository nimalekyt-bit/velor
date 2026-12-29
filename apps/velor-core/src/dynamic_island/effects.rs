use super::*;
use render_engine::OverlayDrawCmd as Cmd;
#[derive(Default)]
pub(super) struct Effects {
    pub split: SpringState,
    pulse: SpringState,
    mode: u8,
    progress: f32,
    signal: (u8, u16),
    hover: bool,
    expanded: bool,
}
pub(super) struct SpringState(pub Spring);
impl Default for SpringState {
    fn default() -> Self {
        Self(Spring::new(0.))
    }
}
impl Effects {
    pub fn kick(&mut self) {
        self.pulse.0 = Spring::new(1.);
        self.pulse.0.set_target(0.);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        mode: u8,
        progress: f32,
        allow: bool,
        hover: bool,
        expanded: bool,
        dt: f32,
        reduced: bool,
        battery: bool,
    ) -> bool {
        let signal = (mode, (progress.clamp(0., 1.) * 1000.).round() as u16);
        if self.signal != signal || (hover && !self.hover) || self.expanded != expanded {
            self.kick();
        }
        self.signal = signal;
        self.hover = hover;
        self.expanded = expanded;
        if mode > 0 {
            self.mode = mode;
            self.progress = progress;
        }
        let before = (self.split.0, self.pulse.0);
        let target = f32::from(mode > 0 && allow && !reduced);
        if reduced || battery {
            self.split.0 = Spring::new(target);
            self.pulse.0 = Spring::new(0.);
        } else {
            self.split.0.set_target(target);
            self.split.0.step(
                dt,
                SpringParams {
                    stiffness: 380.,
                    damping: 33.,
                },
            );
            self.pulse.0.set_target(0.);
            self.pulse.0.step(
                dt,
                SpringParams {
                    stiffness: 160.,
                    damping: 28.,
                },
            );
        }
        if mode == 0 && self.split.0.value <= 0.001 {
            self.mode = 0;
        }
        before != (self.split.0, self.pulse.0)
    }
    pub fn moving(&self) -> bool {
        !self.split.0.is_settled() || !self.pulse.0.is_settled()
    }
}
impl Island {
    pub(super) fn secondary(&self) -> (u8, f32) {
        if self.media.is_none() {
            return (0, 0.);
        }
        if self.recording {
            (2, 1.)
        } else if self.timer.active() {
            (3, self.timer.fraction())
        } else if let Some(n) = self.download {
            (4, f32::from(n) / 100.)
        } else {
            (0, 0.)
        }
    }
    pub fn orb(&self) -> [f32; 4] {
        let Some([x, y, w, h]) = self.rect() else {
            return [0.; 4];
        };
        let t = self.effects.split.0.value.clamp(0., 1.);
        if t <= 0.001 {
            return [0.; 4];
        }
        [
            x + w - 10. * self.scale + 28. * self.scale * t,
            y + h * 0.5,
            10. * self.scale,
            12. * self.scale * 4. * t * (1. - t),
        ]
    }
    pub fn optics(&self) -> [f32; 4] {
        let mode = if self.effects.mode > 0 {
            self.effects.mode as f32
        } else {
            match self.page() {
                Page::Player => 1.,
                Page::Recording => 2.,
                Page::Timer => 3.,
                Page::Download => 4.,
                Page::Osd => 5.,
                _ => 0.,
            }
        };
        [
            mode,
            self.effects.pulse.0.value.clamp(0., 1.),
            if self.effects.mode > 0 {
                self.effects.progress
            } else {
                self.download
                    .map_or_else(|| self.timer.fraction(), |n| f32::from(n) / 100.)
            },
            self.effects.split.0.value.clamp(0., 1.),
        ]
    }
    pub(super) fn draw_secondary(&self, out: &mut Vec<Cmd>) {
        let mode = self.effects.mode;
        if mode == 0 {
            return;
        }
        let Some([x, y, w, h]) = self.rect() else {
            return;
        };
        let orb = self.orb();
        let (cx, cy, alpha) = if orb[2] > 0. {
            (orb[0], orb[1], self.effects.split.0.value.clamp(0., 1.))
        } else {
            (x + w - 10. * self.scale, y + h * 0.5, 1.)
        };
        if mode == 2 {
            out.push(Cmd::Circle {
                cx,
                cy,
                r: 3. * self.scale,
                fill: [1., 0.32, 0.41, alpha],
            });
        } else {
            let color = if mode == 3 {
                [0.25, 0.94, 0.76, alpha]
            } else {
                [0.42, 0.78, 1., alpha]
            };
            out.push(Cmd::StrokeCircle {
                cx,
                cy,
                r: 4.5 * self.scale,
                width: 1.3 * self.scale,
                color: [color[0], color[1], color[2], alpha * 0.22],
            });
            out.push(Cmd::Arc {
                cx,
                cy,
                r: 4.5 * self.scale,
                start_deg: -90.,
                sweep_deg: self.effects.progress.max(0.015) * 359.8,
                width: 1.5 * self.scale,
                color,
            });
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_and_event_glow_settle_and_reduce_motion_bypasses_both() {
        let mut e = Effects::default();
        for _ in 0..300 {
            e.tick(2, 1., true, false, false, 1. / 120., false, false);
        }
        assert_eq!(e.split.0.value, 1.);
        assert_eq!(e.pulse.0.value, 0.);
        assert!(!e.moving());
        assert!(!e.tick(2, 1., true, false, false, 0.016, false, false));
        e.tick(3, 0.5, true, true, true, 0.016, true, false);
        assert_eq!(e.split.0.value, 0.);
        assert_eq!(e.pulse.0.value, 0.);
        assert!(!e.moving());
    }
}
