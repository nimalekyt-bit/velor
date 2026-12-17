use config::ThemeConfig;
use core_types::{DockPosition, LayoutMode, Point, TaskbarMode};
use i18n::I18nService;
use physics::hit_test_items;
use physics::layout::LayoutFrame;
use win_platform::context_menu::{ContextMenuItem, show_popup_menu};
use win_platform::window_host::HostWindow;

use crate::ipc_handler::load_active_theme;
use crate::state::VelorAppState;

const CMD_LAUNCH: u32 = 100;
const CMD_TOGGLE_PIN: u32 = 101;
const CMD_OPEN_LOC: u32 = 102;
const CMD_CLOSE_WIN: u32 = 103;
const CMD_THEME_BASE: u32 = 200;
const CMD_POS_BASE: u32 = 300;
const CMD_LAYOUT_BASE: u32 = 400;
const CMD_TASKBAR_KEEP: u32 = 500;
const CMD_TASKBAR_REPLACE: u32 = 501;
const CMD_EXIT: u32 = 999;

#[allow(clippy::too_many_arguments)]
pub fn handle_right_click(
    host: &HostWindow,
    i18n: &I18nService,
    local_x: f32,
    local_y: f32,
    screen_x: i32,
    screen_y: i32,
    frame: &LayoutFrame,
    guard: &mut VelorAppState,
    theme: &mut ThemeConfig,
) -> bool {
    if let Some(idx) = hit_test_items(&frame.items, Point::new(local_x, local_y))
        && let Some(app) = guard.apps.get(idx).cloned()
    {
        let items = build_app_menu(i18n, &app);
        if let Some(cmd) = show_popup_menu(host.hwnd(), screen_x, screen_y, &items) {
            apply_app_menu_cmd(cmd, idx, &app, guard);
        }
        return false;
    }

    let items = build_dock_menu(i18n, guard);
    if let Some(cmd) = show_popup_menu(host.hwnd(), screen_x, screen_y, &items) {
        return apply_dock_menu_cmd(cmd, guard, theme);
    }
    false
}

fn build_app_menu(i18n: &I18nService, app: &core_types::AppItem) -> Vec<ContextMenuItem> {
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
        ContextMenuItem::Action {
            id: CMD_LAUNCH,
            label: launch_label,
            checked: false,
            enabled: true,
        },
        ContextMenuItem::Action {
            id: CMD_TOGGLE_PIN,
            label: pin_label,
            checked: app.pinned,
            enabled: true,
        },
        ContextMenuItem::Action {
            id: CMD_OPEN_LOC,
            label: i18n.text("menu-open-location"),
            checked: false,
            enabled: true,
        },
    ];
    if app.primary_hwnd.is_some() {
        items.push(ContextMenuItem::Separator);
        items.push(ContextMenuItem::Action {
            id: CMD_CLOSE_WIN,
            label: i18n.text("menu-close-window"),
            checked: false,
            enabled: true,
        });
    }
    items
}

fn build_theme_items(active_theme: &str) -> Vec<ContextMenuItem> {
    ThemeConfig::builtin_ids()
        .iter()
        .enumerate()
        .map(|(i, id)| ContextMenuItem::Action {
            id: CMD_THEME_BASE + i as u32,
            label: ThemeConfig::builtin(id).map_or_else(|_| (*id).to_owned(), |t| t.name),
            checked: active_theme == *id,
            enabled: true,
        })
        .collect()
}

fn build_dock_menu(i18n: &I18nService, guard: &VelorAppState) -> Vec<ContextMenuItem> {
    let themes = build_theme_items(&guard.config.active_theme);

    let positions = enum_submenu(
        i18n,
        CMD_POS_BASE,
        &[
            (guard.config.position == DockPosition::Bottom, "pos-bottom"),
            (guard.config.position == DockPosition::Top, "pos-top"),
            (guard.config.position == DockPosition::Left, "pos-left"),
            (guard.config.position == DockPosition::Right, "pos-right"),
        ],
    );
    let layouts = enum_submenu(
        i18n,
        CMD_LAYOUT_BASE,
        &[
            (
                guard.config.layout == LayoutMode::FloatingDock,
                "layout-floating-dock",
            ),
            (
                guard.config.layout == LayoutMode::FullTaskbar,
                "layout-full-taskbar",
            ),
            (
                guard.config.layout == LayoutMode::SplitIslands,
                "layout-split-islands",
            ),
            (
                guard.config.layout == LayoutMode::DualBar,
                "layout-dual-bar",
            ),
        ],
    );
    let taskbar_modes = enum_submenu(
        i18n,
        CMD_TASKBAR_KEEP,
        &[
            (
                guard.config.taskbar_mode == TaskbarMode::KeepWindows,
                "taskbar-mode-keep",
            ),
            (
                guard.config.taskbar_mode == TaskbarMode::ReplaceWindows,
                "taskbar-mode-replace",
            ),
        ],
    );

    vec![
        ContextMenuItem::Submenu {
            label: i18n.text("menu-theme"),
            items: themes,
        },
        ContextMenuItem::Submenu {
            label: i18n.text("menu-position"),
            items: positions,
        },
        ContextMenuItem::Submenu {
            label: i18n.text("menu-layout"),
            items: layouts,
        },
        ContextMenuItem::Submenu {
            label: i18n.text("menu-taskbar-mode"),
            items: taskbar_modes,
        },
        ContextMenuItem::Separator,
        ContextMenuItem::Action {
            id: CMD_EXIT,
            label: i18n.text("tray-exit"),
            checked: false,
            enabled: true,
        },
    ]
}

fn enum_submenu(i18n: &I18nService, base: u32, pairs: &[(bool, &str)]) -> Vec<ContextMenuItem> {
    pairs
        .iter()
        .enumerate()
        .map(|(i, (checked, key))| ContextMenuItem::Action {
            id: base + i as u32,
            label: i18n.text(key),
            checked: *checked,
            enabled: true,
        })
        .collect()
}

fn apply_app_menu_cmd(cmd: u32, idx: usize, app: &core_types::AppItem, guard: &mut VelorAppState) {
    match cmd {
        CMD_LAUNCH => {
            if win_platform::window_tracker::launch_app(&app.exe_path) {
                guard.trigger_launch_bounce(idx);
            }
        }
        CMD_TOGGLE_PIN => guard.toggle_pin(&app.exe_path),
        CMD_OPEN_LOC => win_platform::window_tracker::open_file_location(&app.exe_path),
        CMD_CLOSE_WIN => {
            if let Some(hwnd) = app.primary_hwnd {
                win_platform::window_tracker::close_window(hwnd);
            }
        }
        _ => {}
    }
}

fn apply_dock_menu_cmd(cmd: u32, guard: &mut VelorAppState, theme: &mut ThemeConfig) -> bool {
    if cmd == CMD_EXIT {
        return true;
    }
    let ids = ThemeConfig::builtin_ids();
    if cmd >= CMD_THEME_BASE && (cmd - CMD_THEME_BASE) < ids.len() as u32 {
        guard.config.active_theme = ids[(cmd - CMD_THEME_BASE) as usize].to_owned();
        *theme = load_active_theme(&guard.config, guard.safe_mode);
        guard.config_dirty = true;
    } else if (CMD_POS_BASE..CMD_POS_BASE + 4).contains(&cmd) {
        let positions = [
            DockPosition::Bottom,
            DockPosition::Top,
            DockPosition::Left,
            DockPosition::Right,
        ];
        guard.config.position = positions[(cmd - CMD_POS_BASE) as usize];
        guard.island_width_spring = physics::Spring::new(0.0);
        guard.config_dirty = true;
    } else if (CMD_LAYOUT_BASE..CMD_LAYOUT_BASE + 4).contains(&cmd) {
        let layouts = [
            LayoutMode::FloatingDock,
            LayoutMode::FullTaskbar,
            LayoutMode::SplitIslands,
            LayoutMode::DualBar,
        ];
        guard.config.layout = layouts[(cmd - CMD_LAYOUT_BASE) as usize];
        guard.island_width_spring = physics::Spring::new(0.0);
        guard.config_dirty = true;
    } else if cmd == CMD_TASKBAR_KEEP || cmd == CMD_TASKBAR_REPLACE {
        let next_mode = if cmd == CMD_TASKBAR_REPLACE {
            TaskbarMode::ReplaceWindows
        } else {
            TaskbarMode::KeepWindows
        };
        guard.config.taskbar_mode = next_mode;
        guard.config_dirty = true;
        if next_mode == TaskbarMode::ReplaceWindows {
            let _ = win_platform::taskbar_hider::hide_explorer_taskbar();
        } else {
            let _ = win_platform::taskbar_hider::restore_explorer_taskbar();
        }
    }
    false
}
