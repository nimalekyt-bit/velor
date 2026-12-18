use config::ThemeConfig;
use core_types::{TaskbarMode, WindowId};
use i18n::I18nService;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use win_platform::window_tracker::{activate_window, launch_path};

use crate::ipc_handler::load_active_theme;
use crate::state::VelorAppState;

#[derive(Clone)]
pub enum EntryTarget {
    Window(WindowId),
    Path(String),
    VelorSettings,
    ControlCenter,
    NextTheme,
    Terminal,
    TaskManager,
    ToggleDesktopIcons,
    RestoreTaskbar,
}

#[derive(Clone)]
pub struct SpotEntry {
    pub title: String,
    pub subtitle: String,
    pub kind_tag: String,
    pub badge_color: [f32; 3],
    pub target: EntryTarget,
}

pub fn execute_entry(target: &EntryTarget, guard: &mut VelorAppState, theme: &mut ThemeConfig) {
    match target {
        EntryTarget::Window(wid) => activate_window(*wid),
        EntryTarget::Path(path) => {
            let _ = launch_path(path);
        }
        EntryTarget::VelorSettings => guard.open_settings_requested = true,
        EntryTarget::ControlCenter => guard.toggle_control_center_requested = true,
        EntryTarget::NextTheme => {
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
        EntryTarget::Terminal => win_platform::window_tracker::open_terminal(),
        EntryTarget::TaskManager => win_platform::window_tracker::open_task_manager(),
        EntryTarget::ToggleDesktopIcons => {
            let _ = win_platform::desktop_icons::toggle_desktop_icons();
        }
        EntryTarget::RestoreTaskbar => {
            guard.config.taskbar_mode = TaskbarMode::KeepWindows;
            let _ = win_platform::taskbar_hider::restore_explorer_taskbar();
            guard.config_dirty = true;
        }
    }
}

pub fn build_catalog(guard: &VelorAppState, i18n: &I18nService) -> Vec<SpotEntry> {
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    let actions = [
        (
            "Velor: Settings",
            "spotlight-cmd",
            [0.18, 0.56, 1.0],
            EntryTarget::VelorSettings,
        ),
        (
            "Velor: Control Center",
            "spotlight-cmd",
            [0.34, 0.42, 0.96],
            EntryTarget::ControlCenter,
        ),
        (
            "Velor: Next Theme",
            "spotlight-cmd",
            [0.76, 0.34, 0.88],
            EntryTarget::NextTheme,
        ),
        (
            "Terminal",
            "spotlight-cmd",
            [0.22, 0.24, 0.30],
            EntryTarget::Terminal,
        ),
        (
            "Task Manager",
            "spotlight-cmd",
            [0.18, 0.68, 0.48],
            EntryTarget::TaskManager,
        ),
        (
            "Toggle Desktop Icons",
            "spotlight-cmd",
            [0.92, 0.56, 0.18],
            EntryTarget::ToggleDesktopIcons,
        ),
        (
            "Restore Windows Taskbar",
            "spotlight-cmd",
            [0.84, 0.30, 0.32],
            EntryTarget::RestoreTaskbar,
        ),
    ];
    for (title, tag_key, col, target) in actions {
        seen.insert(title.to_lowercase());
        items.push(SpotEntry {
            title: title.to_owned(),
            subtitle: i18n.text(tag_key),
            kind_tag: i18n.text(tag_key),
            badge_color: col,
            target,
        });
    }
    for app in &guard.apps {
        if let Some(wid) = app.primary_hwnd
            && seen.insert(app.title.to_lowercase())
        {
            items.push(SpotEntry {
                title: app.title.clone(),
                subtitle: app.exe_path.clone(),
                kind_tag: i18n.text("spotlight-open"),
                badge_color: [0.14, 0.54, 0.92],
                target: EntryTarget::Window(wid),
            });
        }
    }
    for root in start_menu_dirs() {
        scan_lnk_dir(&root, 0, &mut seen, &mut items, i18n);
    }
    items
}

fn start_menu_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(pd) = std::env::var("ProgramData") {
        dirs.push(Path::new(&pd).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Ok(ad) = std::env::var("APPDATA") {
        dirs.push(Path::new(&ad).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    dirs
}

fn scan_lnk_dir(
    dir: &Path,
    depth: u8,
    seen: &mut HashSet<String>,
    out: &mut Vec<SpotEntry>,
    i18n: &I18nService,
) {
    if depth > 2 || out.len() > 160 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for ent in rd.flatten() {
        let p = ent.path();
        if p.is_dir() {
            scan_lnk_dir(&p, depth + 1, seen, out, i18n);
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
            && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
        {
            let lower = stem.to_lowercase();
            if lower.contains("uninstall") || !seen.insert(lower) {
                continue;
            }
            out.push(SpotEntry {
                title: stem.to_owned(),
                subtitle: p.to_string_lossy().into_owned(),
                kind_tag: i18n.text("spotlight-app"),
                badge_color: [0.24, 0.50, 0.86],
                target: EntryTarget::Path(p.to_string_lossy().into_owned()),
            });
        }
    }
}
