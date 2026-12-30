use config::ThemeConfig;
use config::schema::{
    AnimationPreset, GlowColorMode, GlowEffect, IndicatorStyle, LiveWallpaperMode,
};

use crate::ipc_handler::load_active_theme;
use crate::state::VelorAppState;

pub struct VibePreset {
    pub id: &'static str,
    pub label_key: &'static str,
    pub theme_id: &'static str,
    pub live_bg: LiveWallpaperMode,
    pub anim: AnimationPreset,
    pub indicator: IndicatorStyle,
    pub glow_effect: GlowEffect,
    pub glow_color_mode: GlowColorMode,
    pub glow_intensity: f32,
    pub ripple: bool,
    pub top_rgb: [f32; 3],
    pub bot_rgb: [f32; 3],
}

pub const VIBE_PRESETS: &[VibePreset] = &[
    VibePreset {
        id: "tahoe_liquid",
        label_key: "vibe-tahoe",
        theme_id: "tahoe_sapphire",
        live_bg: LiveWallpaperMode::LiquidMesh,
        anim: AnimationPreset::MacOs,
        indicator: IndicatorStyle::Pill,
        glow_effect: GlowEffect::LiquidFlow,
        glow_color_mode: GlowColorMode::Theme,
        glow_intensity: 0.9,
        ripple: true,
        top_rgb: [0.12, 0.42, 0.88],
        bot_rgb: [0.06, 0.14, 0.34],
    },
    VibePreset {
        id: "cyber_glass",
        label_key: "vibe-cyber",
        theme_id: "cyber_neon",
        live_bg: LiveWallpaperMode::AuroraWave,
        anim: AnimationPreset::Jelly,
        indicator: IndicatorStyle::GlowBar,
        glow_effect: GlowEffect::NeonRing,
        glow_color_mode: GlowColorMode::Theme,
        glow_intensity: 1.15,
        ripple: true,
        top_rgb: [0.84, 0.18, 0.72],
        bot_rgb: [0.08, 0.62, 0.88],
    },
    VibePreset {
        id: "cozy_rain",
        label_key: "vibe-rain",
        theme_id: "sunset_amber",
        live_bg: LiveWallpaperMode::GlassRain,
        anim: AnimationPreset::Airy,
        indicator: IndicatorStyle::Line,
        glow_effect: GlowEffect::SoftBloom,
        glow_color_mode: GlowColorMode::IconAdaptive,
        glow_intensity: 0.8,
        ripple: true,
        top_rgb: [0.88, 0.48, 0.24],
        bot_rgb: [0.18, 0.14, 0.26],
    },
    VibePreset {
        id: "studio_pure",
        label_key: "vibe-studio",
        theme_id: "oled_stealth",
        live_bg: LiveWallpaperMode::StarParallax,
        anim: AnimationPreset::Magnetic,
        indicator: IndicatorStyle::Dot,
        glow_effect: GlowEffect::PulseWave,
        glow_color_mode: GlowColorMode::Theme,
        glow_intensity: 0.55,
        ripple: true,
        top_rgb: [0.12, 0.14, 0.20],
        bot_rgb: [0.04, 0.05, 0.09],
    },
    VibePreset {
        id: "sakura_twilight",
        label_key: "vibe-sakura",
        theme_id: "rose_quartz",
        live_bg: LiveWallpaperMode::SakuraBloom,
        anim: AnimationPreset::Airy,
        indicator: IndicatorStyle::Pill,
        glow_effect: GlowEffect::SoftBloom,
        glow_color_mode: GlowColorMode::Theme,
        glow_intensity: 0.9,
        ripple: true,
        top_rgb: [0.94, 0.50, 0.68],
        bot_rgb: [0.24, 0.09, 0.20],
    },
    VibePreset {
        id: "winter_holiday",
        label_key: "vibe-winter",
        theme_id: "tahoe_sapphire",
        live_bg: LiveWallpaperMode::WinterGlow,
        anim: AnimationPreset::Airy,
        indicator: IndicatorStyle::GlowBar,
        glow_effect: GlowEffect::SoftBloom,
        glow_color_mode: GlowColorMode::Theme,
        glow_intensity: 0.95,
        ripple: true,
        top_rgb: [0.24, 0.48, 0.84],
        bot_rgb: [0.05, 0.11, 0.24],
    },
];

pub fn apply_vibe(id: &str, guard: &mut VelorAppState, theme: &mut ThemeConfig) {
    let Some(v) = VIBE_PRESETS.iter().find(|p| p.id == id) else {
        return;
    };
    guard.config.active_theme = v.theme_id.to_owned();
    guard.config.live_wallpaper_mode = v.live_bg;
    guard.config.animation_preset = v.anim;
    guard.config.indicator_style = v.indicator;
    guard.config.glow_effect = v.glow_effect;
    guard.config.glow_color_mode = v.glow_color_mode;
    guard.config.glow_intensity = v.glow_intensity;
    guard.config.click_ripple_enabled = v.ripple;
    guard.icon_cache_dirty = true;
    *theme = load_active_theme(&guard.config, guard.safe_mode);
    guard.backdrop_refresh_requested = true;
    guard.config_dirty = true;
}

pub fn push_vibe_strip(
    y: f32,
    p: crate::settings_controls::ThemePalette<'_>,
    i18n: &i18n::I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<render_engine::OverlayDrawCmd>,
    hits: &mut Vec<crate::settings_controls::ControlRegion>,
) {
    use crate::settings_controls::{CONTENT_W, CONTENT_X, ControlAction, ControlRegion};
    use render_engine::{OverlayDrawCmd, OverlayTextAlign};

    let s = p.s;
    let gap = 10.0;
    let count = VIBE_PRESETS.len() as f32;
    let w = (CONTENT_W - gap * (count - 1.0)) / count;
    for (i, v) in VIBE_PRESETS.iter().enumerate() {
        let x = CONTENT_X + i as f32 * (w + gap);
        let active = guard.config.active_theme == v.theme_id
            && guard.config.live_wallpaper_mode == v.live_bg;
        let border = if active {
            [1.0, 1.0, 1.0, 0.90 * p.alpha]
        } else {
            [1.0, 1.0, 1.0, 0.22 * p.alpha]
        };
        cmds.extend([
            OverlayDrawCmd::GradientPill {
                x: x * s,
                y: y * s,
                w: w * s,
                h: 36.0 * s,
                radius: 10.0 * s,
                top: [v.top_rgb[0], v.top_rgb[1], v.top_rgb[2], 0.92 * p.alpha],
                bottom: [v.bot_rgb[0], v.bot_rgb[1], v.bot_rgb[2], 0.92 * p.alpha],
                border,
            },
            OverlayDrawCmd::Text {
                text: i18n.text(v.label_key),
                x: x * s,
                y: y * s,
                w: w * s,
                h: 36.0 * s,
                color: [1.0, 1.0, 1.0, 0.98 * p.alpha],
                size_px: 11.4 * s,
                bold: true,
                align: OverlayTextAlign::Center,
            },
        ]);
        hits.push(ControlRegion {
            x,
            y,
            w,
            h: 36.0,
            action: ControlAction::ApplyVibe(v.id.to_owned()),
        });
    }
}
