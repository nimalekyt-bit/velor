use config::ThemeConfig;
use core_types::{DockPosition, LayoutMode, Point, TaskbarMode};
use i18n::I18nService;
use physics::hit_test_items;
use physics::layout::LayoutFrame;

use crate::glass_popup::{PopupAction, PopupItem};
use crate::ipc_handler::load_active_theme;
use crate::state::VelorAppState;

#[must_use]
pub fn build_context_popup_items(
    i18n: &I18nService,
    local_x: f32,
    local_y: f32,
    frame: &LayoutFrame,
    guard: &VelorAppState,
) -> Vec<PopupItem> {
    if let Some(idx) = hit_test_items(&frame.items, Point::new(local_x, local_y))
        && let Some(app) = guard.apps.get(idx)
    {
        return build_app_items(i18n, idx, app);
    }
    build_dock_items(i18n, guard)
}

#[must_use]
pub fn build_system_popup_items(i18n: &I18nService, guard: &VelorAppState) -> Vec<PopupItem> {
    let is_full_macos = guard.config.layout == LayoutMode::DualBar
        && guard.config.taskbar_mode == TaskbarMode::ReplaceWindows;
    vec![
        PopupItem::Action {
            action: PopupAction::OpenSettings,
            label: i18n.text("menu-settings"),
            checked: false,
        },
        PopupItem::Action {
            action: PopupAction::ToggleFullMacos,
            label: i18n.text("menu-macos-full"),
            checked: is_full_macos,
        },
        PopupItem::Separator,
        PopupItem::Action {
            action: PopupAction::OpenStart,
            label: i18n.text("sys-start"),
            checked: false,
        },
        PopupItem::Action {
            action: PopupAction::OpenWindowsSettings,
            label: i18n.text("sys-settings"),
            checked: false,
        },
        PopupItem::Action {
            action: PopupAction::OpenTaskManager,
            label: i18n.text("sys-task-manager"),
            checked: false,
        },
        PopupItem::Separator,
        PopupItem::Action {
            action: PopupAction::CycleTheme,
            label: format!(
                "{} ({})",
                i18n.text("menu-theme"),
                guard.config.active_theme
            ),
            checked: false,
        },
        PopupItem::Separator,
        PopupItem::Action {
            action: PopupAction::ExitApp,
            label: i18n.text("tray-exit"),
            checked: false,
        },
    ]
}

fn build_app_items(i18n: &I18nService, idx: usize, app: &core_types::AppItem) -> Vec<PopupItem> {
    let launch_label = if app.window_count > 0 {
        i18n.text("menu-new-window")
    } else {
        i18n.text("menu-launch")
    };
    let pin_label = if app.pinned {
        i18n.text("menu-unpin")
    } else {
        i18n.text("menu-pin")
    };
    let mut items = vec![
        PopupItem::Action {
            action: PopupAction::LaunchOrNew(idx),
            label: launch_label,
            checked: false,
        },
        PopupItem::Action {
            action: PopupAction::TogglePin(idx),
            label: pin_label,
            checked: app.pinned,
        },
        PopupItem::Action {
            action: PopupAction::OpenLocation(idx),
            label: i18n.text("menu-open-location"),
            checked: false,
        },
    ];
    if app.primary_hwnd.is_some() {
        items.push(PopupItem::Separator);
        items.push(PopupItem::Action {
            action: PopupAction::CloseWindow(idx),
            label: i18n.text("menu-close-window"),
            checked: false,
        });
    }
    items
}

pub fn build_dock_items(i18n: &I18nService, guard: &VelorAppState) -> Vec<PopupItem> {
    let is_full_macos = guard.config.layout == LayoutMode::DualBar
        && guard.config.taskbar_mode == TaskbarMode::ReplaceWindows;
    vec![
        PopupItem::Action {
            action: PopupAction::OpenSettings,
            label: i18n.text("menu-settings"),
            checked: false,
        },
        PopupItem::Action {
            action: PopupAction::ToggleFullMacos,
            label: i18n.text("menu-macos-full"),
            checked: is_full_macos,
        },
        PopupItem::Action {
            action: PopupAction::CycleTheme,
            label: format!(
                "{} ({})",
                i18n.text("menu-theme"),
                guard.config.active_theme
            ),
            checked: false,
        },
        PopupItem::Separator,
        PopupItem::Action {
            action: PopupAction::SetLayout(LayoutMode::DualBar),
            label: i18n.text("layout-dual-bar"),
            checked: guard.config.layout == LayoutMode::DualBar,
        },
        PopupItem::Action {
            action: PopupAction::SetLayout(LayoutMode::FloatingDock),
            label: i18n.text("layout-floating-dock"),
            checked: guard.config.layout == LayoutMode::FloatingDock,
        },
        PopupItem::Separator,
        PopupItem::Action {
            action: PopupAction::SetPosition(DockPosition::Bottom),
            label: i18n.text("pos-bottom"),
            checked: guard.config.position == DockPosition::Bottom,
        },
        PopupItem::Action {
            action: PopupAction::SetPosition(DockPosition::Left),
            label: i18n.text("pos-left"),
            checked: guard.config.position == DockPosition::Left,
        },
        PopupItem::Action {
            action: PopupAction::SetPosition(DockPosition::Right),
            label: i18n.text("pos-right"),
            checked: guard.config.position == DockPosition::Right,
        },
        PopupItem::Separator,
        PopupItem::Action {
            action: PopupAction::ExitApp,
            label: i18n.text("tray-exit"),
            checked: false,
        },
    ]
}

pub fn apply_popup_action(
    action: PopupAction,
    guard: &mut VelorAppState,
    theme: &mut ThemeConfig,
) -> bool {
    match action {
        PopupAction::LaunchOrNew(idx) => {
            if let Some(app) = guard.apps.get(idx).cloned()
                && win_platform::window_tracker::launch_app(&app.exe_path)
            {
                guard.trigger_launch_bounce(idx);
            }
        }
        PopupAction::TogglePin(idx) => {
            if let Some(app) = guard.apps.get(idx).cloned() {
                guard.toggle_pin(&app.exe_path);
            }
        }
        PopupAction::OpenLocation(idx) => {
            if let Some(app) = guard.apps.get(idx) {
                win_platform::window_tracker::open_file_location(&app.exe_path);
            }
        }
        PopupAction::CloseWindow(idx) => {
            if let Some(hwnd) = guard.apps.get(idx).and_then(|a| a.primary_hwnd) {
                win_platform::window_tracker::close_window(hwnd);
            }
        }
        PopupAction::OpenSettings => guard.open_settings_requested = true,
        PopupAction::ToggleFullMacos => {
            let currently_full = guard.config.layout == LayoutMode::DualBar
                && guard.config.taskbar_mode == TaskbarMode::ReplaceWindows;
            if currently_full {
                guard.config.taskbar_mode = TaskbarMode::KeepWindows;
                let _ = win_platform::taskbar_hider::restore_explorer_taskbar();
            } else {
                guard.config.layout = LayoutMode::DualBar;
                guard.config.position = DockPosition::Bottom;
                guard.config.taskbar_mode = TaskbarMode::ReplaceWindows;
                let _ = win_platform::taskbar_hider::hide_explorer_taskbar();
            }
            guard.island_width_spring = physics::Spring::new(0.0);
            guard.config_dirty = true;
        }
        PopupAction::OpenStart => win_platform::window_tracker::open_start_menu(),
        PopupAction::OpenTaskManager => win_platform::window_tracker::open_task_manager(),
        PopupAction::OpenWindowsSettings => win_platform::window_tracker::open_windows_settings(),
        PopupAction::CycleTheme => {
            let ids = ThemeConfig::builtin_ids();
            let cur = ids
                .iter()
                .position(|&id| id == guard.config.active_theme)
                .unwrap_or(0);
            guard.config.active_theme = ids[(cur + 1) % ids.len()].to_owned();
            *theme = load_active_theme(&guard.config, guard.safe_mode);
            guard.config_dirty = true;
        }
        PopupAction::SetPosition(pos) => {
            guard.config.position = pos;
            guard.island_width_spring = physics::Spring::new(0.0);
            guard.config_dirty = true;
        }
        PopupAction::SetLayout(layout) => {
            guard.config.layout = layout;
            guard.island_width_spring = physics::Spring::new(0.0);
            guard.config_dirty = true;
        }
        PopupAction::ExitApp => return true,
    }
    false
}
