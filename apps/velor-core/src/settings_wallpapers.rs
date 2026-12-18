use i18n::I18nService;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};
use std::path::Path;
use win_platform::wallpaper::{
    WALLPAPER_PRESETS, WallpaperPresetInfo, apply_wallpaper_path, generate_and_apply_preset,
    pick_custom_wallpaper_file, query_current_wallpaper,
};

use crate::settings_controls::{
    CONTENT_W, CONTENT_X, ControlAction, ControlRegion, ThemePalette, push_half_action_button,
    push_heading,
};
use crate::state::VelorAppState;

pub fn build_wallpapers_tab(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    push_heading(i18n.text("settings-tab-wallpapers"), 22.0, p, cmds);
    cmds.push(OverlayDrawCmd::Text {
        text: i18n.text("wallpaper-section-desc"),
        x: CONTENT_X * s,
        y: 50.0 * s,
        w: CONTENT_W * s,
        h: 20.0 * s,
        color: p.sub,
        size_px: 12.2 * s,
        bold: false,
        align: OverlayTextAlign::Left,
    });

    for (i, preset) in WALLPAPER_PRESETS.iter().enumerate() {
        let col = (i % 2) as f32;
        let row = (i / 2) as f32;
        let (x, y, w, h) = (CONTENT_X + col * 270.0, 82.0 + row * 116.0, 258.0, 102.0);
        let active = guard.config.active_wallpaper.as_deref() == Some(preset.id);
        push_wallpaper_card(x, y, w, h, preset, active, i18n, p, cmds);
        hits.push(ControlRegion {
            x,
            y,
            w,
            h,
            action: ControlAction::SelectWallpaper(preset.id.to_owned()),
        });
    }

    push_half_action_button(
        i18n.text("wallpaper-pick-custom"),
        CONTENT_X,
        444.0,
        258.0,
        ControlAction::PickCustomWallpaper,
        p,
        cmds,
        hits,
    );
    push_half_action_button(
        i18n.text("wallpaper-restore"),
        CONTENT_X + 270.0,
        444.0,
        258.0,
        ControlAction::RestoreOriginalWallpaper,
        p,
        cmds,
        hits,
    );
}

#[allow(clippy::too_many_arguments)]
fn push_wallpaper_card(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    preset: &WallpaperPresetInfo,
    active: bool,
    i18n: &I18nService,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let s = p.s;
    let border = if active {
        [p.accent[0], p.accent[1], p.accent[2], 0.92 * p.alpha]
    } else {
        [1.0, 1.0, 1.0, 0.14 * p.alpha]
    };
    let fill = [1.0, 1.0, 1.0, if active { 0.14 } else { 0.055 } * p.alpha];
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: x * s,
        y: y * s,
        w: w * s,
        h: h * s,
        radius: 13.0 * s,
        fill,
        border,
    });
    push_wallpaper_thumb(x + 10.0, y + 12.0, preset, p, cmds);
    cmds.push(OverlayDrawCmd::Text {
        text: i18n.text(preset.locale_key),
        x: (x + 128.0) * s,
        y: (y + 24.0) * s,
        w: (w - 138.0) * s,
        h: 36.0 * s,
        color: p.fg,
        size_px: 13.0 * s,
        bold: active,
        align: OverlayTextAlign::Left,
    });
    if active {
        cmds.push(OverlayDrawCmd::Text {
            text: i18n.text("wallpaper-applied"),
            x: (x + 128.0) * s,
            y: (y + 60.0) * s,
            w: (w - 138.0) * s,
            h: 20.0 * s,
            color: p.accent,
            size_px: 11.5 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        });
    }
}

fn push_wallpaper_thumb(
    px: f32,
    py: f32,
    preset: &WallpaperPresetInfo,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let s = p.s;
    let top = [
        preset.top_rgb[0],
        preset.top_rgb[1],
        preset.top_rgb[2],
        p.alpha,
    ];
    let bot = [
        preset.bot_rgb[0],
        preset.bot_rgb[1],
        preset.bot_rgb[2],
        p.alpha,
    ];
    let acc = [
        preset.accent_rgb[0],
        preset.accent_rgb[1],
        preset.accent_rgb[2],
        0.72 * p.alpha,
    ];
    cmds.extend([
        OverlayDrawCmd::GradientPill {
            x: px * s,
            y: py * s,
            w: 108.0 * s,
            h: 78.0 * s,
            radius: 9.0 * s,
            top,
            bottom: bot,
            border: [1.0, 1.0, 1.0, 0.24 * p.alpha],
        },
        OverlayDrawCmd::Arc {
            cx: (px + 42.0) * s,
            cy: (py + 58.0) * s,
            r: 34.0 * s,
            start_deg: -165.0,
            sweep_deg: 130.0,
            width: 3.4 * s,
            color: acc,
        },
        OverlayDrawCmd::Arc {
            cx: (px + 56.0) * s,
            cy: (py + 72.0) * s,
            r: 38.0 * s,
            start_deg: -160.0,
            sweep_deg: 118.0,
            width: 2.8 * s,
            color: [
                preset.bot_rgb[0],
                preset.bot_rgb[1],
                preset.bot_rgb[2],
                0.78 * p.alpha,
            ],
        },
        OverlayDrawCmd::Circle {
            cx: (px + 78.0) * s,
            cy: (py + 22.0) * s,
            r: 10.0 * s,
            fill: [
                preset.mid_rgb[0],
                preset.mid_rgb[1],
                preset.mid_rgb[2],
                0.60 * p.alpha,
            ],
        },
    ]);
}

pub fn apply_wallpaper_preset(id: &str, guard: &mut VelorAppState) {
    if guard.config.original_wallpaper.is_none() {
        guard.config.original_wallpaper = query_current_wallpaper();
    }
    let primary = guard
        .monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| guard.monitors.first());
    let (w, h) = primary.map_or((1920, 1080), |m| {
        (
            m.bounds.width().max(1280) as u32,
            m.bounds.height().max(720) as u32,
        )
    });
    let cache_dir = config::VelorPaths::discover().data_dir.join("wallpapers");
    if let Err(err) = generate_and_apply_preset(id, &cache_dir, w, h) {
        tracing::warn!(%err, %id, "failed to apply macOS wallpaper preset");
        return;
    }
    guard.config.active_wallpaper = Some(id.to_owned());
    guard.config_dirty = true;
    guard.backdrop_refresh_requested = true;
}

pub fn pick_and_apply_custom_wallpaper(guard: &mut VelorAppState) {
    let Some(path) = pick_custom_wallpaper_file() else {
        return;
    };
    if guard.config.original_wallpaper.is_none() {
        guard.config.original_wallpaper = query_current_wallpaper();
    }
    if let Err(err) = apply_wallpaper_path(&path) {
        tracing::warn!(%err, "failed to apply custom wallpaper");
        return;
    }
    guard.config.active_wallpaper = Some("custom".to_owned());
    guard.config_dirty = true;
    guard.backdrop_refresh_requested = true;
}

pub fn restore_original_wallpaper(guard: &mut VelorAppState) {
    let Some(ref orig) = guard.config.original_wallpaper else {
        return;
    };
    let path = Path::new(orig);
    if !path.exists() {
        return;
    }
    if let Err(err) = apply_wallpaper_path(path) {
        tracing::warn!(%err, "failed to restore original wallpaper");
        return;
    }
    guard.config.active_wallpaper = None;
    guard.config_dirty = true;
    guard.backdrop_refresh_requested = true;
}
