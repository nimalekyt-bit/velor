use config::ThemeConfig;
use core_types::TaskbarMode;
use i18n::I18nService;
use render_engine::materials::MAX_GLASS_BUBBLES;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use tray_widgets::audio_mixer::AppAudioSession;
use tray_widgets::media_smtc::MediaNowPlaying;

use crate::control_center_media::{push_mixer_panel, push_theme_studio_content};
use crate::macos_icons::{
    push_autohide_icon, push_desktop_clean_icon, push_dock_bar_icon, push_gear_icon,
    push_shield_icon, push_speaker_icon, push_sun_icon, push_terminal_icon, push_tray_chevron_icon,
    push_wifi_icon, push_windows_preview_icon,
};
use crate::state::VelorAppState;

pub const CC_W_DIP: f32 = 358.0;
pub const CC_H_DIP: f32 = 478.0;

pub struct CcDrawCtx<'a> {
    pub s: f32,
    pub alpha: f32,
    pub time_sec: f32,
    pub fg: [f32; 4],
    pub sub: [f32; 4],
    pub net_online: bool,
    pub desktop_hidden: bool,
    pub brightness: Option<f32>,
    pub has_album_art: bool,
    pub volume: f32,
    pub muted: bool,
    pub mixer_open: bool,
    pub sessions: &'a [AppAudioSession],
    pub now_playing: Option<&'a MediaNowPlaying>,
    pub i18n: &'a I18nService,
    pub guard: &'a VelorAppState,
    pub theme: &'a ThemeConfig,
}

const BASE_SPECS: [(f32, f32, f32, f32, f32); 13] = [
    (12.0, 12.0, 164.0, 64.0, 32.0),   // 0: Wi-Fi capsule
    (12.0, 88.0, 74.0, 74.0, 37.0),    // 1: Game Guard circle
    (102.0, 88.0, 74.0, 74.0, 37.0),   // 2: Replace Taskbar circle
    (188.0, 12.0, 158.0, 150.0, 28.0), // 3: Media / Studio card
    (12.0, 174.0, 164.0, 64.0, 32.0),  // 4: Clean Desktop capsule
    (188.0, 170.0, 72.0, 72.0, 36.0),  // 5: Smart Auto-Hide circle
    (274.0, 170.0, 72.0, 72.0, 36.0),  // 6: Window Previews circle
    (12.0, 252.0, 334.0, 64.0, 32.0),  // 7: Glow / Sound top slider
    (12.0, 326.0, 334.0, 64.0, 32.0),  // 8: Sound / Mixer bottom card
    (16.0, 400.0, 66.0, 66.0, 33.0),   // 9: Settings circle
    (101.0, 400.0, 66.0, 66.0, 33.0),  // 10: System Tray circle
    (191.0, 400.0, 66.0, 66.0, 33.0),  // 11: Terminal circle
    (276.0, 400.0, 66.0, 66.0, 33.0),  // 12: Show Desktop circle
];

#[must_use]
pub fn hit_cc_bubble(lx: f32, ly: f32, mixer_open: bool) -> Option<usize> {
    if mixer_open && (12.0..=346.0).contains(&lx) && (252.0..=466.0).contains(&ly) {
        return Some(7);
    }
    BASE_SPECS
        .iter()
        .position(|&(x, y, w, h, _)| lx >= x && lx <= x + w && ly >= y && ly <= y + h)
}

#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn build_cc_bubble_layout(
    scale: f32,
    pad_px: f32,
    open_ease: f32,
    gg_on: bool,
    rep_on: bool,
    ah_on: bool,
    pv_on: bool,
    hover_vals: &[f32; 13],
    press_vals: &[f32; 13],
    mixer_t: f32,
) -> (
    [[f32; 4]; MAX_GLASS_BUBBLES],
    [[f32; 4]; MAX_GLASS_BUBBLES],
    usize,
) {
    let mut rects = [[0.0_f32; 4]; MAX_GLASS_BUBBLES];
    let mut flags = [[0.0_f32; 4]; MAX_GLASS_BUBBLES];
    let count = if mixer_t > 0.35 { 8 } else { BASE_SPECS.len() };
    let bloom_k = 0.89 + 0.11 * open_ease;
    for i in 0..count {
        let (x, y, w, h, r, white) = if i == 7 && mixer_t > 0.01 {
            (
                12.0,
                252.0,
                334.0,
                64.0 + 150.0 * mixer_t,
                32.0 - 6.0 * mixer_t,
                false,
            )
        } else {
            let (bx, by, bw, bh, br) = BASE_SPECS[i];
            let aw = matches!(i, 1 | 2 | 5 | 6)
                && match i {
                    1 => gg_on,
                    2 => rep_on,
                    5 => ah_on,
                    6 => pv_on,
                    _ => false,
                };
            (bx, by, bw, bh, br, aw)
        };
        let hov = hover_vals[i].clamp(0.0, 1.0);
        let prs = press_vals[i].clamp(0.0, 1.0);
        let k = (1.0 + 0.022 * hov - 0.032 * prs) * bloom_k;
        let slide = -(1.0 - open_ease) * (12.0 + y * 0.025) * scale;
        rects[i] = [
            pad_px + (x + w * 0.5) * scale,
            pad_px + (y + h * 0.5) * scale + slide,
            w * 0.5 * scale * k,
            h * 0.5 * scale * k,
        ];
        flags[i] = [r * scale * k, if white { 1.0 } else { 0.0 }, hov, 0.0];
    }
    (rects, flags, count)
}

pub fn build_control_center_cmds(ctx: &CcDrawCtx<'_>) -> Vec<OverlayDrawCmd> {
    let mut cmds = Vec::with_capacity(80);
    push_top_row(ctx, &mut cmds);
    push_theme_studio_content(ctx, &mut cmds);
    push_middle_row(ctx, &mut cmds);
    if ctx.mixer_open {
        push_mixer_panel(ctx, &mut cmds);
    } else {
        push_glow_slider(ctx, &mut cmds);
        push_sound_slider(ctx, &mut cmds);
        push_bottom_circles(ctx, &mut cmds);
    }
    cmds
}

fn push_top_row(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    let blue = [0.04, 0.46, 0.98, ctx.alpha];
    let white_badge = [0.98, 0.99, 1.0, 0.96 * ctx.alpha];
    let dim_badge = [1.0, 1.0, 1.0, 0.18 * ctx.alpha];
    cmds.extend([
        OverlayDrawCmd::Circle {
            cx: 44.0 * s,
            cy: 44.0 * s,
            r: 22.0 * s,
            fill: if ctx.net_online {
                white_badge
            } else {
                dim_badge
            },
        },
        OverlayDrawCmd::Text {
            text: ctx.i18n.text("cc-network"),
            x: 74.0 * s,
            y: 23.0 * s,
            w: 94.0 * s,
            h: 19.0 * s,
            color: ctx.fg,
            size_px: 13.0 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: ctx.i18n.text(if ctx.net_online {
                "cc-online"
            } else {
                "cc-offline"
            }),
            x: 74.0 * s,
            y: 43.0 * s,
            w: 94.0 * s,
            h: 16.0 * s,
            color: ctx.sub,
            size_px: 11.4 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
    ]);
    let wf_col = if ctx.net_online { blue } else { ctx.fg };
    push_wifi_icon(44.0 * s, 44.0 * s, s * 1.02, ctx.net_online, wf_col, cmds);

    let gg_col = if ctx.guard.config.game_guard.enabled {
        blue
    } else {
        ctx.fg
    };
    let rep_col = if ctx.guard.config.taskbar_mode == TaskbarMode::ReplaceWindows {
        blue
    } else {
        ctx.fg
    };
    push_shield_icon(49.0 * s, 125.0 * s, s * 1.55, gg_col, cmds);
    push_dock_bar_icon(139.0 * s, 125.0 * s, s * 1.55, rep_col, cmds);
}

fn push_middle_row(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    let blue = [0.04, 0.46, 0.98, ctx.alpha];
    let desk_badge = if ctx.desktop_hidden {
        [0.98, 0.99, 1.0, 0.96 * ctx.alpha]
    } else {
        [1.0, 1.0, 1.0, 0.18 * ctx.alpha]
    };
    let desk_icon_col = if ctx.desktop_hidden { blue } else { ctx.fg };
    cmds.extend([
        OverlayDrawCmd::Circle {
            cx: 44.0 * s,
            cy: 206.0 * s,
            r: 22.0 * s,
            fill: desk_badge,
        },
        OverlayDrawCmd::Text {
            text: ctx.i18n.text("cc-clean-desktop"),
            x: 74.0 * s,
            y: 186.0 * s,
            w: 94.0 * s,
            h: 40.0 * s,
            color: ctx.fg,
            size_px: 12.6 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
    ]);
    push_desktop_clean_icon(44.0 * s, 206.0 * s, s * 1.05, desk_icon_col, cmds);

    let ah_col = if ctx.guard.config.smart_autohide {
        blue
    } else {
        ctx.fg
    };
    let pv_col = if ctx.guard.config.window_previews_enabled {
        blue
    } else {
        ctx.fg
    };
    push_autohide_icon(224.0 * s, 206.0 * s, s * 1.50, ah_col, cmds);
    push_windows_preview_icon(310.0 * s, 206.0 * s, s * 1.50, pv_col, cmds);
}

fn push_glow_slider(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    let (label, ratio) = if let Some(b) = ctx.brightness {
        (ctx.i18n.text("cc-display"), b.clamp(0.0, 1.0))
    } else {
        (
            ctx.i18n.text("settings-glow-intensity"),
            (ctx.guard.config.glow_intensity / 1.5).clamp(0.0, 1.0),
        )
    };
    let track_x = 56.0 * s;
    let track_w = 248.0 * s;
    let fill_w = (track_w * ratio).max(8.0 * s);
    cmds.extend([
        OverlayDrawCmd::Text {
            text: label,
            x: 32.0 * s,
            y: 262.0 * s,
            w: 220.0 * s,
            h: 18.0 * s,
            color: ctx.fg,
            size_px: 12.2 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: format!("{:.0}%", ratio * 100.0),
            x: 250.0 * s,
            y: 262.0 * s,
            w: 76.0 * s,
            h: 18.0 * s,
            color: ctx.sub,
            size_px: 11.4 * s,
            bold: true,
            align: OverlayTextAlign::Right,
        },
        OverlayDrawCmd::RoundedPill {
            x: track_x,
            y: 292.0 * s,
            w: track_w,
            h: 7.0 * s,
            radius: 3.5 * s,
            fill: [ctx.fg[0], ctx.fg[1], ctx.fg[2], 0.22 * ctx.alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: track_x,
            y: 292.0 * s,
            w: fill_w,
            h: 7.0 * s,
            radius: 3.5 * s,
            fill: [ctx.fg[0], ctx.fg[1], ctx.fg[2], 0.94 * ctx.alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::Circle {
            cx: (track_x + fill_w).clamp(track_x + 5.0 * s, track_x + track_w - 5.0 * s),
            cy: 295.5 * s,
            r: 5.5 * s,
            fill: [1.0, 1.0, 1.0, ctx.alpha],
        },
    ]);
    push_sun_icon(36.0 * s, 295.5 * s, s * 0.82, ctx.fg, cmds);
    push_sun_icon(322.0 * s, 295.5 * s, s * 1.05, ctx.fg, cmds);
}

fn push_sound_slider(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    let ratio = if ctx.muted { 0.0 } else { ctx.volume };
    let track_x = 56.0 * s;
    let track_w = 216.0 * s;
    let fill_w = (track_w * ratio).max(8.0 * s);
    cmds.extend([
        OverlayDrawCmd::Text {
            text: ctx.i18n.text("cc-sound"),
            x: 32.0 * s,
            y: 336.0 * s,
            w: 180.0 * s,
            h: 18.0 * s,
            color: ctx.fg,
            size_px: 12.2 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: if ctx.muted {
                ctx.i18n.text("cc-muted")
            } else {
                format!("{:.0}%", ratio * 100.0)
            },
            x: 214.0 * s,
            y: 336.0 * s,
            w: 74.0 * s,
            h: 18.0 * s,
            color: ctx.sub,
            size_px: 11.4 * s,
            bold: true,
            align: OverlayTextAlign::Right,
        },
        OverlayDrawCmd::RoundedPill {
            x: track_x,
            y: 366.0 * s,
            w: track_w,
            h: 7.0 * s,
            radius: 3.5 * s,
            fill: [ctx.fg[0], ctx.fg[1], ctx.fg[2], 0.22 * ctx.alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: track_x,
            y: 366.0 * s,
            w: fill_w,
            h: 7.0 * s,
            radius: 3.5 * s,
            fill: [ctx.fg[0], ctx.fg[1], ctx.fg[2], 0.94 * ctx.alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::Circle {
            cx: (track_x + fill_w).clamp(track_x + 5.0 * s, track_x + track_w - 5.0 * s),
            cy: 369.5 * s,
            r: 5.5 * s,
            fill: [1.0, 1.0, 1.0, ctx.alpha],
        },
        OverlayDrawCmd::Circle {
            cx: 316.0 * s,
            cy: 360.0 * s,
            r: 17.0 * s,
            fill: [1.0, 1.0, 1.0, 0.18 * ctx.alpha],
        },
    ]);
    push_sound_icons(ctx, cmds);
}

fn push_sound_icons(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    let dim_fg = [ctx.fg[0], ctx.fg[1], ctx.fg[2], 0.85 * ctx.alpha];
    push_speaker_icon(36.0 * s, 369.5 * s, s * 0.78, 0.1, true, dim_fg, cmds);
    push_speaker_icon(
        286.0 * s,
        369.5 * s,
        s * 0.84,
        ctx.volume,
        ctx.muted,
        ctx.fg,
        cmds,
    );
    push_speaker_icon(
        316.0 * s,
        360.0 * s,
        s * 0.92,
        ctx.volume,
        ctx.muted,
        ctx.fg,
        cmds,
    );
}

fn push_bottom_circles(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    let centers = [49.0_f32, 134.0, 224.0, 309.0];
    push_gear_icon(centers[0] * s, 433.0 * s, s * 1.45, ctx.fg, cmds);
    push_tray_chevron_icon(centers[1] * s, 433.0 * s, s * 1.65, ctx.fg, cmds);
    push_terminal_icon(centers[2] * s, 433.0 * s, s * 1.50, ctx.fg, cmds);
    push_desktop_clean_icon(centers[3] * s, 433.0 * s, s * 1.45, ctx.fg, cmds);
}
