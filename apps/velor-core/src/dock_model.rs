use core_types::{AppItem, WindowState};
use std::collections::HashMap;
use std::path::Path;

#[must_use]
pub fn merge_pinned_and_running(
    pinned_paths: &[String],
    running: Vec<AppItem>,
) -> (Vec<AppItem>, usize) {
    merge_pinned_and_running_stable(pinned_paths, running, &[])
}

#[must_use]
pub fn merge_pinned_and_running_stable(
    pinned_paths: &[String],
    running: Vec<AppItem>,
    prev_running_order: &[String],
) -> (Vec<AppItem>, usize) {
    let mut by_key: HashMap<String, AppItem> = HashMap::with_capacity(running.len());
    for item in running {
        let mut item = item;
        item.badge_count = tray_widgets::notifications::compute_app_badge_count(&item.title, false)
            .max(item.badge_count);
        by_key.insert(item.exe_path.to_lowercase(), item);
    }

    let mut result = Vec::with_capacity(pinned_paths.len() + by_key.len());
    let mut seen_keys = Vec::with_capacity(pinned_paths.len());

    for raw_path in pinned_paths {
        let key = raw_path.to_lowercase();
        if seen_keys.contains(&key) {
            continue;
        }
        seen_keys.push(key.clone());

        if let Some(mut live) = by_key.remove(&key) {
            live.pinned = true;
            result.push(live);
        } else {
            let title = Path::new(raw_path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("App")
                .to_owned();
            result.push(AppItem {
                id: key,
                title,
                exe_path: raw_path.clone(),
                aumid: None,
                pinned: true,
                primary_hwnd: None,
                window_count: 0,
                state: WindowState::Normal,
                badge_count: 0,
            });
        }
    }

    let pinned_count = result.len();
    for key in prev_running_order {
        if let Some(item) = by_key.remove(key) {
            result.push(item);
        }
    }
    let mut rest: Vec<AppItem> = by_key.into_values().collect();
    rest.sort_by(|a, b| a.id.cmp(&b.id));
    result.extend(rest);
    (result, pinned_count)
}

pub fn append_downloads_stack(apps: &mut Vec<AppItem>, title: &str) {
    if tray_widgets::stacks::default_downloads_dir().is_some() {
        apps.push(AppItem {
            id: "velor:stack_downloads".to_owned(),
            title: title.to_owned(),
            exe_path: "velor:stack_downloads".to_owned(),
            aumid: None,
            pinned: false,
            primary_hwnd: None,
            window_count: 0,
            state: WindowState::Normal,
            badge_count: 0,
        });
    }
}

pub fn append_recycle_bin(apps: &mut Vec<AppItem>, title: &str, full: bool) {
    apps.push(AppItem {
        id: "velor:recycle_bin".to_owned(),
        title: title.to_owned(),
        exe_path: if full {
            "velor:recycle_bin_full".to_owned()
        } else {
            "velor:recycle_bin_empty".to_owned()
        },
        aumid: None,
        pinned: false,
        primary_hwnd: None,
        window_count: 0,
        state: WindowState::Normal,
        badge_count: 0,
    });
}

pub fn build_layout_frame(
    mon: &core_types::MonitorInfo,
    guard: &crate::state::VelorAppState,
) -> physics::layout::LayoutFrame {
    physics::layout::compute_layout(physics::layout::LayoutInput {
        monitor: mon,
        mode: guard.config.layout,
        position: guard.config.position,
        use_work_area: !guard.replacement_ready
            || guard.config.taskbar_mode == core_types::TaskbarMode::KeepWindows,
        item_count: guard.apps.len().max(1),
        icon_size_dip: guard.config.icon_size_dip,
        spacing_dip: guard.config.icon_spacing_dip,
        max_content_width_ultrawide: guard.config.display.max_content_width_ultrawide,
        cursor_local_dip: guard.cursor_local_dip,
        magnification_scale: if guard.config.animation_preset
            == config::schema::AnimationPreset::ReduceMotion
        {
            1.0
        } else {
            guard.config.magnification_scale
        },
        magnification_radius_dip: guard.config.magnification_radius_dip,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_types::WindowId;

    fn sample_running(exe: &str, hwnd: isize) -> AppItem {
        AppItem {
            id: exe.to_lowercase(),
            title: exe.to_owned(),
            exe_path: exe.to_owned(),
            aumid: None,
            pinned: false,
            primary_hwnd: Some(WindowId(hwnd)),
            window_count: 1,
            state: WindowState::Normal,
            badge_count: 0,
        }
    }

    #[test]
    fn merges_pinned_first_deduped_and_preserves_running_state() {
        let pinned = vec![
            r"C:\Apps\Alpha.exe".to_owned(),
            r"C:\Apps\alpha.exe".to_owned(),
            r"C:\Apps\Beta.exe".to_owned(),
        ];
        let running = vec![
            sample_running(r"c:\apps\beta.exe", 42),
            sample_running(r"C:\Apps\Gamma.exe", 99),
        ];

        let (merged, pinned_count) = merge_pinned_and_running(&pinned, running);
        assert_eq!(pinned_count, 2);
        assert_eq!(merged.len(), 3);

        assert_eq!(merged[0].title, "Alpha");
        assert!(merged[0].pinned);
        assert_eq!(merged[0].window_count, 0);
        assert_eq!(merged[0].primary_hwnd, None);

        assert_eq!(merged[1].primary_hwnd, Some(WindowId(42)));
        assert!(merged[1].pinned);
        assert_eq!(merged[1].window_count, 1);

        assert_eq!(merged[2].primary_hwnd, Some(WindowId(99)));
        assert!(!merged[2].pinned);
    }

    #[test]
    fn appends_recycle_bin_at_tail_without_changing_pinned_count() {
        let (mut merged, pinned_count) = merge_pinned_and_running(&[], vec![]);
        append_recycle_bin(&mut merged, "Recycle Bin", true);
        assert_eq!(pinned_count, 0);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].id, "velor:recycle_bin");
        assert_eq!(merged[0].exe_path, "velor:recycle_bin_full");
    }
}
