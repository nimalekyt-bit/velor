use super::*;
pub(super) fn height(timer: bool) -> f32 {
    if timer { 246. } else { 148. }
}
pub(super) fn place(mon: &MonitorInfo, anchor: PhysicalRect, h: f32) -> (f32, PhysicalRect) {
    let work = mon.work_area;
    let pad = FLOATING_SHADOW_PAD;
    let s = mon
        .scale_factor()
        .factor()
        .min(work.width() as f32 / (WIDTH + 2. * pad + 16.))
        .min(work.height() as f32 / (h + 2. * pad + 16.));
    let outer_w = ((WIDTH + 2. * pad) * s).ceil() as i32;
    let outer_h = ((h + 2. * pad) * s).ceil() as i32;
    let left = ((anchor.left + anchor.right) / 2 - outer_w / 2)
        .clamp(work.left, (work.right - outer_w).max(work.left));
    let top = (anchor.bottom + (8. * s) as i32 - (pad * s) as i32)
        .clamp(work.top, (work.bottom - outer_h).max(work.top));
    (
        s,
        PhysicalRect {
            left,
            top,
            right: left + outer_w,
            bottom: top + outer_h,
        },
    )
}
#[derive(Clone, Copy)]
pub(super) struct Button {
    pub id: usize,
    pub rect: [f32; 4],
}
impl Button {
    pub fn contains(self, x: f32, y: f32) -> bool {
        let [l, t, w, h] = self.rect;
        x >= l && x <= l + w && y >= t && y <= t + h
    }
}
pub(super) fn buttons(timer: bool) -> Vec<Button> {
    let mut result = if timer {
        vec![
            (0, [18., 162., 96., 28.]),
            (1, [124., 162., 96., 28.]),
            (2, [230., 162., 96., 28.]),
            (3, [18., 200., 149., 30.]),
            (4, [177., 200., 149., 30.]),
            (7, [14., 14., 24., 24.]),
            (9, [18., 126., 71., 26.]),
            (10, [97., 126., 71., 26.]),
            (11, [176., 126., 71., 26.]),
            (12, [255., 126., 71., 26.]),
        ]
    } else {
        vec![
            (0, [64., 108., 28., 28.]),
            (1, [110., 106., 32., 32.]),
            (2, [160., 108., 28., 28.]),
            (3, [226., 108., 28., 28.]),
            (4, [270., 108., 28., 28.]),
        ]
    };
    result.push((8, [306., 14., 24., 24.]));
    result
        .into_iter()
        .map(|(id, rect)| Button { id, rect })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn card_clamps_to_work_area_at_every_dpi_and_monitor_edge() {
        for dpi in [96, 120, 144, 192] {
            for left in [-1920, 0, 1920] {
                let area = PhysicalRect {
                    left,
                    top: 26,
                    right: left + 1280,
                    bottom: 720,
                };
                let mon = MonitorInfo {
                    id: core_types::MonitorId(1),
                    device_name: "test".into(),
                    bounds: area,
                    work_area: area,
                    dpi,
                    refresh_hz: 120,
                    is_primary: true,
                    is_hdr: false,
                    is_oled_hint: false,
                };
                for x in [left, left + 640, left + 1280] {
                    for timer in [false, true] {
                        let (_, r) = place(
                            &mon,
                            PhysicalRect {
                                left: x,
                                top: 0,
                                right: x + 88,
                                bottom: 26,
                            },
                            height(timer),
                        );
                        assert!(
                            r.left >= area.left
                                && r.right <= area.right
                                && r.top >= area.top
                                && r.bottom <= area.bottom
                        );
                    }
                }
            }
        }
    }
}
