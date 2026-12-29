use config::ThemeConfig;
pub(crate) mod spectrum;
use config::schema::ClickFxStyle;
use core_types::DockPosition;
use physics::layout::LayoutFrame;
use render_engine::OverlayDrawCmd;

use crate::frame_render::{RenderContext, main_dock_island};
use crate::state::VelorAppState;

#[derive(Debug, Clone, Copy)]
pub struct ClickRipple {
    pub x_dip: f32,
    pub y_dip: f32,
    pub age_sec: f32,
    pub color: [f32; 3],
    pub style: ClickFxStyle,
}

pub fn spawn_click_ripple(state: &mut VelorAppState, x_dip: f32, y_dip: f32, color: [f32; 3]) {
    let style = state.config.click_fx_style;
    if state.config.animation_preset == config::schema::AnimationPreset::ReduceMotion
        || !state.config.click_ripple_enabled
        || style == ClickFxStyle::Off
    {
        return;
    }
    state.click_ripples.push(ClickRipple {
        x_dip,
        y_dip,
        age_sec: 0.0,
        color,
        style,
    });
    if state.click_ripples.len() > 8 {
        state.click_ripples.remove(0);
    }
}

pub fn step_click_ripples(state: &mut VelorAppState, dt: f32) -> bool {
    if state.click_ripples.is_empty() {
        return false;
    }
    for r in &mut state.click_ripples {
        r.age_sec += dt;
    }
    state.click_ripples.retain(|r| r.age_sec < 0.48);
    !state.click_ripples.is_empty()
}

#[allow(clippy::too_many_arguments)]
pub fn draw_dock_fx_overlays(
    cur_frame: &LayoutFrame,
    theme: &ThemeConfig,
    scale: f32,
    dim_alpha: f32,
    time_sec: f32,
    slide: [f32; 2],
    guard: &VelorAppState,
    rctx: &RenderContext,
) {
    let Some(ref overlay) = rctx.overlay else {
        return;
    };
    let Ok(surface) = rctx.dcomp.backbuffer_surface() else {
        return;
    };
    let sb = cur_frame.surface_bounds;
    let island = main_dock_island(cur_frame, guard.config.layout);
    let horiz = matches!(
        guard.config.position,
        DockPosition::Bottom | DockPosition::Top
    );
    let span =
        guard
            .island_width_spring
            .value
            .max(if horiz { island.width } else { island.height });
    let (cw, ch) = if horiz {
        (span, island.height)
    } else {
        (island.width, span)
    };
    let icx = island.x + island.width * 0.5;
    let icy = island.y + island.height * 0.5;
    let mut cmds = Vec::with_capacity(72);
    cmds.push(OverlayDrawCmd::PushClipRounded {
        x: (icx - cw * 0.5 - sb.x) * scale + slide[0],
        y: (icy - ch * 0.5 - sb.y) * scale + slide[1],
        w: cw * scale,
        h: ch * scale,
        radius: theme.corner_radius * scale,
    });
    crate::dock_indicators::push_styled_indicators(
        cur_frame, theme, scale, dim_alpha, time_sec, slide, guard, &mut cmds,
    );
    cmds.push(OverlayDrawCmd::PopClip);
    // Draw click effects unclipped above the capsule so magnified/lifted icons never get sliced flat.
    for rip in &guard.click_ripples {
        push_click_fx(rip, sb.x, sb.y, scale, dim_alpha, slide, &mut cmds);
    }
    overlay.draw_on_surface(&surface, &cmds);
}

pub fn draw_audio_layer(
    cur_frame: &LayoutFrame,
    theme: &ThemeConfig,
    scale: f32,
    dim_alpha: f32,
    slide: [f32; 2],
    guard: &VelorAppState,
    rctx: &RenderContext,
) {
    let Some(ref overlay) = rctx.overlay else {
        return;
    };
    let Ok(surface) = rctx.dcomp.backbuffer_surface() else {
        return;
    };
    let sb = cur_frame.surface_bounds;
    let island = main_dock_island(cur_frame, guard.config.layout);
    let horiz = matches!(
        guard.config.position,
        DockPosition::Bottom | DockPosition::Top
    );
    let span =
        guard
            .island_width_spring
            .value
            .max(if horiz { island.width } else { island.height });
    let (cw, ch) = if horiz {
        (span, island.height)
    } else {
        (island.width, span)
    };
    let icx = island.x + island.width * 0.5;
    let icy = island.y + island.height * 0.5;
    let mut cmds = Vec::with_capacity(72);
    cmds.push(OverlayDrawCmd::PushClipRounded {
        x: (icx - cw * 0.5 - sb.x) * scale + slide[0],
        y: (icy - ch * 0.5 - sb.y) * scale + slide[1],
        w: cw * scale,
        h: ch * scale,
        radius: theme.corner_radius * scale,
    });
    if !spectrum::draw(cur_frame, theme, scale, dim_alpha, slide, guard, &mut cmds) {
        cmds.push(OverlayDrawCmd::PopClip);
    }
    overlay.draw_on_surface(&surface, &cmds);
}

fn push_click_fx(
    rip: &ClickRipple,
    sb_x: f32,
    sb_y: f32,
    scale: f32,
    dim_alpha: f32,
    slide: [f32; 2],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let t = (rip.age_sec / 0.48).clamp(0.0, 1.0);
    let ease = 1.0 - (1.0 - t).powi(3);
    let fade = (1.0 - t).powf(1.55) * dim_alpha;
    let cx = (rip.x_dip - sb_x) * scale + slide[0];
    let cy = (rip.y_dip - sb_y) * scale + slide[1];
    let c = rip.color;

    match rip.style {
        ClickFxStyle::Ripple => {
            let r1 = (18.0 + ease * 24.0) * scale;
            let r2 = (13.0 + ease * 16.0) * scale;
            cmds.extend([
                OverlayDrawCmd::RadialGlow {
                    cx,
                    cy,
                    r: r1 * 1.15,
                    color: [c[0], c[1], c[2], 0.24 * fade],
                },
                OverlayDrawCmd::StrokeCircle {
                    cx,
                    cy,
                    r: r1,
                    width: (1.5 * (1.0 - t * 0.65)) * scale,
                    color: [1.0, 1.0, 1.0, 0.72 * fade],
                },
                OverlayDrawCmd::StrokeCircle {
                    cx,
                    cy,
                    r: r2,
                    width: (1.1 * (1.0 - t * 0.55)) * scale,
                    color: [c[0], c[1], c[2], 0.58 * fade],
                },
            ]);
        }
        ClickFxStyle::PulseGlow => {
            let r = (22.0 + ease * 26.0) * scale;
            cmds.extend([
                OverlayDrawCmd::RadialGlow {
                    cx,
                    cy,
                    r: r * 1.35,
                    color: [c[0], c[1], c[2], 0.52 * fade],
                },
                OverlayDrawCmd::RadialGlow {
                    cx,
                    cy,
                    r: r * 0.78,
                    color: [1.0, 1.0, 1.0, 0.36 * fade],
                },
            ]);
        }
        ClickFxStyle::SparkBurst => {
            let count = 12_usize;
            cmds.push(OverlayDrawCmd::RadialGlow {
                cx,
                cy,
                r: (20.0 + ease * 16.0) * scale,
                color: [c[0], c[1], c[2], 0.30 * fade],
            });
            for i in 0..count {
                let ang = (i as f32 / count as f32) * std::f32::consts::TAU + 0.12;
                let inner = (19.0 + ease * 12.0) * scale;
                let outer = (24.0 + ease * 21.0) * scale;
                let col = if i % 2 == 0 {
                    [1.0, 1.0, 1.0, 0.88 * fade]
                } else {
                    [c[0], c[1], c[2], 0.82 * fade]
                };
                cmds.push(OverlayDrawCmd::Line {
                    x1: cx + ang.cos() * inner,
                    y1: cy + ang.sin() * inner,
                    x2: cx + ang.cos() * outer,
                    y2: cy + ang.sin() * outer,
                    width: (1.5 * (1.0 - t * 0.7)) * scale,
                    color: col,
                });
            }
        }
        ClickFxStyle::Off => {}
    }
}

pub fn update_audio(
    dt: f32,
    meter: &tray_widgets::audio_meter::AudioPeakMeter,
    guard: &mut VelorAppState,
    rctx: &mut RenderContext,
) {
    let wallpaper = guard.config.live_wallpaper_audio
        && guard.config.live_wallpaper_mode != config::schema::LiveWallpaperMode::Off;
    let enabled = !guard.session_locked
        && (guard.config.audio_reactive_dock
            || guard.config.audio_header
            || guard.config.audio_light
            || wallpaper);
    meter.set_decay(guard.config.spectrum_decay);
    meter.set_enabled(enabled);
    guard.audio_devices = meter.status();
    let was_active = guard.audio_peak > 0.015;
    let gain = guard.config.spectrum_gain.clamp(0.2, 4.);
    let bands = if enabled { meter.bands() } else { [0.; 16] };
    let input = if enabled { meter.peak() } else { 0. };
    guard.audio_bands = std::array::from_fn(|i| {
        let group = if i < 5 {
            0
        } else if i < 11 {
            1
        } else {
            2
        };
        (bands[i] * gain * guard.config.spectrum_mix[group].clamp(0., 2.)).clamp(0., 1.)
    });
    guard.audio_peak = if bands.iter().any(|&x| x > 0.001) {
        guard.audio_bands.iter().copied().fold(0., f32::max)
    } else {
        (input * gain).min(1.)
    };
    guard.sound.update(
        input,
        &guard.audio_bands,
        guard.audio_peak,
        dt,
        &guard.config,
    );
    rctx.sound = guard.sound.light(&guard.config);
    if was_active && guard.audio_peak <= 0.015 {
        rctx.scheduler.request_redraw();
    }
}

pub fn light(g: &VelorAppState, idx: usize) -> f32 {
    if !g.config.audio_light || g.audio_peak < 0.015 {
        return 0.;
    }
    let band = (idx * 16 / g.apps.len().max(1)).min(15);
    use config::schema::SpectrumStyle;
    let bass = g.audio_bands[..5].iter().copied().fold(0., f32::max);
    let high = g.audio_bands[11..].iter().copied().fold(0., f32::max);
    let response = match g.config.spectrum_style {
        SpectrumStyle::Wings => g.audio_bands[(band.abs_diff(8) * 2).min(15)],
        SpectrumStyle::Orbit => g.audio_bands[(band + ((bass * 6.) as usize)) % 16],
        SpectrumStyle::Prism => [bass, g.audio_peak, high][idx % 3],
        SpectrumStyle::Silk => {
            if idx.is_multiple_of(2) {
                bass
            } else {
                high
            }
        }
        SpectrumStyle::Halo => g.audio_peak * 0.85,
        SpectrumStyle::Pearls => g.audio_bands[band].powi(2),
        SpectrumStyle::Tide => 0.5 * bass + 0.5 * g.audio_bands[band],
        SpectrumStyle::Crystal => g.audio_bands[band] * 0.75 + g.audio_peak * 0.25,
    };
    let x = (idx as f32 + 0.5) / g.apps.len().max(1) as f32;
    let drive = response * 0.69 + g.sound.wave(x) * 0.72 + g.sound.energy[idx % 3] * 0.26;
    (drive * g.config.spectrum_strength).clamp(0., 0.94)
}
