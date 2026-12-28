use config::schema::GlowEffect;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::control_center_ui::CcDrawCtx;
use crate::macos_icons::{push_media_arrows, push_sparkle_icon};

pub fn push_theme_studio_content(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    let glow_key = match ctx.guard.config.glow_effect {
        GlowEffect::Auto => "glow-auto",
        GlowEffect::SoftBloom => "glow-bloom",
        GlowEffect::LiquidFlow => "glow-flow",
        GlowEffect::NeonRing => "glow-neon",
        GlowEffect::AuroraPrism => "glow-prism",
        GlowEffect::PulseWave => "glow-pulse",
        GlowEffect::Off => "glow-off",
    };
    let (title, subtitle, orb_top, orb_bot) = if let Some(np) = ctx.now_playing {
        let sub = if np.artist.is_empty() {
            ctx.i18n.text("cc-media-playing")
        } else {
            np.artist.clone()
        };
        let acc = np.art_accent.unwrap_or([0.98, 0.28, 0.38]);
        (
            np.title.clone(),
            sub,
            [acc[0], acc[1], acc[2], 0.96 * ctx.alpha],
            [
                acc[0] * 0.48,
                acc[1] * 0.36,
                acc[2] * 0.56,
                0.96 * ctx.alpha,
            ],
        )
    } else {
        (
            ctx.theme.name.clone(),
            ctx.i18n.text(glow_key),
            [
                ctx.theme.accent_color[0],
                ctx.theme.accent_color[1],
                ctx.theme.accent_color[2],
                0.96 * ctx.alpha,
            ],
            [
                ctx.theme.tint_color[0].max(0.10),
                ctx.theme.tint_color[1].max(0.12),
                ctx.theme.tint_color[2].max(0.18),
                0.96 * ctx.alpha,
            ],
        )
    };
    push_studio_header(&title, &subtitle, orb_top, orb_bot, ctx, cmds);
    push_media_arrows(220.0 * s, 134.0 * s, s * 1.10, false, ctx.fg, cmds);
    if let Some(np) = ctx.now_playing {
        push_play_pause_glyph(267.0 * s, 134.0 * s, s, np.is_playing, ctx.fg, cmds);
        push_eq_bars(
            316.0 * s,
            32.0 * s,
            s,
            &ctx.guard.audio_bands,
            ctx.guard.config.audio_header,
            ctx.fg,
            cmds,
        );
    } else {
        push_sparkle_icon(267.0 * s, 134.0 * s, s * 1.25, ctx.fg, cmds);
    }
    push_media_arrows(314.0 * s, 134.0 * s, s * 1.10, true, ctx.fg, cmds);
}

fn push_studio_header(
    title: &str,
    subtitle: &str,
    orb_top: [f32; 4],
    orb_bot: [f32; 4],
    ctx: &CcDrawCtx<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let s = ctx.s;
    let art_cmd = if ctx.has_album_art {
        OverlayDrawCmd::RoundedPill {
            x: 204.0 * s,
            y: 26.0 * s,
            w: 44.0 * s,
            h: 44.0 * s,
            radius: 11.0 * s,
            fill: [0.0; 4],
            border: [1.0, 1.0, 1.0, 0.36 * ctx.alpha],
        }
    } else {
        OverlayDrawCmd::GradientPill {
            x: 204.0 * s,
            y: 26.0 * s,
            w: 44.0 * s,
            h: 44.0 * s,
            radius: 13.0 * s,
            top: orb_top,
            bottom: orb_bot,
            border: [1.0, 1.0, 1.0, 0.45 * ctx.alpha],
        }
    };
    cmds.extend([
        art_cmd,
        OverlayDrawCmd::Text {
            text: title.to_owned(),
            x: 204.0 * s,
            y: 78.0 * s,
            w: 128.0 * s,
            h: 19.0 * s,
            color: ctx.fg,
            size_px: 13.0 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: subtitle.to_owned(),
            x: 204.0 * s,
            y: 98.0 * s,
            w: 128.0 * s,
            h: 16.0 * s,
            color: ctx.sub,
            size_px: 11.4 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
    ]);
}

pub fn push_play_pause_glyph(
    cx: f32,
    cy: f32,
    s: f32,
    playing: bool,
    fg: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    if playing {
        for dx in [-3.4_f32, 3.4] {
            cmds.push(OverlayDrawCmd::RoundedPill {
                x: cx + (dx - 1.6) * s,
                y: cy - 6.5 * s,
                w: 3.2 * s,
                h: 13.0 * s,
                radius: 1.4 * s,
                fill: fg,
                border: [0.0; 4],
            });
        }
    } else {
        cmds.extend([
            OverlayDrawCmd::Line {
                x1: cx - 4.0 * s,
                y1: cy - 6.5 * s,
                x2: cx - 4.0 * s,
                y2: cy + 6.5 * s,
                width: 2.2 * s,
                color: fg,
            },
            OverlayDrawCmd::Line {
                x1: cx - 4.0 * s,
                y1: cy - 6.5 * s,
                x2: cx + 6.5 * s,
                y2: cy,
                width: 2.2 * s,
                color: fg,
            },
            OverlayDrawCmd::Line {
                x1: cx - 4.0 * s,
                y1: cy + 6.5 * s,
                x2: cx + 6.5 * s,
                y2: cy,
                width: 2.2 * s,
                color: fg,
            },
        ]);
    }
}

pub fn push_eq_bars(
    rx: f32,
    top_y: f32,
    s: f32,
    bands: &[f32; 16],
    enabled: bool,
    fg: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    for idx in 0..3 {
        let range = [0..5, 5..11, 11..16][idx].clone();
        let level = bands[range].iter().copied().fold(0., f32::max);
        let h = if enabled { 3. + 10. * level } else { 4. };
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: rx + idx as f32 * 4.5 * s,
            y: top_y + (12.0 - h) * s,
            w: 2.6 * s,
            h: h * s,
            radius: 1.3 * s,
            fill: [fg[0], fg[1], fg[2], fg[3] * 0.85],
            border: [0.0; 4],
        });
    }
}

pub fn push_mixer_panel(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    cmds.extend([
        OverlayDrawCmd::Text {
            text: ctx.i18n.text("cc-mixer-title"),
            x: 28.0 * s,
            y: 264.0 * s,
            w: 240.0 * s,
            h: 22.0 * s,
            color: ctx.fg,
            size_px: 13.0 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Circle {
            cx: 320.0 * s,
            cy: 275.0 * s,
            r: 12.0 * s,
            fill: [1.0, 1.0, 1.0, 0.18 * ctx.alpha],
        },
        OverlayDrawCmd::Text {
            text: "✕".to_owned(),
            x: 308.0 * s,
            y: 263.0 * s,
            w: 24.0 * s,
            h: 24.0 * s,
            color: ctx.fg,
            size_px: 11.5 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        },
    ]);
    if ctx.sessions.is_empty() {
        cmds.push(OverlayDrawCmd::Text {
            text: ctx.i18n.text("cc-mixer-empty"),
            x: 28.0 * s,
            y: 342.0 * s,
            w: 300.0 * s,
            h: 24.0 * s,
            color: ctx.sub,
            size_px: 12.4 * s,
            bold: false,
            align: OverlayTextAlign::Center,
        });
        return;
    }
    for (idx, sess) in ctx.sessions.iter().take(4).enumerate() {
        push_mixer_row(idx, sess.name.as_str(), sess.volume, sess.muted, ctx, cmds);
    }
}

fn push_mixer_row(
    idx: usize,
    name: &str,
    volume: f32,
    muted: bool,
    ctx: &CcDrawCtx<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let s = ctx.s;
    let ry = 296.0 + idx as f32 * 40.0;
    let ratio = if muted { 0.0 } else { volume };
    let fill_w = (298.0 * ratio).max(8.0);
    cmds.extend([
        OverlayDrawCmd::Text {
            text: name.to_owned(),
            x: 30.0 * s,
            y: ry * s,
            w: 220.0 * s,
            h: 16.0 * s,
            color: ctx.fg,
            size_px: 11.8 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: format!("{:.0}%", ratio * 100.0),
            x: 256.0 * s,
            y: ry * s,
            w: 72.0 * s,
            h: 16.0 * s,
            color: ctx.sub,
            size_px: 11.2 * s,
            bold: false,
            align: OverlayTextAlign::Right,
        },
        OverlayDrawCmd::RoundedPill {
            x: 30.0 * s,
            y: (ry + 20.0) * s,
            w: 298.0 * s,
            h: 7.0 * s,
            radius: 3.5 * s,
            fill: [1.0, 1.0, 1.0, 0.20 * ctx.alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: 30.0 * s,
            y: (ry + 20.0) * s,
            w: fill_w * s,
            h: 7.0 * s,
            radius: 3.5 * s,
            fill: [0.98, 0.99, 1.0, 0.95 * ctx.alpha],
            border: [0.0; 4],
        },
    ]);
}

pub fn sync_album_art_cache(
    now_playing: Option<&tray_widgets::media_smtc::MediaNowPlaying>,
    gpu: &render_engine::GpuDevice,
    art_cache: &mut render_engine::icon_atlas::IconGpuCache,
    art_key: &mut String,
) {
    if let Some(np) = now_playing
        && let Some((w, h, ref rgba)) = np.art_rgba
    {
        let key = format!("{}|{}", np.title, np.artist);
        if *art_key != key {
            *art_key = key.clone();
            let _ = art_cache.insert_or_replace(&gpu.device, &key, w, h, rgba);
        }
    } else {
        art_key.clear();
    }
}
