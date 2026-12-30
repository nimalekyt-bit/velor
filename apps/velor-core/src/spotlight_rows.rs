use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::macos_icons::{
    push_cc_icon, push_desktop_clean_icon, push_dock_bar_icon, push_gear_icon, push_sparkle_icon,
    push_terminal_icon,
};
use crate::spotlight_catalog::{EntryTarget, SpotEntry};

#[must_use]
pub fn spot_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices().nth(char_idx).map_or(s.len(), |(i, _)| i)
}

pub fn spot_insert_str(query: &mut String, caret: &mut usize, text: &str) {
    let b = spot_byte_idx(query, *caret);
    let remaining = 256usize.saturating_sub(query.chars().count());
    let clean: String = text
        .chars()
        .map(|ch| if ch.is_whitespace() { ' ' } else { ch })
        .filter(|c| !c.is_control())
        .take(remaining)
        .collect();
    let added = clean.chars().count();
    query.insert_str(b, &clean);
    *caret += added;
}

pub fn spot_backspace(query: &mut String, caret: &mut usize) -> bool {
    if *caret == 0 {
        return false;
    }
    let start = spot_byte_idx(query, *caret - 1);
    let end = spot_byte_idx(query, *caret);
    query.replace_range(start..end, "");
    *caret -= 1;
    true
}

pub fn spot_delete(query: &mut String, caret: usize) -> bool {
    if caret >= query.chars().count() {
        return false;
    }
    let start = spot_byte_idx(query, caret);
    let end = spot_byte_idx(query, caret + 1);
    query.replace_range(start..end, "");
    true
}

pub enum SpotKeyOutcome {
    None,
    QueryChanged,
    Activate,
}

pub fn apply_spot_keydown(
    vk: u16,
    query: &mut String,
    caret: &mut usize,
    selected: &mut usize,
    visible_count: usize,
) -> SpotKeyOutcome {
    let len = query.chars().count();
    match vk {
        0x08 if spot_backspace(query, caret) => SpotKeyOutcome::QueryChanged,
        0x2E if spot_delete(query, *caret) => SpotKeyOutcome::QueryChanged,
        0x25 => {
            *caret = caret.saturating_sub(1);
            SpotKeyOutcome::None
        }
        0x27 => {
            *caret = (*caret + 1).min(len);
            SpotKeyOutcome::None
        }
        0x24 => {
            *caret = 0;
            SpotKeyOutcome::None
        }
        0x23 => {
            *caret = len;
            SpotKeyOutcome::None
        }
        0x8056 => {
            if let Some(clip) = win_platform::clipboard::read_text() {
                spot_insert_str(query, caret, &clip);
                return SpotKeyOutcome::QueryChanged;
            }
            SpotKeyOutcome::None
        }
        0x8041 => {
            query.clear();
            *caret = 0;
            SpotKeyOutcome::QueryChanged
        }
        0x26 => {
            *selected = selected.saturating_sub(1);
            SpotKeyOutcome::None
        }
        0x28 | 0x09 if visible_count > 0 => {
            *selected = (*selected + 1).min(visible_count - 1);
            SpotKeyOutcome::None
        }
        0x0D => SpotKeyOutcome::Activate,
        _ => SpotKeyOutcome::None,
    }
}

pub fn push_spot_caret(
    query: &str,
    caret: usize,
    s: f32,
    alpha: f32,
    max_w_dip: f32,
    overlay: &render_engine::D2DOverlayRenderer,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let prefix_end = spot_byte_idx(query, caret);
    let caret_off = if query.is_empty() || caret == 0 {
        0.0
    } else {
        overlay
            .measure_text_width(&query[..prefix_end], 20.0 * s, false)
            .unwrap_or(caret as f32 * 10.2 * s)
            .min(max_w_dip * s)
    };
    let cx = 57.5 * s + caret_off;
    cmds.push(OverlayDrawCmd::Line {
        x1: cx,
        y1: 21.0 * s,
        x2: cx,
        y2: 45.0 * s,
        width: 2.0 * s,
        color: [0.24, 0.68, 1.0, 0.94 * alpha],
    });
}

#[must_use]
pub fn clean_path_subtitle(path: &str, fallback: &str) -> String {
    let p = std::path::Path::new(path);
    let stem = p
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let parent = p
        .parent()
        .and_then(|d| d.file_name())
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| {
            !s.is_empty()
                && !s.eq_ignore_ascii_case("programs")
                && !s.eq_ignore_ascii_case("system32")
                && !s.to_lowercase().starts_with("app-")
        });
    match (parent, stem) {
        (Some(dir), Some(name)) if !dir.eq_ignore_ascii_case(name) => {
            format!("{fallback} • {dir}")
        }
        (_, Some(name)) => format!("{fallback} • {name}"),
        _ => fallback.to_owned(),
    }
}

fn push_section_glyph(
    page: &crate::spotlight_catalog::home::Page,
    cx: f32,
    cy: f32,
    gs: f32,
    fg: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    use crate::spotlight_catalog::home::Page;
    match page {
        Page::System => push_gear_icon(cx, cy, gs, fg, cmds),
        Page::Windows | Page::Processes => push_dock_bar_icon(cx, cy, gs, fg, cmds),
        Page::Pins => push_sparkle_icon(cx, cy, gs, fg, cmds),
        Page::Clipboard | Page::Recent => {
            cmds.push(OverlayDrawCmd::StrokeCircle {
                cx,
                cy,
                r: 7. * gs,
                width: 1.45 * gs,
                color: fg,
            });
            for (dx, dy) in [(0., -4.), (3., 2.)] {
                cmds.push(OverlayDrawCmd::Line {
                    x1: cx,
                    y1: cy,
                    x2: cx + dx * gs,
                    y2: cy + dy * gs,
                    width: 1.5 * gs,
                    color: fg,
                });
            }
        }
        Page::Places => push_desktop_clean_icon(cx, cy, gs, fg, cmds),
        Page::Apps => {
            for i in 0..4 {
                cmds.push(OverlayDrawCmd::RoundedPill {
                    x: cx + (-7. + 8. * (i % 2) as f32) * gs,
                    y: cy + (-7. + 8. * (i / 2) as f32) * gs,
                    w: 6. * gs,
                    h: 6. * gs,
                    radius: 1.5 * gs,
                    fill: fg,
                    border: [0.; 4],
                });
            }
        }
        Page::Home => {
            for dy in [-5., 5.] {
                cmds.push(OverlayDrawCmd::Line {
                    x1: cx - 3. * gs,
                    y1: cy,
                    x2: cx + 2. * gs,
                    y2: cy + dy * gs,
                    width: 1.8 * gs,
                    color: fg,
                });
            }
        }
    }
}

fn push_cmd_glyph(
    target: &EntryTarget,
    cx: f32,
    cy: f32,
    s: f32,
    fg: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let gs = s * 0.86;
    match target {
        EntryTarget::Page(page) => push_section_glyph(page, cx, cy, gs, fg, cmds),
        EntryTarget::VelorSettings => push_gear_icon(cx, cy, gs, fg, cmds),
        EntryTarget::ControlCenter
        | EntryTarget::Command(crate::spotlight_catalog::commands::Command::Outputs) => {
            push_cc_icon(cx, cy, gs * 0.92, fg, cmds)
        }
        EntryTarget::NextTheme => push_sparkle_icon(cx, cy, gs * 0.9, fg, cmds),
        EntryTarget::Terminal => push_terminal_icon(cx, cy, gs * 0.92, fg, cmds),
        EntryTarget::TaskManager => {
            let pts = [
                (cx - 5.5 * gs, cy + 0.5 * gs),
                (cx - 2.6 * gs, cy + 0.5 * gs),
                (cx - 1.1 * gs, cy - 4.0 * gs),
                (cx + 1.0 * gs, cy + 4.0 * gs),
                (cx + 2.6 * gs, cy - 0.5 * gs),
                (cx + 5.5 * gs, cy - 0.5 * gs),
            ];
            for w in pts.windows(2) {
                cmds.push(OverlayDrawCmd::Line {
                    x1: w[0].0,
                    y1: w[0].1,
                    x2: w[1].0,
                    y2: w[1].1,
                    width: 1.5 * gs,
                    color: fg,
                });
            }
        }
        EntryTarget::ToggleDesktopIcons => push_desktop_clean_icon(cx, cy, gs * 0.86, fg, cmds),
        EntryTarget::RestoreTaskbar => push_dock_bar_icon(cx, cy, gs * 0.88, fg, cmds),
        EntryTarget::CopyText(_)
        | EntryTarget::History(_)
        | EntryTarget::DisableHistory
        | EntryTarget::ClearHistory
        | EntryTarget::EmptyHistory => cmds.push(OverlayDrawCmd::Text {
            text: match target {
                EntryTarget::CopyText(_) => "=",
                EntryTarget::ClearHistory => "×",
                EntryTarget::DisableHistory => "−",
                EntryTarget::EmptyHistory => "+",
                _ => "T",
            }
            .to_owned(),
            x: cx - 12.0 * s,
            y: cy - 12.0 * s,
            w: 24.0 * s,
            h: 24.0 * s,
            color: fg,
            size_px: 15.0 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        }),
        _ => cmds.push(OverlayDrawCmd::Circle {
            cx,
            cy,
            r: 4.0 * gs,
            fill: fg,
        }),
    }
}

fn push_row_badge_glyph(
    entry: &SpotEntry,
    cx: f32,
    cy: f32,
    s: f32,
    alpha: f32,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    if matches!(entry.target, EntryTarget::History(_))
        && (entry.title.starts_with("http://") || entry.title.starts_with("https://"))
    {
        cmds.push(OverlayDrawCmd::Text {
            text: "↗".to_owned(),
            x: cx - 12.0 * s,
            y: cy - 12.0 * s,
            w: 24.0 * s,
            h: 24.0 * s,
            color: [1.0, 1.0, 1.0, alpha],
            size_px: 15.0 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        });
    } else {
        push_cmd_glyph(&entry.target, cx, cy, s, [1.0, 1.0, 1.0, alpha], cmds);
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
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let ry = empty_h + 6.0 + row_idx as f32 * row_h;
    let text_x = 70.;
    let title_col = if active { [1.0, 1.0, 1.0, alpha] } else { fg };
    let sub_col = if active {
        [1.0, 1.0, 1.0, 0.78 * alpha]
    } else {
        sub
    };
    if !has_gpu_icon {
        let bc = entry.badge_color;
        let top = [
            (bc[0] + 0.16).min(1.0),
            (bc[1] + 0.16).min(1.0),
            (bc[2] + 0.16).min(1.0),
            0.96 * alpha,
        ];
        let bot = [
            (bc[0] * 0.78).max(0.0),
            (bc[1] * 0.78).max(0.0),
            (bc[2] * 0.84).max(0.0),
            0.96 * alpha,
        ];
        cmds.push(OverlayDrawCmd::GradientPill {
            x: 24.0 * s,
            y: (ry + 7.0) * s,
            w: 28.0 * s,
            h: 28.0 * s,
            radius: 7.5 * s,
            top,
            bottom: bot,
            border: [1.0, 1.0, 1.0, 0.34 * alpha],
        });
        push_row_badge_glyph(entry, 38.0 * s, (ry + 21.0) * s, s, alpha, cmds);
    }
    cmds.extend([
        OverlayDrawCmd::Text {
            text: entry.title.clone(),
            x: text_x * s,
            y: (ry + 5.0) * s,
            w: (422. - text_x) * s,
            h: 20.0 * s,
            color: title_col,
            size_px: 13.2 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: entry.subtitle.clone(),
            x: text_x * s,
            y: (ry + 23.0) * s,
            w: (422. - text_x) * s,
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

#[cfg(test)]
mod input_tests {
    use super::*;
    #[test]
    fn pasted_lines_keep_words_separate_and_are_bounded() {
        let mut q = String::new();
        let mut caret = 0;
        spot_insert_str(&mut q, &mut caret, "Мой\nфайл");
        assert_eq!(q, "Мой файл");
        spot_insert_str(&mut q, &mut caret, &"ю".repeat(1024));
        assert_eq!(caret, 256);
        assert_eq!(q.chars().count(), 256);
    }
}
