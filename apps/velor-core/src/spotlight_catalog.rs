use config::ThemeConfig;
use core_types::{TaskbarMode, WindowId};
use i18n::I18nService;
use win_platform::window_tracker::{activate_if_current, launch_path};
pub mod commands;
mod documents;
pub mod home;
mod program_index;
mod units;
pub use program_index::ProgramIndex;

use crate::ipc_handler::load_active_theme;
use crate::state::VelorAppState;

use crate::spotlight_rows::clean_path_subtitle;
pub use crate::spotlight_rows::push_spot_row;

#[derive(Clone, PartialEq, Eq)]
pub enum EntryTarget {
    Page(home::Page),
    Command(commands::Command),
    History(u64),
    ClearHistory,
    DisableHistory,
    EmptyHistory,
    NativeStart,
    Notifications,
    QuickSettings,
    PowerDialog,
    Lock,
    Window(WindowId, u32),
    Path(String),
    Program(String),
    Recent(String),
    CopyText(String),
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
    pub icon_path: Option<String>,
    pub target: EntryTarget,
}

pub fn execute_entry(
    target: &EntryTarget,
    guard: &mut VelorAppState,
    theme: &mut ThemeConfig,
) -> bool {
    match target {
        EntryTarget::Command(cmd) => return commands::run(cmd, guard),
        EntryTarget::Page(_)
        | EntryTarget::History(_)
        | EntryTarget::ClearHistory
        | EntryTarget::DisableHistory
        | EntryTarget::EmptyHistory => return false,
        EntryTarget::PowerDialog => return win_platform::window_tracker::power_dialog(),
        EntryTarget::Lock => return win_platform::window_tracker::lock_session(),
        EntryTarget::Notifications => win_platform::window_tracker::open_notification_center(),
        EntryTarget::QuickSettings => win_platform::window_tracker::open_quick_settings(),
        EntryTarget::NativeStart => win_platform::window_tracker::open_start_menu(),
        EntryTarget::Window(wid, pid) => return activate_if_current(*wid, *pid),
        EntryTarget::Path(path) | EntryTarget::Program(path) | EntryTarget::Recent(path) => {
            return launch_path(path);
        }
        EntryTarget::CopyText(text) => {
            return win_platform::clipboard::copy_text(text);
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
            guard.config_dirty = true;
        }
    }
    true
}

fn append_actions(items: &mut Vec<SpotEntry>, i18n: &I18nService) {
    let ru = i18n.active_locale().starts_with("ru");
    let actions = [
        (
            i18n.text("settings-title"),
            [0.18, 0.56, 1.0],
            EntryTarget::VelorSettings,
        ),
        (
            i18n.text("cc-title"),
            [0.34, 0.42, 0.96],
            EntryTarget::ControlCenter,
        ),
        (
            if ru {
                "Следующая тема Velor"
            } else {
                "Next Velor theme"
            }
            .into(),
            [0.76, 0.34, 0.88],
            EntryTarget::NextTheme,
        ),
        (
            i18n.text("menu-terminal"),
            [0.22, 0.24, 0.30],
            EntryTarget::Terminal,
        ),
        (
            i18n.text("sys-task-manager"),
            [0.18, 0.68, 0.48],
            EntryTarget::TaskManager,
        ),
        (
            i18n.text("cc-clean-desktop"),
            [0.92, 0.56, 0.18],
            EntryTarget::ToggleDesktopIcons,
        ),
        (
            if ru {
                "Вернуть панель задач Windows"
            } else {
                "Restore Windows taskbar"
            }
            .into(),
            [0.84, 0.30, 0.32],
            EntryTarget::RestoreTaskbar,
        ),
    ];
    let cmd = i18n.text("spotlight-cmd");
    for (title, col, target) in actions {
        items.push(SpotEntry {
            title,
            subtitle: cmd.clone(),
            kind_tag: cmd.clone(),
            badge_color: col,
            icon_path: None,
            target,
        });
    }
}

pub fn build_catalog(guard: &VelorAppState, i18n: &I18nService) -> Vec<SpotEntry> {
    let mut items =
        Vec::with_capacity(guard.windows.len() + guard.program_index.programs.len() + 7);
    append_actions(&mut items, i18n);
    commands::append(&mut items, guard, i18n);
    items.push(SpotEntry {
        title: i18n.text("clip-title"),
        subtitle: if guard.config.clipboard_history {
            "Win+V".into()
        } else {
            i18n.text("clip-disabled")
        },
        kind_tag: i18n.text("spotlight-cmd"),
        icon_path: None,
        badge_color: [0.04, 0.53, 0.66],
        target: EntryTarget::Page(home::Page::Clipboard),
    });
    home::append_shortcuts(&mut items, i18n.active_locale().starts_with("ru"));
    let open = i18n.text("spotlight-open");
    let app = i18n.text("spotlight-app");
    let mut same_title = std::collections::HashMap::new();
    for w in &guard.windows {
        let key = (&w.title, &w.exe_path);
        let ordinal = same_title.entry(key).or_insert(0usize);
        *ordinal += 1;
        let mut subtitle = clean_path_subtitle(&w.exe_path, &open);
        if *ordinal > 1 {
            subtitle.push_str(&format!(" · {ordinal}"));
        }
        items.push(SpotEntry {
            title: w.title.clone(),
            subtitle,
            kind_tag: open.clone(),
            badge_color: [0.14, 0.54, 0.92],
            icon_path: Some(w.exe_path.clone()),
            target: EntryTarget::Window(w.id, w.pid),
        });
    }
    for program in &guard.program_index.programs {
        items.push(SpotEntry {
            title: program.title.clone(),
            subtitle: if program.packaged {
                "Windows".into()
            } else {
                clean_path_subtitle(&program.path, &app)
            },
            kind_tag: app.clone(),
            badge_color: [0.24, 0.50, 0.86],
            icon_path: Some(program.path.clone()),
            target: EntryTarget::Program(program.path.clone()),
        });
    }
    home::append_search_links(&mut items, i18n.active_locale().starts_with("ru"));
    let ru = i18n.active_locale().starts_with("ru");
    items.extend(guard.program_index.recent.iter().cloned().map(|mut item| {
        if let EntryTarget::Path(file) = item.target {
            item.target = EntryTarget::Recent(file);
        }
        item.kind_tag = if ru { "Недавние" } else { "Recent" }.into();
        item.subtitle = if ru {
            "История Windows"
        } else {
            "Windows history"
        }
        .into();
        item
    }));
    items.extend(guard.program_index.documents.iter().map(|d| d.entry(ru)));
    items
}

fn swap_layout(query: &str) -> String {
    let latin = "qwertyuiop[]asdfghjkl;'zxcvbnm,./".chars();
    let russian = "йцукенгшщзхъфывапролджэячсмитьбю.".chars();
    let pairs = latin.zip(russian);
    let to_latin = query.chars().any(|c| ('а'..='я').contains(&c));
    query
        .chars()
        .map(|ch| {
            pairs
                .clone()
                .find_map(|(en, ru)| {
                    if to_latin {
                        (ru == ch).then_some(en)
                    } else {
                        (en == ch).then_some(ru)
                    }
                })
                .unwrap_or(ch)
        })
        .collect()
}

fn score(title: &str, subtitle: &str, query: &str) -> Option<u8> {
    if title == query {
        Some(0)
    } else if title.starts_with(query) {
        Some(1)
    } else if title.contains(query) {
        Some(2)
    } else if query.contains(' ') && query.split_whitespace().all(|word| title.contains(word)) {
        Some(3)
    } else if subtitle.contains(query) {
        Some(4)
    } else {
        None
    }
}

pub fn score_catalog(catalog: &[SpotEntry], query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return (0..catalog.len()).collect();
    }
    let alt = swap_layout(&q);
    let mut scored = Vec::new();
    for (idx, item) in catalog.iter().enumerate() {
        let title = item.title.to_lowercase();
        let subtitle = item.subtitle.to_lowercase();
        let rank = score(&title, &subtitle, &q).or_else(|| {
            if q == alt {
                return None;
            }
            score(&title, &subtitle, &alt).map(|rank| rank + 5)
        });
        if let Some(rank) = rank {
            scored.push((rank, idx));
        }
    }
    scored.sort_unstable();
    scored.into_iter().map(|(_, idx)| idx).collect()
}

pub fn make_calc_entry(expr: &str, result: &str, i18n: &I18nService) -> SpotEntry {
    SpotEntry {
        title: format!("= {result}"),
        subtitle: format!("{} · {}", expr.trim(), i18n.text("spotlight-copy-hint")),
        kind_tag: i18n.text("spotlight-calc"),
        badge_color: [0.16, 0.72, 0.44],
        icon_path: None,
        target: EntryTarget::CopyText(result.to_owned()),
    }
}

#[must_use]
pub fn eval_math_expr(input: &str) -> Option<String> {
    if let Some(value) = units::convert(input) {
        return Some(value);
    }
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.len() > 256 {
        return None;
    }
    let has_digit = trimmed.bytes().any(|b| b.is_ascii_digit());
    let has_op = trimmed
        .bytes()
        .any(|b| matches!(b, b'+' | b'-' | b'*' | b'/' | b'%' | b'^' | b'(' | b')'));
    let valid_chars = trimmed
        .bytes()
        .all(|b| b.is_ascii_digit() || b.is_ascii_whitespace() || b".+-*/%^()".contains(&b));
    if !has_digit || !has_op || !valid_chars {
        return None;
    }
    let mut parser = MathParser {
        bytes: trimmed.as_bytes(),
        pos: 0,
    };
    let val = parser.parse_expr()?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() || !val.is_finite() {
        return None;
    }
    if (val - val.round()).abs() < 1e-9 && val.abs() < 1e15 {
        Some(format!("{:.0}", val.round()))
    } else {
        let s = format!("{val:.6}");
        Some(s.trim_end_matches('0').trim_end_matches('.').to_owned())
    }
}

struct MathParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl MathParser<'_> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn parse_expr(&mut self) -> Option<f64> {
        let mut lhs = self.parse_term()?;
        while let Some(op) = self.peek() {
            if op == b'+' || op == b'-' {
                self.pos += 1;
                let rhs = self.parse_term()?;
                lhs = if op == b'+' { lhs + rhs } else { lhs - rhs };
            } else {
                break;
            }
        }
        Some(lhs)
    }

    fn parse_term(&mut self) -> Option<f64> {
        let mut lhs = self.parse_power()?;
        while let Some(op) = self.peek() {
            if op == b'*' || op == b'/' || op == b'%' {
                self.pos += 1;
                let rhs = self.parse_power()?;
                lhs = match op {
                    b'*' => lhs * rhs,
                    b'/' if rhs.abs() > 1e-15 => lhs / rhs,
                    b'%' if rhs.abs() > 1e-15 => lhs % rhs,
                    _ => return None,
                };
            } else {
                break;
            }
        }
        Some(lhs)
    }

    fn parse_power(&mut self) -> Option<f64> {
        let base = self.parse_unary()?;
        if self.peek() == Some(b'^') {
            self.pos += 1;
            let exp = self.parse_power()?;
            Some(base.powf(exp))
        } else {
            Some(base)
        }
    }

    fn parse_unary(&mut self) -> Option<f64> {
        match self.peek()? {
            b'+' => {
                self.pos += 1;
                self.parse_unary()
            }
            b'-' => {
                self.pos += 1;
                Some(-self.parse_unary()?)
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Option<f64> {
        if self.peek()? == b'(' {
            self.pos += 1;
            let val = self.parse_expr()?;
            if self.peek() != Some(b')') {
                return None;
            }
            self.pos += 1;
            return Some(val);
        }
        let start = self.pos;
        let mut dots = 0_u8;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_digit() {
                self.pos += 1;
            } else if b == b'.' && dots == 0 {
                dots += 1;
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return None;
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .ok()?
            .parse::<f64>()
            .ok()
    }
}

pub fn spot_row_at_y(
    lx: f32,
    ly: f32,
    spot_w: f32,
    empty_h: f32,
    row_h: f32,
    count: usize,
) -> Option<usize> {
    if !(12.0..=spot_w - 12.0).contains(&lx) || ly < empty_h + 6.0 {
        return None;
    }
    let idx = ((ly - (empty_h + 6.0)) / row_h) as usize;
    (idx < count).then_some(idx)
}

pub fn ensure_spot_icon(path: &str, uniform: bool, rctx: &mut crate::frame_render::RenderContext) {
    if rctx.icon_cache.get(path).is_none()
        && let Some(ext) = win_platform::icons::extract_app_icon_styled(path, 64, uniform)
    {
        let _ = rctx.icon_cache.get_or_upload(
            &rctx.gpu.device,
            path,
            ext.width,
            ext.height,
            &ext.pixels_rgba,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multiword_search_prefers_contiguous_match() {
        assert_eq!(score("visual studio code", "", "studio code"), Some(2));
        assert_eq!(score("visual studio code", "", "code visual"), Some(3));
        assert_eq!(score("visual studio code", "", "studio viewer"), None);
    }
    #[test]
    fn typo_layout_matches_in_both_directions() {
        assert_eq!(swap_layout("сркщьу"), "chrome");
        assert_eq!(swap_layout("ghbdtn"), "привет");
    }
    #[test]
    fn search_keeps_all_equal_titles_in_input_order() {
        let catalog: Vec<_> = (0..12)
            .map(|id| SpotEntry {
                title: "Chrome".into(),
                subtitle: "Web".into(),
                kind_tag: String::new(),
                badge_color: [0.; 3],
                icon_path: None,
                target: EntryTarget::Window(WindowId(id), 1),
            })
            .collect();
        assert_eq!(
            score_catalog(&catalog, "сркщьу"),
            (0..12).collect::<Vec<_>>()
        );
        assert_eq!(score_catalog(&catalog, "").len(), 12);
    }
}
