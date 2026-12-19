use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::macos_icons::{
    push_cc_icon, push_desktop_clean_icon, push_dock_bar_icon, push_gear_icon, push_sparkle_icon,
    push_terminal_icon,
};
use crate::spotlight_catalog::{EntryTarget, SpotEntry};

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
        EntryTarget::VelorSettings => push_gear_icon(cx, cy, gs, fg, cmds),
        EntryTarget::ControlCenter => push_cc_icon(cx, cy, gs * 0.92, fg, cmds),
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
        EntryTarget::CopyText(_) => cmds.push(OverlayDrawCmd::Text {
            text: "=".to_owned(),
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
        push_cmd_glyph(
            &entry.target,
            38.0 * s,
            (ry + 21.0) * s,
            s,
            [1.0, 1.0, 1.0, alpha],
            cmds,
        );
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
