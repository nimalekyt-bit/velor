use i18n::I18nService;
use render_engine::{OverlayDrawCmd as Cmd, OverlayTextAlign as Align};
use tray_widgets::system_tray_bridge::TrayIconEntry;

pub const COLS: usize = 5;
pub const ROWS: usize = 5;
pub const CELL_PITCH: f32 = 44.;
pub const TILE_SZ: f32 = 38.;
pub const ICON_SZ: f32 = 21.;
pub const GRID_Y0: f32 = 48.;
pub const FOOTER_PAD: f32 = 39.;
const GUTTER: f32 = 16.;
const INSET: f32 = (CELL_PITCH - TILE_SZ) * 0.5;
pub const POP_W: f32 = 2. * GUTTER + COLS as f32 * CELL_PITCH;
const REFRESH: [f32; 2] = [POP_W - 30., 25.];

pub fn tile_origin(idx: usize) -> (f32, f32) {
    let x = GUTTER + INSET + (idx % COLS) as f32 * CELL_PITCH;
    let y = GRID_Y0 + INSET + (idx / COLS) as f32 * CELL_PITCH;
    (x, y)
}

pub fn hit_refresh(x: f32, y: f32) -> bool {
    (x - REFRESH[0]).hypot(y - REFRESH[1]) <= 15.
}

pub fn hit_test_tray_tile(x: f32, y: f32, count: usize) -> Option<usize> {
    // Adjacent cells share an edge, so movement between neighbours does not briefly
    // dismiss the footer. Empty positions in the last row never dispatch a click.
    if !(GUTTER..POP_W - GUTTER).contains(&x)
        || !(GRID_Y0..GRID_Y0 + ROWS as f32 * CELL_PITCH).contains(&y)
    {
        return None;
    }
    let idx = ((y - GRID_Y0) / CELL_PITCH) as usize * COLS + ((x - GUTTER) / CELL_PITCH) as usize;
    (idx < count).then_some(idx)
}

pub fn tray_tile_screen_rect(
    bounds: core_types::PhysicalRect,
    idx: usize,
    scale: f32,
    pad: f32,
) -> [i32; 4] {
    let (x, y) = tile_origin(idx);
    let l = bounds.left + ((pad + x) * scale).round() as i32;
    let t = bounds.top + ((pad + y) * scale).round() as i32;
    let side = (TILE_SZ * scale).round() as i32;
    [l, t, l + side, t + side]
}

pub fn tray_footer_label(
    entries: &[TrayIconEntry],
    hover: Option<usize>,
    i18n: &I18nService,
) -> String {
    if entries.is_empty() {
        return i18n.text("tray-empty");
    }
    if let Some(e) = hover.and_then(|i| entries.get(i)) {
        if let Some(line) = e.tooltip.lines().map(str::trim).find(|s| !s.is_empty()) {
            return line.to_owned();
        }
        if !e.process_name.is_empty() {
            return e.process_name.trim_end_matches(".exe").to_owned();
        }
    }
    i18n.text("tray-hover-hint")
}

pub struct TrayChromeParams<'a> {
    pub title: String,
    pub count: usize,
    pub first_row: usize,
    pub footer: String,
    pub has_hover_name: bool,
    pub inner_h: f32,
    pub scale: f32,
    pub alpha: f32,
    pub dark: bool,
    pub accent: [f32; 4],
    pub focus: &'a [f32],
    pub refresh: f32,
    pub turn: f32,
}

impl TrayChromeParams<'_> {
    fn ink(&self, opacity: f32) -> [f32; 4] {
        let mut rgb = if self.dark {
            [0.965, 0.98, 1., 0.]
        } else {
            [0.05, 0.075, 0.116, 0.]
        };
        rgb[3] = opacity * self.alpha;
        rgb
    }
    fn accent(&self, opacity: f32) -> [f32; 4] {
        let [r, g, b, _] = self.accent;
        let lift = |x: f32| if self.dark { x * 0.65 + 0.35 } else { x * 0.76 };
        [lift(r), lift(g), lift(b), opacity * self.alpha]
    }
}

pub fn build_tray_chrome_cmds(p: TrayChromeParams<'_>) -> Vec<Cmd> {
    let s = p.scale;
    let mut cmds = Vec::with_capacity(20);
    cmds.push(Cmd::Text {
        text: p.title.clone(),
        x: 21. * s,
        y: 12. * s,
        w: 108. * s,
        h: 26. * s,
        color: p.ink(0.98),
        size_px: 14. * s,
        bold: true,
        align: Align::Left,
    });
    cmds.push(Cmd::TabularText {
        text: p.count.to_string(),
        x: (POP_W - 104.) * s,
        y: 12. * s,
        w: 43. * s,
        h: 26. * s,
        color: p.ink(0.72),
        size_px: 12. * s,
        bold: false,
        align: Align::Right,
    });
    cmds.push(Cmd::Line {
        x1: (POP_W - 51.) * s,
        y1: 19. * s,
        x2: (POP_W - 51.) * s,
        y2: 31. * s,
        width: s,
        color: p.ink(0.18),
    });
    push_refresh(&p, &mut cmds);
    for (idx, &level) in p.focus.iter().enumerate() {
        if level > 0.008 {
            push_hover(&p, idx, level, &mut cmds);
        }
    }
    let y = p.inner_h - FOOTER_PAD + 3.;
    cmds.push(Cmd::Line {
        x1: 21. * s,
        y1: y * s,
        x2: (POP_W - 21.) * s,
        y2: y * s,
        width: s,
        color: p.ink(0.15),
    });
    cmds.push(Cmd::Text {
        text: p.footer.clone(),
        x: 17. * s,
        y: (y + 4.) * s,
        w: (POP_W - 34.) * s,
        h: 25. * s,
        color: p.ink(if p.has_hover_name { 0.96 } else { 0.74 }),
        size_px: if p.has_hover_name { 12. * s } else { 11. * s },
        bold: p.has_hover_name,
        align: Align::Center,
    });
    let rows = p.count.div_ceil(COLS);
    if rows > ROWS {
        let h = CELL_PITCH * ROWS as f32;
        let step = h / rows as f32;
        cmds.push(Cmd::RoundedPill {
            x: (POP_W - 9.) * s,
            y: (GRID_Y0 + step * p.first_row as f32) * s,
            w: 2.5 * s,
            h: step * ROWS as f32 * s,
            radius: 1.25 * s,
            fill: p.ink(0.35),
            border: [0.; 4],
        });
    }
    cmds
}

fn monogram(name: &str, tip: &str) -> String {
    name.chars()
        .chain(tip.chars())
        .find(|ch| ch.is_alphanumeric())
        .and_then(|ch| ch.to_uppercase().next())
        .unwrap_or('?')
        .to_string()
}

// The notification can arrive before the icon or without readable pixels.
// Keep its original callback and hit target, showing a compact letter instead
// of an invisible button. A subsequent NIF_ICON update replaces it automatically.
pub fn push_missing_icon(cmds: &mut Vec<Cmd>, idx: usize, entry: &TrayIconEntry, a: f32, s: f32) {
    let (x, y) = tile_origin(idx);
    let x = (x + (TILE_SZ - ICON_SZ) * 0.5) * s;
    let y = (y + (TILE_SZ - ICON_SZ) * 0.5) * s;
    let w = ICON_SZ * s;
    cmds.push(Cmd::GradientPill {
        x,
        y,
        w,
        h: w,
        radius: 6. * s,
        top: [0.27, 0.56, 0.84, a],
        bottom: [0.10, 0.24, 0.53, a],
        border: [0.78, 0.91, 1., 0.64 * a],
    });
    cmds.push(Cmd::Text {
        text: monogram(&entry.process_name, &entry.tooltip),
        x,
        y,
        w,
        h: w,
        color: [1., 1., 1., a],
        size_px: 12. * s,
        bold: true,
        align: Align::Center,
    });
}

fn push_hover(p: &TrayChromeParams<'_>, idx: usize, level: f32, cmds: &mut Vec<Cmd>) {
    let s = p.scale;
    let (x, y) = tile_origin(idx);
    // The overlay pass is after the icon pass. Keep the centre nearly clear,
    // with most of the contrast along the edge and the short accent below.
    let amount = if p.dark { 0.084 } else { 0.06 };
    cmds.push(Cmd::GradientPill {
        x: x * s,
        y: y * s,
        w: TILE_SZ * s,
        h: TILE_SZ * s,
        radius: 12. * s,
        top: p.ink(amount * level),
        bottom: p.accent(0.04 * level),
        border: p.ink(0.19 * level),
    });
    let cx = x + TILE_SZ * 0.5;
    let w = 5. + 6. * level;
    cmds.push(Cmd::RoundedPill {
        x: (cx - w * 0.5) * s,
        y: (y + TILE_SZ - 3.5) * s,
        w: w * s,
        h: 1.65 * s,
        radius: 0.825 * s,
        fill: p.accent(level * 0.92),
        border: [0.; 4],
    });
}

fn push_refresh(p: &TrayChromeParams<'_>, cmds: &mut Vec<Cmd>) {
    let s = p.scale;
    let [cx, cy] = REFRESH;
    let phase = 180. * p.turn;
    let level = p.refresh;
    if level > 0.005 {
        cmds.push(Cmd::Circle {
            cx: cx * s,
            cy: cy * s,
            r: 14. * s,
            fill: p.ink(0.09 * level),
        });
    }
    let color = p.ink(0.77 + 0.23 * level);
    let radius = 6.3 + 0.36 * level;
    // The arrowheads use the arc's own endpoint and tangent, also while spinning.
    for end in [phase - 17., phase + 163.] {
        let (sin, cos) = end.to_radians().sin_cos();
        let x = cx + radius * cos;
        let y = cy + radius * sin;
        cmds.push(Cmd::Arc {
            cx: cx * s,
            cy: cy * s,
            r: radius * s,
            start_deg: end - 127.,
            sweep_deg: 127.,
            width: 1.55 * s,
            color,
        });
        for side in [-1., 1.] {
            cmds.push(Cmd::Line {
                x1: x * s,
                y1: y * s,
                x2: (x + 2.55 * sin + side * 2.65 * cos) * s,
                y2: (y - 2.55 * cos + side * 2.65 * sin) * s,
                width: 1.55 * s,
                color,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn placeholders_use_unicode_and_never_disappear() {
        assert_eq!(monogram(" ", " — яндекс"), "Я");
        assert_eq!(monogram("discord", "messages"), "D");
        assert_eq!(monogram("", ""), "?");
    }
    #[test]
    fn geometry_tracks_physical_pixels_on_a_left_hand_monitor() {
        let b = core_types::PhysicalRect {
            left: -1594,
            top: -104,
            right: -1000,
            bottom: 400,
        };
        for scale in [1., 1.25, 1.5, 2.] {
            for idx in 0..COLS * ROWS {
                let [l, t, r, bottom] = tray_tile_screen_rect(b, idx, scale, 24.);
                let x = ((l + r) / 2 - b.left) as f32 / scale - 24.;
                let y = ((t + bottom) / 2 - b.top) as f32 / scale - 24.;
                assert_eq!(hit_test_tray_tile(x, y, 25), Some(idx));
                assert!(!hit_refresh(x, y));
            }
        }
    }
    #[test]
    fn no_clicks_outside_entries_or_on_refresh() {
        assert!(hit_refresh(REFRESH[0], REFRESH[1]));
        assert_eq!(hit_test_tray_tile(REFRESH[0], REFRESH[1], 25), None);
        assert_eq!(hit_test_tray_tile(GUTTER, GRID_Y0, 0), None);
        assert_eq!(hit_test_tray_tile(GUTTER + CELL_PITCH, GRID_Y0, 1), None);
        assert_eq!(
            hit_test_tray_tile(GUTTER, GRID_Y0 + ROWS as f32 * CELL_PITCH, 60),
            None
        );
    }
    #[test]
    fn no_permanent_icon_frames_or_footer_pill() {
        let mut levels = [0.; 25];
        for hovered in [false, true] {
            levels[2] = f32::from(hovered);
            let cmds = build_tray_chrome_cmds(TrayChromeParams {
                title: String::from("Tray"),
                count: 16,
                first_row: 0,
                footer: String::new(),
                has_hover_name: hovered,
                inner_h: 254.,
                scale: 1.,
                alpha: 1.,
                dark: true,
                accent: [1.; 4],
                focus: &levels,
                refresh: 0.,
                turn: 0.,
            });
            let tiles = cmds
                .iter()
                .filter(|c| matches!(c, Cmd::GradientPill { .. }))
                .count();
            assert_eq!(tiles, usize::from(hovered));
            assert_eq!(
                cmds.iter().filter(|c| matches!(c, Cmd::Arc { .. })).count(),
                2
            );
        }
    }
}
