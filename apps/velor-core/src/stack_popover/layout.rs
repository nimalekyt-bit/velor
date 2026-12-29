use super::*;

pub(crate) fn resolve_folders(folders: &[StackFolder]) -> Vec<(String, PathBuf)> {
    use win_platform::stack_files::{Folder, known_folder};
    folders
        .iter()
        .take(16)
        .filter_map(|f| {
            let (label, path) = match f {
                StackFolder::Downloads => {
                    ("stack-downloads".into(), known_folder(Folder::Downloads)?)
                }
                StackFolder::Screenshots => (
                    "stack-screenshots".into(),
                    known_folder(Folder::Screenshots)?,
                ),
                StackFolder::Desktop => ("stack-desktop".into(), known_folder(Folder::Desktop)?),
                StackFolder::Custom(p) => {
                    let path = PathBuf::from(p);
                    if !path.is_absolute() {
                        return None;
                    }
                    (
                        path.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                        path,
                    )
                }
            };
            Some((label, path))
        })
        .collect()
}

pub(super) fn item_rect(view: StackView, i: usize) -> [f32; 4] {
    match view {
        StackView::Fan => {
            let x = 10. + (i as f32).powi(2) * 0.7;
            [
                x,
                HEADER_H + i as f32 * ROW_H,
                STACK_W - x - 10.,
                ROW_H - 2.,
            ]
        }
        StackView::Grid => [
            12. + (i % 3) as f32 * 100.,
            HEADER_H + (i / 3) as f32 * 116.,
            96.,
            110.,
        ],
    }
}

pub(super) fn hit_stack_item(view: StackView, x: f32, y: f32, count: usize) -> Option<usize> {
    (0..count).find(|&i| {
        let [l, t, w, h] = item_rect(view, i);
        (l..l + w).contains(&x) && (t..t + h).contains(&y)
    })
}

pub(super) fn compute_stack_bounds(
    mon: &MonitorInfo,
    anchor: i32,
    pos: DockPosition,
    h: f32,
) -> (f32, PhysicalRect) {
    let area = mon.work_area;
    let s = mon
        .scale_factor()
        .factor()
        .min(area.width() as f32 / (STACK_W + 48.))
        .min(area.height() as f32 / (h + 124.));
    let pad = FLOATING_SHADOW_PAD * s;
    let w = STACK_W * s;
    let height = h * s;
    let left = (anchor as f32 - w * 0.5).clamp(
        area.left as f32 + pad,
        (area.right as f32 - w - pad).max(area.left as f32 + pad),
    );
    let min_top = area.top as f32 + pad;
    let max_top = (area.bottom as f32 - height - pad).max(min_top);
    let top = match pos {
        DockPosition::Top => min_top + 64. * s,
        _ => max_top - 64. * s,
    }
    .clamp(min_top, max_top);
    (
        s,
        PhysicalRect {
            left: (left - pad).round() as i32,
            top: (top - pad).round() as i32,
            right: (left + w + pad).round() as i32,
            bottom: (top + height + pad).round() as i32,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stack_stays_inside_each_work_area_at_100_to_200_percent() {
        for dpi in [96, 120, 144, 192] {
            for left in [-1920, 0, 2560] {
                let area = PhysicalRect {
                    left,
                    top: 40,
                    right: left + 1280,
                    bottom: 720,
                };
                let mon = MonitorInfo {
                    id: core_types::MonitorId(1),
                    device_name: "test".into(),
                    bounds: area,
                    work_area: area,
                    dpi,
                    refresh_hz: 60,
                    is_primary: true,
                    is_hdr: false,
                    is_oled_hint: false,
                };
                for pos in [
                    DockPosition::Bottom,
                    DockPosition::Top,
                    DockPosition::Left,
                    DockPosition::Right,
                ] {
                    let (s, b) = compute_stack_bounds(
                        &mon,
                        left,
                        pos,
                        HEADER_H + MAX_ITEMS as f32 * ROW_H + FOOTER_H,
                    );
                    assert!(s <= mon.scale_factor().factor());
                    assert!(
                        b.left >= area.left
                            && b.right <= area.right
                            && b.top >= area.top
                            && b.bottom <= area.bottom
                    );
                }
            }
        }
    }
    #[test]
    fn fan_and_grid_hit_every_visible_file_without_hitting_gaps() {
        for view in [StackView::Fan, StackView::Grid] {
            for i in 0..MAX_ITEMS {
                let [x, y, w, h] = item_rect(view, i);
                assert_eq!(
                    hit_stack_item(view, x + w / 2., y + h / 2., MAX_ITEMS),
                    Some(i)
                );
            }
            assert_eq!(hit_stack_item(view, 0., 0., MAX_ITEMS), None);
            assert_eq!(hit_stack_item(view, 20., 80., 0), None);
        }
    }
    #[test]
    fn custom_stacks_require_absolute_paths_and_are_bounded() {
        assert!(resolve_folders(&[StackFolder::Custom("relative".into())]).is_empty());
        assert_eq!(
            resolve_folders(&vec![StackFolder::Custom("E:/Files".into()); 40]).len(),
            16
        );
    }
}
