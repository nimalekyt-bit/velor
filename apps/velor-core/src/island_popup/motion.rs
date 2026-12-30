use physics::{Spring, SpringParams};
pub(super) const FRAME: std::time::Duration = std::time::Duration::from_millis(8);
pub(super) struct Motion {
    pub width: Spring,
    pub height: Spring,
    pub radius: Spring,
    pub art: Spring,
    pub content: Spring,
    pub accent: [Spring; 3],
    pub hover: [Spring; 13],
    pub press: [Spring; 13],
}
fn step_spring(s: &mut Spring, target: f32, dt: f32, reduced: bool, params: SpringParams) -> bool {
    let old = *s;
    if reduced {
        *s = Spring::new(target);
    } else {
        s.set_target(target);
        s.step(dt, params);
    }
    old != *s
}
fn step_shape(s: &mut Spring, target: f32, dt: f32, reduced: bool, closing: bool) -> bool {
    // Asymmetric Apple iOS ProMotion spring physics:
    // lively elastic open (~0.40s feel) and crisper, tighter close (~0.30s feel).
    let params = if closing {
        SpringParams {
            stiffness: 560.,
            damping: 46.,
        }
    } else {
        SpringParams {
            stiffness: 400.,
            damping: 32.,
        }
    };
    step_spring(s, target, dt, reduced, params)
}
fn step(s: &mut Spring, target: f32, dt: f32, reduced: bool, _shape: bool) -> bool {
    step_spring(
        s,
        target,
        dt,
        reduced,
        SpringParams {
            stiffness: 320.,
            damping: 36.,
        },
    )
}
impl Motion {
    pub fn new(width: f32, accent: [f32; 3]) -> Self {
        Self {
            width: Spring::new(width),
            height: Spring::new(22.),
            radius: Spring::new(11.),
            art: Spring::new(0.90),
            content: Spring::new(0.),
            accent: accent.map(Spring::new),
            hover: [Spring::new(0.); 13],
            press: [Spring::new(0.); 13],
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        dt: f32,
        reduced: bool,
        closing: bool,
        width: f32,
        height: f32,
        accent: [f32; 3],
        playing: bool,
        hover: Option<usize>,
        press: Option<usize>,
    ) -> bool {
        let mut dirty = step_shape(
            &mut self.width,
            if closing { 88. } else { width },
            dt,
            reduced,
            closing,
        );
        dirty |= step_shape(
            &mut self.height,
            if closing { 22. } else { height },
            dt,
            reduced,
            closing,
        );
        dirty |= step_shape(
            &mut self.radius,
            if closing { 11. } else { 20. },
            dt,
            reduced,
            closing,
        );
        dirty |= step(
            &mut self.art,
            if playing { 1. } else { 0.94 },
            dt,
            reduced,
            false,
        );
        let ready =
            !closing && self.width.value >= width * 0.68 && self.height.value >= height * 0.58;
        dirty |= step_spring(
            &mut self.content,
            f32::from(ready),
            dt,
            reduced,
            SpringParams {
                stiffness: 620.,
                damping: 44.,
            },
        );
        for (s, t) in self.accent.iter_mut().zip(accent) {
            dirty |= step(s, t, dt, reduced, false);
        }
        for i in 0..13 {
            dirty |= step(
                &mut self.hover[i],
                f32::from(!closing && hover == Some(i)),
                dt,
                reduced,
                false,
            );
            dirty |= step(
                &mut self.press[i],
                f32::from(!closing && press == Some(i)),
                dt,
                reduced,
                false,
            );
        }
        dirty
    }
    pub fn settled(&self) -> bool {
        [
            &self.width,
            &self.height,
            &self.radius,
            &self.art,
            &self.content,
        ]
        .into_iter()
        .chain(self.accent.iter())
        .chain(self.hover.iter())
        .chain(self.press.iter())
        .all(Spring::is_settled)
    }
    pub fn accent(&self) -> [f32; 3] {
        self.accent.map(|s| s.value.clamp(0., 1.))
    }
    pub fn energy(&self) -> f32 {
        (self.width.velocity.abs() / 200.
            + self.height.velocity.abs() / 120.
            + self.hover.iter().map(|s| s.velocity.abs()).sum::<f32>() / 10.)
            .clamp(0., 1.)
    }
    pub fn header_alpha(&self) -> f32 {
        self.content.value.clamp(0., 1.)
            * ((self.width.value - 306.) / 14.).clamp(0., 1.)
            * ((self.height.value - 84.) / 14.).clamp(0., 1.)
    }
    pub fn controls_alpha(&self, target_height: f32) -> f32 {
        self.content.value.clamp(0., 1.)
            * ((self.height.value - (target_height - 10.)) / 8.).clamp(0., 1.)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opening_can_reverse_and_content_never_outruns_its_surface() {
        let mut m = Motion::new(88., [0.2, 0.6, 1.]);
        for n in 0..240 {
            m.tick(
                1. / 120.,
                false,
                (45..65).contains(&n),
                344.,
                148.,
                [0.2, 0.6, 1.],
                true,
                None,
                None,
            );
            if m.header_alpha() > 0. {
                assert!(m.width.value > 306. && m.height.value > 84.);
            }
            if m.controls_alpha(148.) > 0. {
                assert!(m.height.value > 138.);
            }
        }
        assert!(m.settled());
        assert_eq!(m.width.value, 344.);
        assert_eq!(m.height.value, 148.);
    }
    #[test]
    fn shape_content_and_interactions_settle_and_reduce_motion_is_instant() {
        let mut m = Motion::new(88., [0.2, 0.6, 1.]);
        for _ in 0..240 {
            m.tick(
                1. / 120.,
                false,
                false,
                344.,
                148.,
                [0.8, 0.3, 0.1],
                true,
                None,
                None,
            );
        }
        assert!(m.settled());
        assert!(!m.tick(
            0.016,
            false,
            false,
            344.,
            148.,
            [0.8, 0.3, 0.1],
            true,
            None,
            None
        ));
        m.tick(
            0.016,
            true,
            true,
            344.,
            148.,
            [0.8, 0.3, 0.1],
            true,
            None,
            None,
        );
        assert_eq!(m.width.value, 88.);
        assert_eq!(m.height.value, 22.);
        assert_eq!(m.content.value, 0.);
        assert!(m.settled());
    }
}
