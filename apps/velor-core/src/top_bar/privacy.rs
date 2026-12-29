//! Fit both indicators into the Control Center's existing 26 DIP hit target.
//! Keep the toolbar, pointer zones, optional HUD and island slot stationary.
use super::{OverlayDrawCmd, TopZone};
use win_platform::privacy::Usage;

const MIC: [f32; 4] = [1., 0.62, 0.04, 1.];
const CAMERA: [f32; 4] = [0.23, 0.9, 0.43, 1.];

pub(super) fn decorate(
    zone: TopZone,
    usage: Usage,
    rect: [f32; 4],
    scale: f32,
    first: usize,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    if zone != TopZone::ControlCenter || !(usage.microphone || usage.camera) {
        return;
    }
    let [_, top, _, height] = rect;
    let both = usage.microphone && usage.camera;
    let ([mic_x, camera_x], radius, shift) = placement(rect, scale, both);
    crate::glass_panel::offset_overlay_cmds(&mut cmds[first..], shift, 0.);
    for (on, cx, fill) in [
        (usage.microphone, mic_x, MIC),
        (usage.camera, camera_x, CAMERA),
    ] {
        if on {
            cmds.push(OverlayDrawCmd::Circle {
                cx,
                cy: top + height * 0.5,
                r: radius,
                fill,
            });
        }
    }
}

// 5–6 physical pixels remain discreet at 100–200% DPI. Reserve a small
// optical gap and center the complete group inside the original hit target.
pub(super) fn placement(rect: [f32; 4], scale: f32, both: bool) -> ([f32; 2], f32, f32) {
    let [x, _, width, _] = rect;
    let radius = (2.5 * scale).min(3.);
    let gap = scale;
    let dots_width = if both { 4. * radius + gap } else { 2. * radius };
    let icon_width = 13.6 * scale;
    let left = x + (width - dots_width - gap - icon_width) * 0.5;
    let first = left + radius;
    let second = if both {
        first + 2. * radius + gap
    } else {
        first
    };
    let desired_icon_left = left + dots_width + gap;
    let shift = desired_icon_left - (x + width * 0.5 - 6.8 * scale);
    ([first, second], radius, shift)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dots_and_switches_fit_in_the_original_hit_zone_at_all_dpis() {
        for scale in [1_f32, 1.25, 1.5, 1.75, 2.] {
            let h = (26. * scale).round();
            let x = 167. * scale;
            let w = 26. * scale;
            for (microphone, camera) in [(false, false), (true, false), (false, true), (true, true)]
            {
                let usage = Usage { microphone, camera };
                let mut cmds = Vec::new();
                crate::macos_icons::push_cc_icon(x + w / 2., h / 2., scale, [1.; 4], &mut cmds);
                let n = cmds.len();
                decorate(
                    TopZone::ControlCenter,
                    usage,
                    [x, 0., w, h],
                    scale,
                    0,
                    &mut cmds,
                );
                let count = usize::from(microphone) + usize::from(camera);
                assert_eq!(cmds.len(), n + count);
                let mut icon_left = x + w;
                for cmd in &cmds[..n] {
                    if let OverlayDrawCmd::RoundedPill { x: lx, w: ww, .. } = cmd {
                        icon_left = icon_left.min(*lx);
                        assert!(*lx + *ww <= x + w);
                    }
                }
                let mut right = x;
                for dot in &cmds[n..] {
                    let OverlayDrawCmd::Circle { cx, cy, r, fill } = *dot else {
                        panic!()
                    };
                    assert!(cx - r >= right - 0.001 && cx + r < icon_left);
                    assert_eq!(cy, h * 0.5);
                    assert!((5.0..=6.0).contains(&(r * 2.)));
                    assert!(fill == MIC || fill == CAMERA);
                    right = cx + r;
                }
            }
        }
    }
}
