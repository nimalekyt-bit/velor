use i18n::I18nService;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};
use tray_widgets::system_tray_bridge::TrayIconEntry;

pub const POP_W: f32 = 246.0;
pub const COLS: usize = 5;
pub const CELL_PITCH: f32 = 42.0;
pub const TILE_SZ: f32 = 38.0;
pub const ICON_SZ: f32 = 20.0;
pub const GRID_X0: f32 = 20.0;
pub const GRID_Y0: f32 = 46.0;
pub const FOOTER_PAD: f32 = 38.0;

#[must_use]
pub fn tile_origin(idx: usize) -> (f32, f32) {
    let col = (idx % COLS) as f32;
    let row = (idx / COLS) as f32;
    (GRID_X0 + col * CELL_PITCH, GRID_Y0 + row * CELL_PITCH)
}

#[must_use]
pub fn hit_test_tray_tile(lx: f32, ly: f32, count: usize) -> Option<usize> {
    (0..count.min(COLS * 5)).find(|&idx| {
        let (tx, ty) = tile_origin(idx);
        lx >= tx && lx <= tx + TILE_SZ && ly >= ty && ly <= ty + TILE_SZ
    })
}

#[must_use]
pub fn tray_tile_screen_rect(
    bounds: core_types::PhysicalRect,
    idx: usize,
    scale: f32,
    pad: f32,
) -> [i32; 4] {
    let (tx, ty) = tile_origin(idx);
    let l = bounds.left + ((pad + tx) * scale).round() as i32;
    let t = bounds.top + ((pad + ty) * scale).round() as i32;
    let sz = (TILE_SZ * scale).round() as i32;
    [l, t, l + sz, t + sz]
}

#[must_use]
pub fn tray_footer_label(
    entries: &[TrayIconEntry],
    hovered_idx: Option<usize>,
    i18n: &I18nService,
) -> String {
    if entries.is_empty() {
        return i18n.text("tray-empty");
    }
    if let Some(entry) = hovered_idx.and_then(|i| entries.get(i)) {
        if !entry.tooltip.is_empty() {
            return entry.tooltip.clone();
        }
        if !entry.process_name.is_empty() {
            return entry.process_name.clone();
        }
    }
    i18n.text("tray-hover-hint")
}

pub struct TrayChromeParams {
    pub title: String,
    pub count: usize,
    pub footer: String,
    pub has_hover_name: bool,
    pub tile_origins: Vec<(f32, f32)>,
    pub pop_w: f32,
    pub inner_h: f32,
    pub tile_sz: f32,
    pub scale: f32,
    pub alpha: f32,
    pub dark: bool,
    pub fg: [f32; 4],
    pub sub: [f32; 4],
    pub refresh_hovered: bool,
    pub hover_pill: Option<(f32, f32, f32)>,
}

#[allow(clippy::too_many_lines)]
pub fn build_tray_chrome_cmds(p: TrayChromeParams) -> Vec<OverlayDrawCmd> {
    let s = p.scale;
    let tile_fill = if p.dark {
        [1.0, 1.0, 1.0, 0.065 * p.alpha]
    } else {
        [1.0, 1.0, 1.0, 0.42 * p.alpha]
    };
    let tile_border = if p.dark {
        [1.0, 1.0, 1.0, 0.14 * p.alpha]
    } else {
        [0.0, 0.0, 0.0, 0.08 * p.alpha]
    };
    let pill_fill = if p.dark {
        [1.0, 1.0, 1.0, 0.08 * p.alpha]
    } else {
        [0.0, 0.0, 0.0, 0.06 * p.alpha]
    };
    let mut cmds = vec![
        OverlayDrawCmd::Text {
            text: p.title.clone(),
            x: 18.0 * s,
            y: 11.0 * s,
            w: 68.0 * s,
            h: 22.0 * s,
            color: p.fg,
            size_px: 13.0 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::RoundedPill {
            x: 68.0 * s,
            y: 13.0 * s,
            w: 28.0 * s,
            h: 18.0 * s,
            radius: 9.0 * s,
            fill: pill_fill,
            border: tile_border,
        },
        OverlayDrawCmd::Text {
            text: p.count.to_string(),
            x: 68.0 * s,
            y: 13.0 * s,
            w: 28.0 * s,
            h: 18.0 * s,
            color: p.sub,
            size_px: 10.6 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        },
    ];
    push_refresh_button(&p, pill_fill, tile_border, &mut cmds);
    for (tx, ty) in &p.tile_origins {
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: tx * s,
            y: ty * s,
            w: p.tile_sz * s,
            h: p.tile_sz * s,
            radius: 10.5 * s,
            fill: tile_fill,
            border: tile_border,
        });
    }
    if let Some((hx, hy, ha)) = p.hover_pill {
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: hx * s,
            y: hy * s,
            w: p.tile_sz * s,
            h: p.tile_sz * s,
            radius: 10.5 * s,
            fill: [0.22, 0.62, 1.0, 0.24 * ha * p.alpha],
            border: [1.0, 1.0, 1.0, 0.56 * ha * p.alpha],
        });
    }
    let foot_y = p.inner_h - 32.0;
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: 16.0 * s,
            y: foot_y * s,
            w: (p.pop_w - 32.0) * s,
            h: 22.0 * s,
            radius: 8.5 * s,
            fill: pill_fill,
            border: tile_border,
        },
        OverlayDrawCmd::Text {
            text: p.footer,
            x: 24.0 * s,
            y: foot_y * s,
            w: (p.pop_w - 48.0) * s,
            h: 22.0 * s,
            color: if p.has_hover_name { p.fg } else { p.sub },
            size_px: 10.4 * s,
            bold: p.has_hover_name,
            align: OverlayTextAlign::Center,
        },
    ]);
    cmds
}

fn push_refresh_button(
    p: &TrayChromeParams,
    pill_fill: [f32; 4],
    tile_border: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let s = p.scale;
    let (rcx, rcy) = ((p.pop_w - 28.0) * s, 22.0 * s);
    let rcol = if p.refresh_hovered { p.fg } else { p.sub };
    cmds.extend([
        OverlayDrawCmd::Circle {
            cx: rcx,
            cy: rcy,
            r: 12.0 * s,
            fill: if p.refresh_hovered {
                [1.0, 1.0, 1.0, 0.18 * p.alpha]
            } else {
                pill_fill
            },
        },
        OverlayDrawCmd::StrokeCircle {
            cx: rcx,
            cy: rcy,
            r: 12.0 * s,
            width: 1.0 * s,
            color: tile_border,
        },
        OverlayDrawCmd::Arc {
            cx: rcx,
            cy: rcy,
            r: 4.8 * s,
            start_deg: -55.0,
            sweep_deg: 270.0,
            width: 1.45 * s,
            color: rcol,
        },
        OverlayDrawCmd::Line {
            x1: rcx + 1.5 * s,
            y1: rcy - 4.4 * s,
            x2: rcx + 4.4 * s,
            y2: rcy - 3.6 * s,
            width: 1.45 * s,
            color: rcol,
        },
        OverlayDrawCmd::Line {
            x1: rcx + 4.4 * s,
            y1: rcy - 3.6 * s,
            x2: rcx + 3.4 * s,
            y2: rcy - 6.6 * s,
            width: 1.45 * s,
            color: rcol,
        },
    ]);
}
