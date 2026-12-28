use i18n::I18nService;
use render_engine::icon_atlas::IconGpuCache;
use render_engine::materials::IconDrawItem;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};
use std::path::Path;
use win_platform::image_decode::decode_image_scaled_rgba;
use win_platform::wallpaper::{
    WALLPAPER_PRESETS, WallpaperPresetInfo, apply_wallpaper_path, generate_and_apply_preset,
    pick_custom_wallpaper_file, query_current_wallpaper, resolve_bundled_wallpaper,
};

use crate::frame_render::RenderContext;
use crate::glass_panel::FLOATING_SHADOW_PAD;
use crate::settings_controls::{
    CONTENT_X, ControlAction, ControlRegion, ThemePalette, push_group_toggle, push_grouped_card,
    push_half_action_button, push_heading,
};
use crate::state::VelorAppState;

const WP_CARD_W: f32 = 192.0;
const WP_THUMB_H: f32 = 104.0;
const WP_GRID_Y0: f32 = 248.0;
const WP_COL_PITCH: f32 = 207.0;
const WP_ROW_PITCH: f32 = 136.0;

pub fn collect_wallpaper_icons<'a>(
    cache: &'a mut IconGpuCache,
    scale: f32,
    alpha: f32,
    scroll_y: f32,
    rctx: &RenderContext,
) -> Vec<IconDrawItem<'a>> {
    let pw = (WP_CARD_W * scale).round().max(192.0) as u32;
    let ph = (WP_THUMB_H * scale).round().max(104.0) as u32;
    for preset in WALLPAPER_PRESETS {
        if cache.get(preset.id).is_none()
            && let Some(path) = resolve_bundled_wallpaper(preset.id)
            && let Some(mut rgba) = decode_image_scaled_rgba(&path, pw, ph)
        {
            win_platform::image_decode::apply_rounded_rect_mask(&mut rgba, pw, ph, 10.0 * scale);
            let _ = cache.get_or_upload(&rctx.gpu.device, preset.id, pw, ph, &rgba);
        }
    }
    let pad_px = FLOATING_SHADOW_PAD * scale;
    WALLPAPER_PRESETS
        .iter()
        .enumerate()
        .filter_map(|(i, preset)| {
            let srv = cache.get(preset.id)?;
            let col = (i % 3) as f32;
            let row = (i / 3) as f32;
            let x = CONTENT_X + col * WP_COL_PITCH;
            let y = WP_GRID_Y0 + row * WP_ROW_PITCH - scroll_y;
            if y + WP_THUMB_H < 52.0 || y > 600.0 {
                return None;
            }
            Some(IconDrawItem::plain(
                [pad_px + x * scale, pad_px + y * scale],
                [WP_CARD_W * scale, WP_THUMB_H * scale],
                0.0,
                alpha,
                srv,
            ))
        })
        .collect()
}

pub fn build_wallpapers_tab(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    push_heading(i18n.text("settings-tab-wallpapers"), 12.0, p, cmds);
    push_live_bg_controls(p, i18n, guard, cmds, hits);
    for (i, preset) in WALLPAPER_PRESETS.iter().enumerate() {
        let col = (i % 3) as f32;
        let row = (i / 3) as f32;
        let (x, y) = (
            CONTENT_X + col * WP_COL_PITCH,
            WP_GRID_Y0 + row * WP_ROW_PITCH,
        );
        let active = guard.config.active_wallpaper.as_deref() == Some(preset.id);
        push_wallpaper_card(x, y, preset, active, i18n, p, cmds);
        hits.push(ControlRegion {
            x,
            y,
            w: WP_CARD_W,
            h: WP_THUMB_H + 22.0,
            action: ControlAction::SelectWallpaper(preset.id.to_owned()),
        });
    }
    push_half_action_button(
        i18n.text("wallpaper-pick-custom"),
        CONTENT_X,
        532.0,
        296.0,
        ControlAction::PickCustomWallpaper,
        p,
        cmds,
        hits,
    );
    push_half_action_button(
        i18n.text("wallpaper-restore"),
        CONTENT_X + 310.0,
        532.0,
        296.0,
        ControlAction::RestoreOriginalWallpaper,
        p,
        cmds,
        hits,
    );
}

fn push_live_bg_controls(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    crate::settings_controls::push_section_label(i18n.text("live-bg-heading"), 62.0, p, cmds);
    crate::settings_previews::push_desc_text(i18n.text("live-bg-desc"), 81.0, p, cmds);
    crate::settings_previews::push_live_bg_cards(
        104.0,
        guard.config.live_wallpaper_mode,
        i18n,
        p,
        cmds,
        hits,
    );
    push_grouped_card(176.0, 42.0, p, cmds);
    push_group_toggle(
        i18n.text("live-bg-audio"),
        guard.config.live_wallpaper_audio,
        176.0,
        42.0,
        ControlAction::ToggleLiveWallpaperAudio,
        p,
        cmds,
        hits,
    );
    crate::settings_previews::push_desc_text(i18n.text("wallpaper-section-desc"), 226.0, p, cmds);
}

fn push_wallpaper_card(
    x: f32,
    y: f32,
    preset: &WallpaperPresetInfo,
    active: bool,
    i18n: &I18nService,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let s = p.s;
    let ring = if active {
        [p.accent[0], p.accent[1], p.accent[2], p.alpha]
    } else {
        [1.0, 1.0, 1.0, 0.16 * p.alpha]
    };
    if resolve_bundled_wallpaper(preset.id).is_none() {
        cmds.push(OverlayDrawCmd::GradientPill {
            x: x * s,
            y: y * s,
            w: WP_CARD_W * s,
            h: WP_THUMB_H * s,
            radius: 10.0 * s,
            top: [
                preset.top_rgb[0],
                preset.top_rgb[1],
                preset.top_rgb[2],
                p.alpha,
            ],
            bottom: [
                preset.bot_rgb[0],
                preset.bot_rgb[1],
                preset.bot_rgb[2],
                p.alpha,
            ],
            border: ring,
        });
    } else {
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: x * s,
            y: y * s,
            w: WP_CARD_W * s,
            h: WP_THUMB_H * s,
            radius: 8.0 * s,
            fill: [0.0; 4],
            border: ring,
        });
    }
    if active {
        cmds.extend([
            OverlayDrawCmd::RoundedPill {
                x: (x + 6.0) * s,
                y: (y + 6.0) * s,
                w: 58.0 * s,
                h: 18.0 * s,
                radius: 5.0 * s,
                fill: [0.06, 0.08, 0.12, 0.72 * p.alpha],
                border: [p.accent[0], p.accent[1], p.accent[2], 0.85 * p.alpha],
            },
            OverlayDrawCmd::Text {
                text: i18n.text("wallpaper-applied"),
                x: (x + 6.0) * s,
                y: (y + 6.0) * s,
                w: 58.0 * s,
                h: 18.0 * s,
                color: [1.0, 1.0, 1.0, p.alpha],
                size_px: 10.2 * s,
                bold: true,
                align: OverlayTextAlign::Center,
            },
        ]);
    }
    cmds.push(OverlayDrawCmd::Text {
        text: i18n.text(preset.locale_key),
        x: x * s,
        y: (y + WP_THUMB_H + 4.0) * s,
        w: WP_CARD_W * s,
        h: 20.0 * s,
        color: if active { p.fg } else { p.sub },
        size_px: 11.6 * s,
        bold: active,
        align: OverlayTextAlign::Center,
    });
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
