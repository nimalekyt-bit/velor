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
    let [x, _, width, height] = rect;
    let cx = x + width * 0.5;
    let cy = height * 0.5 - 7. * scale;
    crate::glass_panel::offset_overlay_cmds(&mut cmds[first..], 0., 4. * scale);
    let spread = if usage.microphone && usage.camera {
        5. * scale
    } else {
        0.
    };
    for (on, dx, fill) in [
        (usage.microphone, -spread, MIC),
        (usage.camera, spread, CAMERA),
    ] {
        if on {
            // Dark separation ring keeps the signal legible over bright
            // wallpaper, transparent glass, white scrims and busy content.
            cmds.push(OverlayDrawCmd::Circle {
                cx: cx + dx,
                cy,
                r: 4.1 * scale,
                fill: [0.035, 0.045, 0.07, 0.90],
            });
            cmds.push(OverlayDrawCmd::Circle {
                cx: cx + dx,
                cy,
                r: 3.1 * scale,
                fill,
            });
        }
    }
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
                assert_eq!(cmds.len(), n + count * 2);
                let mut top = h;
                for cmd in &cmds[..n] {
                    if let OverlayDrawCmd::RoundedPill { y, h: height, .. } = cmd {
                        top = top.min(*y);
                        assert!(y + height < h);
                    }
                }
                let mut right = x;
                for pair in cmds[n..].as_chunks::<2>().0 {
                    let OverlayDrawCmd::Circle { cx, cy, r, .. } = pair[0] else {
                        panic!()
                    };
                    assert!(cx - r >= right && cx + r < x + w);
                    assert!(cy - r > 0. && cy + r < top);
                    right = cx + r;
                }
                if let Some(OverlayDrawCmd::Circle { fill, .. }) = cmds.get(n + 1) {
                    assert_eq!(*fill, if microphone { MIC } else { CAMERA });
                }
            }
        }
    }
}
