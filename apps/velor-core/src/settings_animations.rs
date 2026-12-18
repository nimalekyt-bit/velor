use config::schema::{AnimationPreset, GlowColorMode, GlowEffect};
use i18n::I18nService;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::glow_style::GLOW_SWATCHES;
use crate::settings_controls::{
    CONTENT_W, CONTENT_X, ControlAction, ControlRegion, ThemePalette, push_group_toggle,
    push_grouped_card, push_heading, push_row_divider, push_segmented, push_slider,
};
use crate::state::VelorAppState;

pub fn build_animations_tab(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    push_heading(i18n.text("settings-tab-animations"), 12.0, p, cmds);
    let presets = [
        ("Airy".to_owned(), AnimationPreset::Airy),
        ("macOS".to_owned(), AnimationPreset::MacOs),
        ("Snappy".to_owned(), AnimationPreset::Snappy),
        ("Reduce".to_owned(), AnimationPreset::ReduceMotion),
    ];
    push_segmented(
        64.0,
        &presets,
        |pr| guard.config.animation_preset == *pr,
        ControlAction::SetPreset,
        p,
        cmds,
        hits,
    );

    cmds.push(OverlayDrawCmd::Text {
        text: i18n.text("settings-glow-effect"),
        x: CONTENT_X * s,
        y: 108.0 * s,
        w: CONTENT_W * s,
        h: 18.0 * s,
        color: p.sub,
        size_px: 11.8 * s,
        bold: true,
        align: OverlayTextAlign::Left,
    });
    let effects = [
        (i18n.text("glow-auto"), GlowEffect::Auto),
        (i18n.text("glow-bloom"), GlowEffect::SoftBloom),
        (i18n.text("glow-flow"), GlowEffect::LiquidFlow),
        (i18n.text("glow-neon"), GlowEffect::NeonRing),
        (i18n.text("glow-prism"), GlowEffect::AuroraPrism),
        (i18n.text("glow-off"), GlowEffect::Off),
    ];
    push_segmented(
        130.0,
        &effects,
        |eff| guard.config.glow_effect == *eff,
        ControlAction::SetGlowEffect,
        p,
        cmds,
        hits,
    );

    build_glow_color_card(p, i18n, guard, cmds, hits);
    build_glow_intensity_card(p, i18n, guard, cmds, hits);

    push_grouped_card(402.0, 44.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-screenshot-friendly"),
        guard.config.screenshot_friendly,
        402.0,
        44.0,
        ControlAction::ToggleScreenshotFriendly,
        p,
        cmds,
        hits,
    );
}

fn build_glow_color_card(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    push_grouped_card(176.0, 98.0, p, cmds);
    cmds.push(OverlayDrawCmd::Text {
        text: i18n.text("settings-glow-color"),
        x: (CONTENT_X + 14.0) * s,
        y: 188.0 * s,
        w: 150.0 * s,
        h: 22.0 * s,
        color: p.fg,
        size_px: 12.6 * s,
        bold: true,
        align: OverlayTextAlign::Left,
    });
    push_glow_mode_chips(p, i18n, guard, cmds, hits);
    push_glow_swatches(p, guard, cmds, hits);
}

fn push_glow_mode_chips(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    let modes = [
        (i18n.text("glow-color-theme"), GlowColorMode::Theme),
        (i18n.text("glow-color-icon"), GlowColorMode::IconAdaptive),
        (i18n.text("glow-color-custom"), GlowColorMode::Custom),
    ];
    let seg_x = CONTENT_X + 174.0;
    let seg_w = CONTENT_W - 188.0;
    let cell_w = seg_w / modes.len() as f32;
    let (bg, bg_b, act_bg, act_b) = if p.dark {
        (
            [1.0, 1.0, 1.0, 0.06 * p.alpha],
            [1.0, 1.0, 1.0, 0.09 * p.alpha],
            [1.0, 1.0, 1.0, 0.16 * p.alpha],
            [1.0, 1.0, 1.0, 0.12 * p.alpha],
        )
    } else {
        (
            [0.0, 0.0, 0.0, 0.055 * p.alpha],
            [0.0, 0.0, 0.0, 0.07 * p.alpha],
            [1.0, 1.0, 1.0, 0.96 * p.alpha],
            [0.0, 0.0, 0.0, 0.10 * p.alpha],
        )
    };
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: seg_x * s,
        y: 183.0 * s,
        w: seg_w * s,
        h: 32.0 * s,
        radius: 8.5 * s,
        fill: bg,
        border: bg_b,
    });
    for (idx, (label, mode)) in modes.iter().enumerate() {
        let cx = seg_x + idx as f32 * cell_w;
        let active = guard.config.glow_color_mode == *mode;
        if active {
            cmds.push(OverlayDrawCmd::RoundedPill {
                x: (cx + 2.5) * s,
                y: 185.5 * s,
                w: (cell_w - 5.0) * s,
                h: 27.0 * s,
                radius: 6.5 * s,
                fill: act_bg,
                border: act_b,
            });
        }
        cmds.push(OverlayDrawCmd::Text {
            text: label.clone(),
            x: cx * s,
            y: 183.0 * s,
            w: cell_w * s,
            h: 32.0 * s,
            color: p.fg,
            size_px: 11.4 * s,
            bold: active,
            align: OverlayTextAlign::Center,
        });
        hits.push(ControlRegion {
            x: cx,
            y: 183.0,
            w: cell_w,
            h: 32.0,
            action: ControlAction::SetGlowColorMode(*mode),
        });
    }
}

fn push_glow_swatches(
    p: ThemePalette<'_>,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    let swatch_y = 244.0;
    let step = (CONTENT_W - 56.0) / (GLOW_SWATCHES.len() - 1) as f32;
    let ring_col = if p.dark {
        [1.0, 1.0, 1.0, 0.96 * p.alpha]
    } else {
        [0.08, 0.12, 0.22, 0.92 * p.alpha]
    };
    for (idx, &rgb) in GLOW_SWATCHES.iter().enumerate() {
        let cx = CONTENT_X + 28.0 + idx as f32 * step;
        let selected = guard.config.glow_color_mode == GlowColorMode::Custom
            && (guard.config.glow_custom_color[0] - rgb[0]).abs() < 0.03
            && (guard.config.glow_custom_color[1] - rgb[1]).abs() < 0.03
            && (guard.config.glow_custom_color[2] - rgb[2]).abs() < 0.03;
        cmds.extend([
            OverlayDrawCmd::Circle {
                cx: cx * s,
                cy: swatch_y * s,
                r: 15.5 * s,
                fill: [
                    rgb[0],
                    rgb[1],
                    rgb[2],
                    if selected { 0.36 } else { 0.18 } * p.alpha,
                ],
            },
            OverlayDrawCmd::Circle {
                cx: cx * s,
                cy: swatch_y * s,
                r: 10.5 * s,
                fill: [rgb[0], rgb[1], rgb[2], p.alpha],
            },
        ]);
        if selected {
            cmds.push(OverlayDrawCmd::StrokeCircle {
                cx: cx * s,
                cy: swatch_y * s,
                r: 13.5 * s,
                width: 2.0 * s,
                color: ring_col,
            });
        }
        hits.push(ControlRegion {
            x: cx - 16.0,
            y: swatch_y - 16.0,
            w: 32.0,
            h: 32.0,
            action: ControlAction::SetGlowCustomColor(rgb),
        });
    }
}

fn build_glow_intensity_card(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    push_grouped_card(286.0, 104.0, p, cmds);
    let intensity_ratio = (guard.config.glow_intensity / 1.5).clamp(0.0, 1.0);
    push_slider(
        i18n.text("settings-glow-intensity"),
        format!("{:.0}%", guard.config.glow_intensity * 100.0),
        296.0,
        intensity_ratio,
        ControlAction::SliderGlowIntensity,
        p,
        cmds,
        hits,
    );
    push_row_divider(346.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-glow-idle-flow"),
        guard.config.glow_idle_flow,
        346.0,
        44.0,
        ControlAction::ToggleGlowIdleFlow,
        p,
        cmds,
        hits,
    );
}
