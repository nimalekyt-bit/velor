use super::*;
use render_engine::OverlayTextAlign;

const PILL_W: f32 = 54.;

pub(super) fn place(zones: &mut Vec<(TopZone, f32, f32)>, enabled: [bool; 2]) {
    if enabled[1]
        && let Some(&(_, left, _)) = zones.iter().find(|z| z.0 == TopZone::Tray)
    {
        zones.push((TopZone::Notifications, left - 28., left - 2.));
    }
    if !enabled[0] {
        return;
    }
    let right = zones
        .iter()
        .filter(|z| matches!(z.0, TopZone::Notifications | TopZone::Tray))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(0., |z| z.1)
        - 8.;
    let mut left = zones
        .iter()
        .filter(|z| matches!(z.0, TopZone::File | TopZone::View | TopZone::Windows))
        .map(|z| z.2)
        .fold(0., f32::max)
        + 8.;
    if right - left < PILL_W {
        left = zones
            .iter()
            .find(|z| z.0 == TopZone::File)
            .map_or(152., |z| z.1);
        zones.retain(|z| !matches!(z.0, TopZone::File | TopZone::View | TopZone::Windows));
    }
    if right - left >= PILL_W {
        zones.push((TopZone::Desktops, left, left + PILL_W));
    }
}
pub(super) fn label(status: win_platform::virtual_desktop::Status) -> String {
    format!(
        "{}/{}",
        status.current.map_or("?".into(), |v| v.to_string()),
        status.count.map_or("?".into(), |v| v.to_string())
    )
}
pub(super) fn draw(
    status: win_platform::virtual_desktop::Status,
    rect: [f32; 4],
    s: f32,
    fg: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let [x, y, w, h] = rect;
    let cy = y + h * 0.5;
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: x + 2. * s,
        y: y + 4. * s,
        w: w - 4. * s,
        h: h - 8. * s,
        radius: 6. * s,
        fill: [fg[0], fg[1], fg[2], 0.085],
        border: [fg[0], fg[1], fg[2], 0.16],
    });
    // Vector macOS-style Spaces glyph (two overlapping rounded frames, no ugly Unicode parallelogram).
    let gx = x + 9. * s;
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: gx + 3.2 * s,
        y: cy - 4.2 * s,
        w: 8.0 * s,
        h: 5.8 * s,
        radius: 1.6 * s,
        fill: [fg[0], fg[1], fg[2], 0.16],
        border: [fg[0], fg[1], fg[2], 0.55],
    });
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: gx,
        y: cy - 1.4 * s,
        w: 8.0 * s,
        h: 5.8 * s,
        radius: 1.6 * s,
        fill: [fg[0], fg[1], fg[2], 0.34],
        border: [fg[0], fg[1], fg[2], 0.92],
    });
    cmds.push(OverlayDrawCmd::TabularText {
        text: label(status),
        x: x + 20. * s,
        y,
        w: w - 25. * s,
        h,
        color: fg,
        size_px: 10.5 * s,
        bold: true,
        align: OverlayTextAlign::Center,
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn export_desktop_pill_frames() {
        let Some(mut studio) = crate::popup_frames::Studio::new() else {
            return;
        };
        for kind in crate::popup_frames::KINDS {
            let mut bar = TopBarController::create(
                &studio.mon,
                &studio.locale,
                true,
                &mut studio.guard,
                &studio.ctx,
            )
            .unwrap();
            bar.desktops = win_platform::virtual_desktop::Status {
                current: Some(2),
                count: Some(4),
            };
            bar.active_app = "Velor".into();
            bar.compute_zones();
            let size = bar.dcomp.size();
            studio.background(bar.capture.as_mut().unwrap(), size, kind, "desktops");
            bar.render(
                0.,
                &crate::popup_frames::theme(kind),
                &studio.guard,
                &mut studio.ctx,
                &studio.locale,
            );
            studio.save(size, kind, "desktops");
        }
    }
    #[test]
    fn fallback_displays_unknown_and_pill_never_overlaps_a_zone() {
        assert_eq!(label(Default::default()), "?/?");
        for width in [600., 960., 1280., 1920.] {
            let mut zones = crate::glass_panel::compute_top_bar_zones(
                width,
                "Velor",
                "File",
                "View",
                "Windows",
                "Tue 11:35",
                true,
                3,
            );
            place(&mut zones, [true, true]);
            for &(zone, l, r) in &zones {
                if zone == TopZone::Desktops {
                    for &(other, a, b) in &zones {
                        assert!(other == zone || r <= a || l >= b);
                    }
                }
            }
        }
    }
}
