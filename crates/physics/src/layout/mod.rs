use core_types::{DipRect, DockPosition, LayoutMode, MonitorInfo};

pub mod dual_bar;
pub mod floating_dock;
pub mod full_taskbar;
pub mod split_islands;

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutItemRect {
    pub index: usize,
    pub rect: DipRect,
    pub scale: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutFrame {
    pub surface_bounds: DipRect,
    pub islands: Vec<DipRect>,
    pub items: Vec<LayoutItemRect>,
    pub effective_icon_size: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct LayoutInput<'a> {
    pub monitor: &'a MonitorInfo,
    pub mode: LayoutMode,
    pub position: DockPosition,
    pub use_work_area: bool,
    pub item_count: usize,
    pub icon_size_dip: f32,
    pub spacing_dip: f32,
    pub max_content_width_ultrawide: f32,
    pub cursor_local_dip: Option<(f32, f32)>,
    pub magnification_scale: f32,
    pub magnification_radius_dip: f32,
}

#[must_use]
pub fn compute_layout(input: LayoutInput<'_>) -> LayoutFrame {
    match input.mode {
        LayoutMode::FloatingDock => floating_dock::compute(input),
        LayoutMode::FullTaskbar => full_taskbar::compute(input),
        LayoutMode::SplitIslands => split_islands::compute(input),
        LayoutMode::DualBar => dual_bar::compute(input),
    }
}

pub(crate) fn adaptive_icon_size(
    available_span: f32,
    item_count: usize,
    requested_size: f32,
    spacing: f32,
) -> f32 {
    if item_count == 0 {
        return requested_size;
    }
    let min_margin = 48.0;
    let usable = (available_span - min_margin).max(120.0);
    let total_spacing = (item_count.saturating_sub(1) as f32) * spacing + 24.0;
    let max_per_item = ((usable - total_spacing) / item_count as f32).max(24.0);
    requested_size.min(max_per_item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_types::{MonitorId, PhysicalRect};

    fn make_monitor(w: i32, h: i32, dpi: u32) -> MonitorInfo {
        MonitorInfo {
            id: MonitorId(1),
            device_name: "DISPLAY1".to_owned(),
            bounds: PhysicalRect {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            },
            work_area: PhysicalRect {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            },
            dpi,
            refresh_hz: 144,
            is_primary: true,
            is_hdr: false,
            is_oled_hint: false,
        }
    }

    #[test]
    fn layouts_stay_within_monitor_across_resolutions() {
        let cases = [
            (1366, 768, 96),
            (3840, 2160, 144),
            (5120, 1440, 96),
            (1080, 1920, 120),
        ];
        for (w, h, dpi) in cases {
            let mon = make_monitor(w, h, dpi);
            let (lw, lh) = mon.logical_size();
            for mode in [
                LayoutMode::FloatingDock,
                LayoutMode::FullTaskbar,
                LayoutMode::SplitIslands,
                LayoutMode::DualBar,
            ] {
                let frame = compute_layout(LayoutInput {
                    monitor: &mon,
                    mode,
                    position: DockPosition::Bottom,
                    use_work_area: true,
                    item_count: 14,
                    icon_size_dip: 48.0,
                    spacing_dip: 8.0,
                    max_content_width_ultrawide: 2200.0,
                    cursor_local_dip: None,
                    magnification_scale: 1.4,
                    magnification_radius_dip: 140.0,
                });
                assert!(frame.surface_bounds.width <= lw + 1.0);
                assert!(frame.surface_bounds.height <= lh + 1.0);
                assert_eq!(frame.items.len(), 14);
            }
        }
    }

    #[test]
    fn floating_dock_surface_bounds_invariant_under_hover() {
        let mon = make_monitor(1920, 1080, 96);
        let (lw, lh) = mon.logical_size();
        for item_count in [1, 2, 5, 6, 12] {
            let make_input = |cursor| LayoutInput {
                monitor: &mon,
                mode: LayoutMode::FloatingDock,
                position: DockPosition::Bottom,
                use_work_area: true,
                item_count,
                icon_size_dip: 48.0,
                spacing_dip: 8.0,
                max_content_width_ultrawide: 2200.0,
                cursor_local_dip: cursor,
                magnification_scale: 1.4,
                magnification_radius_dip: 140.0,
            };
            let base = compute_layout(make_input(None));
            let sb = base.surface_bounds;
            for step in -4..=4 {
                let cx = lw * 0.5 + step as f32 * 45.0;
                let cy = lh - 40.0;
                let frame = compute_layout(make_input(Some((cx, cy))));
                assert_eq!(frame.surface_bounds, sb);
                for item in &frame.items {
                    assert!(item.rect.x >= sb.x);
                    assert!(item.rect.y >= sb.y);
                    assert!(item.rect.x + item.rect.width <= sb.x + sb.width);
                    assert!(item.rect.y + item.rect.height <= sb.y + sb.height);
                }
            }
        }
    }

    #[test]
    fn reserving_top_bar_in_windows_does_not_move_dock_twice() {
        for dpi in [96, 120, 144, 192] {
            let mut mon = make_monitor(2560, 1440, dpi);
            let bounds = |m: &MonitorInfo| {
                compute_layout(LayoutInput {
                    monitor: m,
                    mode: LayoutMode::DualBar,
                    position: DockPosition::Top,
                    use_work_area: true,
                    item_count: 8,
                    icon_size_dip: 48.,
                    spacing_dip: 8.,
                    max_content_width_ultrawide: 2200.,
                    cursor_local_dip: None,
                    magnification_scale: 1.4,
                    magnification_radius_dip: 140.,
                })
                .surface_bounds
            };
            let before = bounds(&mon);
            mon.work_area.top = mon.bounds.top + (26. * mon.scale_factor().factor()).round() as i32;
            let after = bounds(&mon);
            assert!((before.y - after.y).abs() <= 0.5);
            assert_eq!(before.width, after.width);
        }
    }

    #[test]
    fn dual_bar_supports_all_positions_below_top_bar() {
        let mon = make_monitor(1920, 1080, 96);
        let (lw, lh) = mon.logical_size();
        for pos in [
            DockPosition::Bottom,
            DockPosition::Left,
            DockPosition::Right,
            DockPosition::Top,
        ] {
            let frame = compute_layout(LayoutInput {
                monitor: &mon,
                mode: LayoutMode::DualBar,
                position: pos,
                use_work_area: false,
                item_count: 8,
                icon_size_dip: 48.0,
                spacing_dip: 8.0,
                max_content_width_ultrawide: 2200.0,
                cursor_local_dip: None,
                magnification_scale: 1.4,
                magnification_radius_dip: 140.0,
            });
            assert!(frame.surface_bounds.y >= 25.9);
            assert!(frame.surface_bounds.x >= 0.0);
            assert!(frame.surface_bounds.x + frame.surface_bounds.width <= lw + 0.1);
            assert!(frame.surface_bounds.y + frame.surface_bounds.height <= lh + 0.1);
        }
    }
}
