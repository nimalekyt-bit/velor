use config::schema::{AnimationPreset, GlowColorMode, GlowEffect};
use i18n::I18nService;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::glow_picker::{
    push_half_slider, push_hue_bar, push_live_swatch_and_dots, push_sat_bar, rgb_to_hsv,
};
use crate::settings_controls::{
    CONTENT_W, CONTENT_X, ControlAction, ControlRegion, ThemePalette, push_group_toggle,
    push_grouped_card, push_heading, push_row_divider, push_segmented, push_slider,
};
use crate::state::VelorAppState;

pub fn refresh_settings_backdrop(
    bounds: core_types::PhysicalRect,
    mon_bounds: &mut core_types::PhysicalRect,
    cap: &mut render_engine::capture_dxgi::DesktopCaptureRoi,
    guard: &mut VelorAppState,
    rctx: &crate::frame_render::RenderContext,
) {
    let (cx, cy) = (
        (bounds.left + bounds.right) / 2,
        (bounds.top + bounds.bottom) / 2,
    );
    if let Some(m) = guard.monitors.iter().find(|m| {
        cx >= m.bounds.left && cx < m.bounds.right && cy >= m.bounds.top && cy < m.bounds.bottom
    }) {
        *mon_bounds = m.bounds;
    }
    crate::frame_render::capture_static_roi(bounds, *mon_bounds, cap, &rctx.gpu, guard);
}

pub fn step_settings_toggle_springs(
    springs: &mut std::collections::HashMap<u8, physics::Spring>,
    dt: f32,
    guard: &VelorAppState,
) -> bool {
    let p = physics::SpringParams {
        stiffness: 420.0,
        damping: 30.0,
    };
    let mut active = false;
    for (id, on) in crate::settings_controls::collect_toggle_targets(guard) {
        let t = if on { 1.0 } else { 0.0 };
        let sp = springs.entry(id).or_insert_with(|| physics::Spring::new(t));
        sp.set_target(t);
        active |= sp.step(dt, p);
    }
    active
}

#[allow(clippy::too_many_arguments)]
pub fn apply_settings_scroll(
    win_w: f32,
    win_h: f32,
    top_y: f32,
    s: f32,
    alpha: f32,
    fg: [f32; 4],
    scroll_val: f32,
    tab_cmds: Vec<OverlayDrawCmd>,
    hits: &mut [ControlRegion],
    cmds: &mut Vec<OverlayDrawCmd>,
) -> f32 {
    let max_y = hits.iter().map(|h| h.y + h.h).fold(0.0_f32, f32::max);
    let scroll_max = (max_y + 28.0 - win_h).max(0.0);
    let sy = scroll_val.clamp(0.0, scroll_max);
    for hit in hits.iter_mut() {
        hit.y -= sy;
    }
    let (mut titles, mut body) = (Vec::new(), Vec::new());
    for mut cmd in tab_cmds {
        let is_heading = matches!(&cmd, OverlayDrawCmd::Text { y, .. } if *y < 44.0 * s);
        if is_heading {
            titles.push(cmd);
        } else {
            crate::glass_panel::offset_overlay_cmds(std::slice::from_mut(&mut cmd), 0.0, -sy * s);
            body.push(cmd);
        }
    }
    cmds.extend(titles);
    cmds.push(OverlayDrawCmd::PushClipRounded {
        x: 206.0 * s,
        y: top_y * s,
        w: (win_w - 206.0) * s,
        h: (win_h - top_y) * s,
        radius: 0.0,
    });
    cmds.extend(body);
    if scroll_max > 1.0 {
        let track_h = win_h - top_y - 18.0;
        let thumb_h = (track_h * (track_h / (track_h + scroll_max))).max(34.0);
        let frac = (sy / scroll_max).clamp(0.0, 1.0);
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: (win_w - 9.0) * s,
            y: (top_y + 9.0 + (track_h - thumb_h) * frac) * s,
            w: 4.5 * s,
            h: thumb_h * s,
            radius: 2.25 * s,
            fill: [fg[0], fg[1], fg[2], 0.28 * alpha],
            border: [0.0; 4],
        });
    }
    scroll_max
}

#[allow(clippy::too_many_lines)]
pub fn build_animations_tab(
    time_sec: f32,
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    push_heading(i18n.text("settings-tab-animations"), 12.0, p, cmds);
    crate::settings_previews::push_live_dock_preview(58.0, time_sec, guard, p, cmds);
    let presets = [
        ("Airy".to_owned(), AnimationPreset::Airy),
        ("macOS".to_owned(), AnimationPreset::MacOs),
        ("Snappy".to_owned(), AnimationPreset::Snappy),
        ("Jelly".to_owned(), AnimationPreset::Jelly),
        ("Magnet".to_owned(), AnimationPreset::Magnetic),
        ("Reduce".to_owned(), AnimationPreset::ReduceMotion),
    ];
    push_segmented(
        144.0,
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
        y: 184.0 * s,
        w: CONTENT_W * s,
        h: 17.0 * s,
        color: p.sub,
        size_px: 11.4 * s,
        bold: true,
        align: OverlayTextAlign::Left,
    });
    let effects = [
        (i18n.text("glow-auto"), GlowEffect::Auto),
        (i18n.text("glow-bloom"), GlowEffect::SoftBloom),
        (i18n.text("glow-flow"), GlowEffect::LiquidFlow),
        (i18n.text("glow-neon"), GlowEffect::NeonRing),
        (i18n.text("glow-prism"), GlowEffect::AuroraPrism),
        (i18n.text("glow-pulse"), GlowEffect::PulseWave),
        (i18n.text("glow-off"), GlowEffect::Off),
    ];
    push_segmented(
        204.0,
        &effects,
        |eff| guard.config.glow_effect == *eff,
        ControlAction::SetGlowEffect,
        p,
        cmds,
        hits,
    );
    build_glow_color_card(248.0, p, i18n, guard, cmds, hits);
    build_glow_tuning_card(392.0, p, i18n, guard, cmds, hits);
    push_grouped_card(552.0, 126.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-audio-dock"),
        guard.config.audio_reactive_dock,
        552.0,
        42.0,
        ControlAction::ToggleAudioReactiveDock,
        p,
        cmds,
        hits,
    );
    push_row_divider(594.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-click-ripple"),
        guard.config.click_ripple_enabled,
        594.0,
        42.0,
        ControlAction::ToggleClickRipple,
        p,
        cmds,
        hits,
    );
    push_row_divider(636.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-screenshot-friendly"),
        guard.config.screenshot_friendly,
        636.0,
        42.0,
        ControlAction::ToggleScreenshotFriendly,
        p,
        cmds,
        hits,
    );
    crate::settings_controls::push_section_label(i18n.text("click-fx-heading"), 692.0, p, cmds);
    crate::settings_previews::push_desc_text(i18n.text("click-fx-desc"), 711.0, p, cmds);
    crate::settings_previews::push_click_fx_row(
        734.0,
        guard.config.click_fx_style,
        i18n,
        p,
        cmds,
        hits,
    );
}

fn build_glow_color_card(
    y0: f32,
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    push_grouped_card(y0, 134.0, p, cmds);
    cmds.push(OverlayDrawCmd::Text {
        text: i18n.text("settings-glow-color"),
        x: (CONTENT_X + 14.0) * s,
        y: (y0 + 11.0) * s,
        w: 150.0 * s,
        h: 22.0 * s,
        color: p.fg,
        size_px: 12.2 * s,
        bold: true,
        align: OverlayTextAlign::Left,
    });
    push_glow_mode_chips(y0 + 7.0, p, i18n, guard, cmds, hits);
    let (hue, sat, _) = rgb_to_hsv(guard.config.glow_custom_color);
    push_hue_bar(hue, y0 + 50.0, i18n, p, cmds, hits);
    push_sat_bar(hue, sat, y0 + 90.0, i18n, p, cmds, hits);
    push_live_swatch_and_dots(y0 + 50.0, guard, p, cmds, hits);
}

fn push_glow_mode_chips(
    y: f32,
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
        y: y * s,
        w: seg_w * s,
        h: 30.0 * s,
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
                y: (y + 2.5) * s,
                w: (cell_w - 5.0) * s,
                h: 25.0 * s,
                radius: 6.5 * s,
                fill: act_bg,
                border: act_b,
            });
        }
        cmds.push(OverlayDrawCmd::Text {
            text: label.clone(),
            x: cx * s,
            y: y * s,
            w: cell_w * s,
            h: 30.0 * s,
            color: p.fg,
            size_px: 11.2 * s,
            bold: active,
            align: OverlayTextAlign::Center,
        });
        hits.push(ControlRegion {
            x: cx,
            y,
            w: cell_w,
            h: 30.0,
            action: ControlAction::SetGlowColorMode(*mode),
        });
    }
}

fn build_glow_tuning_card(
    y0: f32,
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    push_grouped_card(y0, 150.0, p, cmds);
    let intensity_ratio = (guard.config.glow_intensity / 1.5).clamp(0.0, 1.0);
    push_slider(
        i18n.text("settings-glow-intensity"),
        format!("{:.0}%", guard.config.glow_intensity * 100.0),
        y0 + 8.0,
        intensity_ratio,
        ControlAction::SliderGlowIntensity,
        p,
        cmds,
        hits,
    );
    push_row_divider(y0 + 54.0, p, cmds);
    let rad_ratio = ((guard.config.glow_radius - 0.5) / 1.1).clamp(0.0, 1.0);
    let spd_ratio = ((guard.config.glow_speed - 0.2) / 2.3).clamp(0.0, 1.0);
    push_half_slider(
        i18n.text("settings-glow-radius"),
        format!("{:.0}%", guard.config.glow_radius * 100.0),
        CONTENT_X + 16.0,
        y0 + 63.0,
        238.0,
        rad_ratio,
        ControlAction::SliderGlowRadius,
        p,
        cmds,
        hits,
    );
    push_half_slider(
        i18n.text("settings-glow-speed"),
        format!("{:.1}×", guard.config.glow_speed),
        CONTENT_X + 274.0,
        y0 + 63.0,
        238.0,
        spd_ratio,
        ControlAction::SliderGlowSpeed,
        p,
        cmds,
        hits,
    );
    push_row_divider(y0 + 110.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-glow-idle-flow"),
        guard.config.glow_idle_flow,
        y0 + 110.0,
        40.0,
        ControlAction::ToggleGlowIdleFlow,
        p,
        cmds,
        hits,
    );
}
