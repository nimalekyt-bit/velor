use config::schema::{GlowColorMode, GlowEffect};
use config::{ThemeConfig, VelorConfig};
use core_types::{AppItem, DipRect, DockPosition, MaterialKind, WindowState};
use physics::layout::LayoutFrame;
use render_engine::IndicatorDrawItem;

use crate::state::VelorAppState;

pub const GLOW_SWATCHES: [[f32; 3]; 8] = [
    [0.22, 0.83, 1.00], // Cyber Cyan
    [0.66, 0.34, 0.98], // Royal Violet
    [1.00, 0.62, 0.18], // Sunset Gold
    [0.14, 0.89, 0.63], // Emerald Mint
    [1.00, 0.30, 0.56], // Rose Magenta
    [1.00, 0.27, 0.23], // Crimson Red
    [0.92, 0.96, 1.00], // Ice White
    [0.37, 0.49, 1.00], // Electric Indigo
];

#[derive(Debug, Clone, Copy)]
pub struct ResolvedIconGlow {
    pub color1: [f32; 4],
    pub color2: [f32; 4],
    pub mode: f32,
    pub params: [f32; 4],
}

#[must_use]
pub fn effective_glow_mode(cfg: &VelorConfig, theme: &ThemeConfig) -> f32 {
    match cfg.glow_effect {
        GlowEffect::Off => 0.0,
        GlowEffect::SoftBloom => 1.0,
        GlowEffect::LiquidFlow => 2.0,
        GlowEffect::NeonRing => 3.0,
        GlowEffect::AuroraPrism => 4.0,
        GlowEffect::PulseWave => 5.0,
        GlowEffect::Auto => match theme.id.as_str() {
            "liquid_glass_dark" | "liquid_glass_light" | "sunset_amber" | "tahoe_sapphire" => 2.0,
            "aura_glow" | "emerald_aurora" => 4.0,
            "hypr_minimal" | "cyber_neon" => 3.0,
            "rose_quartz" => 5.0,
            "oled_stealth" | "macos_frosted" | "windows_mica_clean" => 1.0,
            _ => match theme.material {
                MaterialKind::LiquidGlass => 2.0,
                MaterialKind::AuraGlow => 4.0,
                MaterialKind::FlatMinimal => 3.0,
                _ => 1.0,
            },
        },
    }
}

#[must_use]
pub fn is_animated_glow(cfg: &VelorConfig, theme: &ThemeConfig) -> bool {
    cfg.glow_idle_flow && cfg.glow_intensity > 0.01 && effective_glow_mode(cfg, theme) >= 1.0
}

fn theme_glow_pair(theme: &ThemeConfig) -> ([f32; 3], [f32; 3]) {
    match theme.id.as_str() {
        "liquid_glass_dark" => ([0.24, 0.78, 1.00], [0.45, 0.56, 1.00]),
        "liquid_glass_light" => ([0.22, 0.62, 1.00], [0.56, 0.76, 1.00]),
        "sunset_amber" => ([1.00, 0.64, 0.22], [1.00, 0.36, 0.32]),
        "emerald_aurora" => ([0.16, 0.92, 0.68], [0.20, 0.80, 1.00]),
        "aura_glow" => ([0.78, 0.42, 1.00], [0.28, 0.80, 1.00]),
        "hypr_minimal" => ([0.38, 0.64, 1.00], [0.64, 0.52, 1.00]),
        "oled_stealth" => ([0.44, 0.74, 0.98], [0.58, 0.68, 0.84]),
        "macos_frosted" => ([0.48, 0.78, 1.00], [0.92, 0.96, 1.00]),
        "windows_mica_clean" => ([0.18, 0.62, 0.98], [0.34, 0.84, 1.00]),
        "tahoe_sapphire" => ([0.16, 0.68, 1.00], [0.68, 0.92, 1.00]),
        "cyber_neon" => ([0.98, 0.24, 0.88], [0.10, 0.94, 1.00]),
        "rose_quartz" => ([1.00, 0.44, 0.70], [1.00, 0.82, 0.88]),
        _ => (
            [
                theme.accent_color[0],
                theme.accent_color[1],
                theme.accent_color[2],
            ],
            [theme.rim_color[0], theme.rim_color[1], theme.rim_color[2]],
        ),
    }
}

fn companion_color(c: [f32; 3]) -> [f32; 3] {
    [
        (c[0] * 0.72 + c[2] * 0.38 + 0.08).clamp(0.0, 1.0),
        (c[1] * 0.78 + c[0] * 0.28 + 0.08).clamp(0.0, 1.0),
        (c[2] * 0.74 + c[1] * 0.36 + 0.08).clamp(0.0, 1.0),
    ]
}

#[must_use]
pub fn resolve_icon_glow(
    cfg: &VelorConfig,
    theme: &ThemeConfig,
    dominant_rgb: Option<[f32; 3]>,
) -> ResolvedIconGlow {
    let mode = effective_glow_mode(cfg, theme);
    if mode < 0.5 || cfg.glow_intensity <= 0.005 {
        return ResolvedIconGlow {
            color1: [0.0; 4],
            color2: [0.0; 4],
            mode: 0.0,
            params: [1.0, 1.0, 0.0, 0.0],
        };
    }
    let (theme_c1, theme_c2) = theme_glow_pair(theme);
    let custom_pure = if cfg.glow_color_mode == GlowColorMode::Custom {
        1.0
    } else {
        0.0
    };
    let (c1, c2) = match cfg.glow_color_mode {
        GlowColorMode::Theme => (theme_c1, theme_c2),
        GlowColorMode::IconAdaptive => {
            if let Some(dom) = dominant_rgb {
                (dom, companion_color(dom))
            } else {
                (theme_c1, theme_c2)
            }
        }
        GlowColorMode::Custom => (
            cfg.glow_custom_color,
            companion_color(cfg.glow_custom_color),
        ),
    };
    ResolvedIconGlow {
        color1: [c1[0], c1[1], c1[2], cfg.glow_intensity.clamp(0.0, 1.5)],
        color2: [
            c2[0],
            c2[1],
            c2[2],
            if cfg.glow_idle_flow { 1.0 } else { 0.0 },
        ],
        mode,
        params: [
            cfg.glow_radius.clamp(0.5, 1.6),
            cfg.glow_speed.clamp(0.2, 2.5),
            custom_pure,
            0.0,
        ],
    }
}

#[must_use]
pub fn compute_dock_hide_motion(
    vis: f32,
    island: DipRect,
    pos: DockPosition,
    scale: f32,
) -> ([f32; 2], f32, f32) {
    let hidden_t = (1.0 - vis).clamp(0.0, 1.0);
    let ease = hidden_t * hidden_t * (3.0 - 2.0 * hidden_t);
    let span = if matches!(pos, DockPosition::Bottom | DockPosition::Top) {
        island.height
    } else {
        island.width
    };
    let overshoot = (vis - 1.0).max(0.0) * 12.0 * scale;
    let dist = ease * (span + 26.0) * scale - overshoot;
    let slide = match pos {
        DockPosition::Bottom => [0.0, dist],
        DockPosition::Top => [0.0, -dist],
        DockPosition::Left => [-dist, 0.0],
        DockPosition::Right => [dist, 0.0],
    };
    let capsule_scale_k = (0.86 + 0.14 * vis).clamp(0.84, 1.03);
    let dim_alpha = vis.clamp(0.0, 1.0).powf(1.25);
    (slide, capsule_scale_k, dim_alpha)
}

#[must_use]
pub fn icon_hide_wave_offset(
    vis: f32,
    idx: usize,
    count: usize,
    pos: DockPosition,
    scale: f32,
) -> [f32; 2] {
    let hidden_t = (1.0 - vis).clamp(0.0, 1.0);
    if hidden_t <= 0.001 || count <= 1 {
        return [0.0, 0.0];
    }
    let center = (count as f32 - 1.0) * 0.5;
    let dist_norm = ((idx as f32 - center).abs() / center.max(1.0)).clamp(0.0, 1.0);
    let wave = dist_norm * hidden_t * 14.0 * scale;
    match pos {
        DockPosition::Bottom => [0.0, wave],
        DockPosition::Top => [0.0, -wave],
        DockPosition::Left => [-wave, 0.0],
        DockPosition::Right => [wave, 0.0],
    }
}

#[must_use]
pub fn build_app_indicator(
    app: &AppItem,
    pos: DockPosition,
    island: DipRect,
    sb: DipRect,
    smooth_axis: f32,
    scale: f32,
    accent: [f32; 4],
) -> IndicatorDrawItem {
    let focused = app.state == WindowState::Focused;
    let len = if focused {
        13.0
    } else if app.window_count > 1 {
        8.5
    } else {
        4.2
    } * scale;
    let thick = 3.2 * scale;
    let rel_axis = (smooth_axis
        - if matches!(pos, DockPosition::Bottom | DockPosition::Top) {
            sb.x
        } else {
            sb.y
        })
        * scale;
    let (rect_pos, rect_size) = match pos {
        DockPosition::Bottom => (
            [
                rel_axis - len * 0.5,
                (island.y + island.height - 9.2 - sb.y) * scale,
            ],
            [len, thick],
        ),
        DockPosition::Top => (
            [rel_axis - len * 0.5, (island.y + 5.0 - sb.y) * scale],
            [len, thick],
        ),
        DockPosition::Left => (
            [(island.x + 5.0 - sb.x) * scale, rel_axis - len * 0.5],
            [thick, len],
        ),
        DockPosition::Right => (
            [
                (island.x + island.width - 8.5 - sb.x) * scale,
                rel_axis - len * 0.5,
            ],
            [thick, len],
        ),
    };
    let color = if focused {
        accent
    } else {
        [0.88, 0.92, 0.98, 0.72]
    };
    IndicatorDrawItem {
        rect_pos,
        rect_size,
        color,
    }
}

fn divider_at(
    slot: usize,
    guard: &VelorAppState,
    frame: &LayoutFrame,
    island: DipRect,
    scale: f32,
) -> Option<IndicatorDrawItem> {
    if slot == 0 || slot >= guard.apps.len() {
        return None;
    }
    let c_prev = guard.icon_x_offsets.get(slot - 1)?.value;
    let c_next = guard.icon_x_offsets.get(slot)?.value;
    let mid = (c_prev + c_next) * 0.5;
    let sb = frame.surface_bounds;
    let (rect_pos, rect_size) = match guard.config.position {
        DockPosition::Bottom | DockPosition::Top => (
            [
                (mid - sb.x) * scale - 0.75 * scale,
                (island.y + (island.height - 26.0) * 0.5 - sb.y) * scale,
            ],
            [1.5 * scale, 26.0 * scale],
        ),
        DockPosition::Left | DockPosition::Right => (
            [
                (island.x + (island.width - 26.0) * 0.5 - sb.x) * scale,
                (mid - sb.y) * scale - 0.75 * scale,
            ],
            [26.0 * scale, 1.5 * scale],
        ),
    };
    Some(IndicatorDrawItem {
        rect_pos,
        rect_size,
        color: [0.85, 0.90, 1.0, 0.24],
    })
}

#[must_use]
pub fn build_dock_dividers(
    guard: &VelorAppState,
    frame: &LayoutFrame,
    island: DipRect,
    scale: f32,
) -> Vec<IndicatorDrawItem> {
    let mut list = Vec::new();
    let tail_idx = guard
        .apps
        .iter()
        .position(|a| matches!(a.id.as_str(), "velor:stack_downloads" | "velor:recycle_bin"));
    let p = guard.pinned_count;
    if p > 0
        && tail_idx.is_none_or(|t| p < t)
        && let Some(d) = divider_at(p, guard, frame, island, scale)
    {
        list.push(d);
    }
    if let Some(ti) = tail_idx
        && ti > 0
        && let Some(d) = divider_at(ti, guard, frame, island, scale)
    {
        list.push(d);
    }
    list
}
