use config::ThemeConfig;
use core_types::{DockPosition, LayoutMode, TaskbarMode};
use i18n::I18nService;
use physics::layout::LayoutFrame;

use crate::actions::hit_test_dock_visual;
use crate::glass_popup::{PopupAction, PopupItem};
use crate::ipc_handler::load_active_theme;
use crate::state::VelorAppState;

fn act(action: PopupAction, label: String, shortcut: &'static str, checked: bool) -> PopupItem {
    PopupItem::Action {
        action,
        label,
        shortcut,
        checked,
    }
}

#[must_use]
pub fn build_context_popup_items(
    i18n: &I18nService,
    local_x: f32,
    local_y: f32,
    frame: &LayoutFrame,
    guard: &VelorAppState,
) -> Vec<PopupItem> {
    if let Some(idx) = hit_test_dock_visual(guard, frame, local_x, local_y)
        && let Some(app) = guard.apps.get(idx)
    {
        return build_app_items(i18n, idx, app, &guard.config.stacks.folders);
    }
    build_dock_items(i18n, guard)
}

#[must_use]
pub fn build_system_popup_items(i18n: &I18nService, guard: &VelorAppState) -> Vec<PopupItem> {
    let is_full = guard.config.layout == LayoutMode::DualBar
        && guard.config.taskbar_mode == TaskbarMode::ReplaceWindows;
    vec![
        act(
            PopupAction::OpenSettings,
            i18n.text("menu-settings"),
            "⌘,",
            false,
        ),
        act(
            PopupAction::ToggleTray,
            i18n.text("menu-system-tray"),
            "",
            false,
        ),
        act(
            PopupAction::ToggleFullMacos,
            i18n.text("menu-macos-full"),
            "",
            is_full,
        ),
        PopupItem::Separator,
        act(PopupAction::OpenStart, i18n.text("sys-start"), "Win", false),
        act(
            PopupAction::OpenWindowsSettings,
            i18n.text("sys-settings"),
            "Win+I",
            false,
        ),
        act(
            PopupAction::OpenTaskManager,
            i18n.text("sys-task-manager"),
            "",
            false,
        ),
        PopupItem::Separator,
        act(PopupAction::ExitApp, i18n.text("tray-exit"), "Esc", false),
    ]
}

#[must_use]
pub fn build_file_popup_items(i18n: &I18nService) -> Vec<PopupItem> {
    vec![
        act(
            PopupAction::OpenExplorer,
            i18n.text("menu-explorer"),
            "Win+E",
            false,
        ),
        act(
            PopupAction::OpenTerminal,
            i18n.text("menu-terminal"),
            "",
            false,
        ),
        PopupItem::Separator,
        act(
            PopupAction::ShowDesktop,
            i18n.text("menu-show-desktop"),
            "Win+D",
            false,
        ),
    ]
}

#[must_use]
pub fn build_view_popup_items(i18n: &I18nService, guard: &VelorAppState) -> Vec<PopupItem> {
    let mut items = Vec::new();
    for id in ThemeConfig::builtin_ids() {
        let name = ThemeConfig::builtin(id).map_or_else(|_| (*id).to_owned(), |t| t.name);
        items.push(act(
            PopupAction::SetTheme((*id).to_owned()),
            name,
            "",
            guard.config.active_theme == *id,
        ));
    }
    items.push(PopupItem::Separator);
    items.push(act(
        PopupAction::ToggleWindowPreviews,
        i18n.text("settings-window-previews"),
        "",
        guard.config.window_previews_enabled,
    ));
    items.push(act(
        PopupAction::ToggleTopBarTransparent,
        i18n.text("settings-topbar-transparent"),
        "",
        guard.config.top_bar_transparent,
    ));
    items.push(act(
        PopupAction::ToggleDesktopIcons,
        i18n.text("menu-hide-desktop-icons"),
        "",
        !win_platform::desktop_icons::are_desktop_icons_visible(),
    ));
    items.push(act(
        PopupAction::OpenSettings,
        i18n.text("menu-settings"),
        "⌘,",
        false,
    ));
    items
}

#[must_use]
pub fn build_windows_popup_items(i18n: &I18nService, guard: &VelorAppState) -> Vec<PopupItem> {
    let mut items = Vec::new();
    for app in guard.apps.iter().take(10) {
        if let Some(hwnd) = app.primary_hwnd {
            items.push(act(
                PopupAction::ActivateWindow(hwnd),
                app.title.clone(),
                "",
                app.state == core_types::WindowState::Focused,
            ));
        }
    }
    if !items.is_empty() {
        items.push(PopupItem::Separator);
    }
    items.push(act(
        PopupAction::ShowDesktop,
        i18n.text("menu-show-desktop"),
        "Win+D",
        false,
    ));
    items
}

fn build_app_items(
    i18n: &I18nService,
    idx: usize,
    app: &core_types::AppItem,
    folders: &[config::schema::StackFolder],
) -> Vec<PopupItem> {
    if app.id == "velor:stack_downloads" {
        let mut items = Vec::new();
        for (label, dir) in crate::stack_popover::layout::resolve_folders(folders) {
            items.push(act(
                PopupAction::OpenPath(dir.to_string_lossy().into_owned()),
                if label.starts_with("stack-") {
                    i18n.text(&label)
                } else {
                    label
                },
                "",
                false,
            ));
        }
        return items;
    }
    if app.id == "velor:recycle_bin" {
        return vec![
            act(
                PopupAction::OpenRecycleBin,
                i18n.text("ctx-open-recycle-bin"),
                "",
                false,
            ),
            PopupItem::Separator,
            act(
                PopupAction::EmptyRecycleBin,
                i18n.text("ctx-empty-recycle-bin"),
                "",
                false,
            ),
        ];
    }
    let launch_label = i18n.text(if app.window_count > 0 {
        "menu-new-window"
    } else {
        "menu-launch"
    });
    let pin_label = i18n.text(if app.pinned { "menu-unpin" } else { "menu-pin" });
    let mut items = vec![
        act(PopupAction::LaunchOrNew(idx), launch_label, "MMB", false),
        act(PopupAction::TogglePin(idx), pin_label, "", app.pinned),
        act(
            PopupAction::OpenLocation(idx),
            i18n.text("menu-open-location"),
            "",
            false,
        ),
    ];
    if app.primary_hwnd.is_some() {
        items.push(PopupItem::Separator);
        items.push(act(
            PopupAction::CloseWindow(idx),
            i18n.text("menu-close-window"),
            "",
            false,
        ));
    }
    let recents = win_platform::jump_lists::read_recent_files_for_app(&app.exe_path, 4);
    if !recents.is_empty() {
        items.push(PopupItem::Separator);
        for rec in recents {
            items.push(act(PopupAction::OpenPath(rec.path), rec.label, "", false));
        }
    }
    items
}

pub fn build_dock_items(i18n: &I18nService, guard: &VelorAppState) -> Vec<PopupItem> {
    let is_full = guard.config.layout == LayoutMode::DualBar
        && guard.config.taskbar_mode == TaskbarMode::ReplaceWindows;
    vec![
        act(
            PopupAction::OpenSettings,
            i18n.text("menu-settings"),
            "⌘,",
            false,
        ),
        act(
            PopupAction::ToggleTray,
            i18n.text("menu-system-tray"),
            "",
            false,
        ),
        act(
            PopupAction::ToggleFullMacos,
            i18n.text("menu-macos-full"),
            "",
            is_full,
        ),
        act(
            PopupAction::CycleTheme,
            format!(
                "{} ({})",
                i18n.text("menu-theme"),
                guard.config.active_theme
            ),
            "",
            false,
        ),
        PopupItem::Separator,
        act(
            PopupAction::SetLayout(LayoutMode::DualBar),
            i18n.text("layout-dual-bar"),
            "",
            guard.config.layout == LayoutMode::DualBar,
        ),
        act(
            PopupAction::SetLayout(LayoutMode::FloatingDock),
            i18n.text("layout-floating-dock"),
            "",
            guard.config.layout == LayoutMode::FloatingDock,
        ),
        PopupItem::Separator,
        act(
            PopupAction::SetPosition(DockPosition::Bottom),
            i18n.text("pos-bottom"),
            "",
            guard.config.position == DockPosition::Bottom,
        ),
        act(
            PopupAction::SetPosition(DockPosition::Left),
            i18n.text("pos-left"),
            "",
            guard.config.position == DockPosition::Left,
        ),
        act(
            PopupAction::SetPosition(DockPosition::Right),
            i18n.text("pos-right"),
            "",
            guard.config.position == DockPosition::Right,
        ),
        PopupItem::Separator,
        act(PopupAction::ExitApp, i18n.text("tray-exit"), "Esc", false),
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
        PopupAction::ActivateWindow(hwnd) => {
            win_platform::window_tracker::activate_or_toggle_window(hwnd);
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
        PopupAction::OpenPath(path) => {
            let _ = win_platform::jump_lists::open_target_default(std::path::Path::new(&path));
        }
        PopupAction::CloseWindow(idx) => {
            if let Some(hwnd) = guard.apps.get(idx).and_then(|a| a.primary_hwnd) {
                win_platform::window_tracker::close_window(hwnd);
            }
        }
        PopupAction::OpenRecycleBin => win_platform::recycle_bin::open_recycle_bin(),
        PopupAction::EmptyRecycleBin => {
            win_platform::recycle_bin::empty_recycle_bin();
            guard.poll_recycle_bin();
        }
        PopupAction::OpenSettings => guard.open_settings_requested = true,
        PopupAction::ToggleFullMacos => toggle_full_macos_mode(guard),
        PopupAction::OpenStart
            if guard.config.win_key_action == core_types::WinKeyAction::VelorLauncher =>
        {
            guard.toggle_spotlight_requested = true
        }
        PopupAction::OpenStart => win_platform::window_tracker::open_start_menu(),
        PopupAction::OpenExplorer => win_platform::window_tracker::open_explorer(),
        PopupAction::OpenTerminal => win_platform::window_tracker::open_terminal(),
        PopupAction::OpenTaskManager => win_platform::window_tracker::open_task_manager(),
        PopupAction::OpenWindowsSettings => win_platform::window_tracker::open_windows_settings(),
        PopupAction::ShowDesktop => win_platform::window_tracker::minimize_all_windows(),
        PopupAction::SetTheme(id) => {
            guard.config.active_theme = id;
            *theme = load_active_theme(&guard.config, guard.safe_mode);
            guard.backdrop_refresh_requested = true;
            guard.config_dirty = true;
        }
        PopupAction::CycleTheme => {
            let ids = ThemeConfig::builtin_ids();
            let cur = ids
                .iter()
                .position(|&id| id == guard.config.active_theme)
                .unwrap_or(0);
            guard.config.active_theme = ids[(cur + 1) % ids.len()].to_owned();
            *theme = load_active_theme(&guard.config, guard.safe_mode);
            guard.backdrop_refresh_requested = true;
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
        other => apply_misc_popup_action(other, guard),
    }
    false
}

fn apply_misc_popup_action(action: PopupAction, guard: &mut VelorAppState) {
    match action {
        PopupAction::ToggleDesktopIcons => {
            let _ = win_platform::desktop_icons::toggle_desktop_icons();
        }
        PopupAction::ToggleWindowPreviews => {
            guard.config.window_previews_enabled = !guard.config.window_previews_enabled;
            guard.config_dirty = true;
        }
        PopupAction::ToggleTopBarTransparent => {
            guard.config.top_bar_transparent = !guard.config.top_bar_transparent;
            guard.config_dirty = true;
        }
        PopupAction::ToggleTray => guard.toggle_tray_requested = Some(-1),
        _ => {}
    }
}

fn toggle_full_macos_mode(guard: &mut VelorAppState) {
    let currently_full = guard.config.layout == LayoutMode::DualBar
        && guard.config.taskbar_mode == TaskbarMode::ReplaceWindows;
    if currently_full {
        guard.config.taskbar_mode = TaskbarMode::KeepWindows;
    } else {
        guard.config.layout = LayoutMode::DualBar;
        guard.config.position = DockPosition::Bottom;
        guard.config.taskbar_mode = TaskbarMode::ReplaceWindows;
    }
    guard.island_width_spring = physics::Spring::new(0.0);
    guard.config_dirty = true;
}
