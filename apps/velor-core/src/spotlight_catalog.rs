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

pub fn execute_entry(target: &EntryTarget, guard: &mut VelorAppState, theme: &mut ThemeConfig) {
    match target {
        EntryTarget::Window(wid) => activate_window(*wid),
        EntryTarget::Path(path) => {
            let _ = launch_path(path);
        }
        EntryTarget::CopyText(text) => {
            let _ = win_platform::clipboard::copy_text(text);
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
            icon_path: None,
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
                icon_path: Some(app.exe_path.clone()),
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
            let p_str = p.to_string_lossy().into_owned();
            out.push(SpotEntry {
                title: stem.to_owned(),
                subtitle: p_str.clone(),
                kind_tag: i18n.text("spotlight-app"),
                badge_color: [0.24, 0.50, 0.86],
                icon_path: Some(p_str.clone()),
                target: EntryTarget::Path(p_str),
            });
        }
    }
}

pub fn score_catalog(catalog: &[SpotEntry], query: &str, max_rows: usize) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    let mut scored: Vec<(i32, usize)> = Vec::new();
    for (idx, item) in catalog.iter().enumerate() {
        if q.is_empty() {
            if matches!(
                item.target,
                EntryTarget::VelorSettings
                    | EntryTarget::ControlCenter
                    | EntryTarget::NextTheme
                    | EntryTarget::Terminal
                    | EntryTarget::Window(_)
            ) {
                scored.push((idx as i32, idx));
            }
            continue;
        }
        let title_l = item.title.to_lowercase();
        let sub_l = item.subtitle.to_lowercase();
        if title_l.starts_with(&q) {
            scored.push((0, idx));
        } else if title_l.contains(&q) {
            scored.push((1, idx));
        } else if sub_l.contains(&q) {
            scored.push((2, idx));
        }
    }
    scored.sort_by_key(|&(score, idx)| (score, idx));
    scored
        .into_iter()
        .map(|(_, idx)| idx)
        .take(max_rows)
        .collect()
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
    let trimmed = input.trim();
    if trimmed.is_empty() {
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

#[allow(clippy::too_many_arguments)]
pub fn push_spot_row(
    row_idx: usize,
    active: bool,
    has_gpu_icon: bool,
    entry: &SpotEntry,
    spot_w: f32,
    empty_h: f32,
    row_h: f32,
    s: f32,
    alpha: f32,
    fg: [f32; 4],
    sub: [f32; 4],
    cmds: &mut Vec<render_engine::OverlayDrawCmd>,
) {
    use render_engine::{OverlayDrawCmd, OverlayTextAlign};
    let ry = empty_h + 6.0 + row_idx as f32 * row_h;
    let title_col = if active { [1.0, 1.0, 1.0, alpha] } else { fg };
    let sub_col = if active {
        [1.0, 1.0, 1.0, 0.78 * alpha]
    } else {
        sub
    };
    if !has_gpu_icon {
        let bc = entry.badge_color;
        let glyph = if matches!(entry.target, EntryTarget::CopyText(_)) {
            "=".to_owned()
        } else {
            entry
                .title
                .chars()
                .next()
                .unwrap_or('V')
                .to_uppercase()
                .to_string()
        };
        cmds.extend([
            OverlayDrawCmd::RoundedPill {
                x: 24.0 * s,
                y: (ry + 7.0) * s,
                w: 28.0 * s,
                h: 28.0 * s,
                radius: 7.0 * s,
                fill: [bc[0], bc[1], bc[2], 0.92 * alpha],
                border: [1.0, 1.0, 1.0, 0.25 * alpha],
            },
            OverlayDrawCmd::Text {
                text: glyph,
                x: 24.0 * s,
                y: (ry + 7.0) * s,
                w: 28.0 * s,
                h: 28.0 * s,
                color: [1.0, 1.0, 1.0, alpha],
                size_px: 13.0 * s,
                bold: true,
                align: OverlayTextAlign::Center,
            },
        ]);
    }
    cmds.extend([
        OverlayDrawCmd::Text {
            text: entry.title.clone(),
            x: 62.0 * s,
            y: (ry + 5.0) * s,
            w: 360.0 * s,
            h: 20.0 * s,
            color: title_col,
            size_px: 13.2 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: entry.subtitle.clone(),
            x: 62.0 * s,
            y: (ry + 23.0) * s,
            w: 360.0 * s,
            h: 15.0 * s,
            color: sub_col,
            size_px: 10.6 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: entry.kind_tag.clone(),
            x: (spot_w - 134.0) * s,
            y: ry * s,
            w: 108.0 * s,
            h: (row_h - 4.0) * s,
            color: sub_col,
            size_px: 10.8 * s,
            bold: false,
            align: OverlayTextAlign::Right,
        },
    ]);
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
