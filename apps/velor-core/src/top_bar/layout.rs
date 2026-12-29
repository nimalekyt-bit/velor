use super::*;

/// Keep the pill centered on the monitor whenever both clusters leave room.
/// On smaller screens prefer a usable offset slot to clipping a menu or clock.
fn slot(width: f32, height: f32, scale: f32, zones: &[(TopZone, f32, f32)], hud: bool) -> [f32; 4] {
    let mut left: f32 = 0.;
    let mut right = width;
    for &(z, l, r) in zones {
        match z {
            TopZone::System
            | TopZone::File
            | TopZone::View
            | TopZone::Windows
            | TopZone::Desktops => left = left.max(r),
            TopZone::Widget => left = left.max(r),
            TopZone::Tray if hud => right = right.min(l - 174.),
            _ => right = right.min(l),
        }
    }
    left += 8.;
    right -= 8.;
    let available = (right - left).max(0.);
    let span = available.min(378.);
    let x = (width * 0.5 - span * 0.5).clamp(left, (right - span).max(left));
    [x * scale, 0., span * scale, height]
}
impl TopBarController {
    pub(super) fn island_slot(&self, hud: bool) -> [f32; 4] {
        slot(
            self.bounds.width() as f32 / self.scale,
            self.bounds.height() as f32,
            self.scale,
            &self.zones,
            hud,
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dpi_and_hud_reserve_separate_lanes() {
        for scale in [1., 1.25, 1.5, 2.] {
            for width in [600., 960., 1280., 1920.] {
                let zones = crate::glass_panel::compute_top_bar_zones(
                    width,
                    "Velor",
                    "File",
                    "View",
                    "Windows",
                    "Tue 29 11:35",
                    true,
                    4,
                );
                for hud in [true, false] {
                    let [x, _, w, _] = slot(width, 26. * scale, scale, &zones, hud);
                    if w == 0. {
                        continue;
                    }
                    for (zone, l, r) in &zones {
                        let start = if hud && *zone == TopZone::Tray {
                            *l - 174.
                        } else {
                            *l
                        };
                        assert!(x >= r * scale || x + w <= start * scale);
                    }
                }
            }
        }
    }
}
