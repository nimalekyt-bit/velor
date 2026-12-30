use config::ThemeConfig;
use core_types::TaskbarMode;
use i18n::I18nService;
use render_engine::materials::MAX_GLASS_BUBBLES;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use tray_widgets::media_smtc::MediaNowPlaying;
use tray_widgets::network::ConnectionKind;

use crate::control_center_media::push_theme_studio_content;
use crate::macos_icons::{
    push_autohide_icon, push_desktop_clean_icon, push_dock_bar_icon, push_ethernet_icon,
    push_gear_icon, push_shield_icon, push_sun_icon, push_terminal_icon, push_tray_chevron_icon,
    push_wifi_icon, push_windows_preview_icon,
};
use crate::state::VelorAppState;

pub const CC_W_DIP: f32 = 358.0;
pub const CC_H_DIP: f32 = 588.0;

pub struct CcDrawCtx<'a> {
    pub s: f32,
    pub alpha: f32,
    pub fg: [f32; 4],
    pub sub: [f32; 4],
    pub wifi: Option<bool>,
    pub net_kind: Option<ConnectionKind>,
    pub network_ready: bool,
    pub desktop_hidden: bool,
    pub brightness: Option<f32>,
    pub has_album_art: bool,
    pub now_playing: Option<&'a MediaNowPlaying>,
    pub i18n: &'a I18nService,
    pub guard: &'a VelorAppState,
    pub theme: &'a ThemeConfig,
}

pub(super) const BASE_SPECS: [(f32, f32, f32, f32, f32); 14] = [
    (12.0, 12.0, 164.0, 64.0, 32.0),   // 0: Wi-Fi capsule
    (12.0, 88.0, 74.0, 74.0, 37.0),    // 1: Game Guard circle
    (102.0, 88.0, 74.0, 74.0, 37.0),   // 2: Replace Taskbar circle
    (188.0, 12.0, 158.0, 150.0, 28.0), // 3: Media / Studio card
    (12.0, 174.0, 164.0, 64.0, 32.0),  // 4: Clean Desktop capsule
    (188.0, 170.0, 72.0, 72.0, 36.0),  // 5: Smart Auto-Hide circle
    (274.0, 170.0, 72.0, 72.0, 36.0),  // 6: Window Previews circle
    (12.0, 252.0, 334.0, 64.0, 32.0),  // 7: Glow / Sound top slider
    (12.0, 326.0, 334.0, 96.0, 28.0),  // 8: Output, volume, input, mixer
    (12.0, 432.0, 334.0, 68.0, 26.0),  // 9: Bluetooth, proxy, VPN
    (16.0, 510.0, 66.0, 66.0, 33.0),   // 10: Settings
    (101.0, 510.0, 66.0, 66.0, 33.0),  // 11: System tray
    (191.0, 510.0, 66.0, 66.0, 33.0),  // 12: Terminal
    (276.0, 510.0, 66.0, 66.0, 33.0),  // 13: Show desktop
];

#[must_use]
pub fn hit_cc_bubble(lx: f32, ly: f32, detail_bottom: Option<f32>) -> Option<usize> {
    if let Some(bottom) = detail_bottom
        && ly >= 252.0
    {
        return ((12.0..=346.0).contains(&lx) && ly < bottom).then_some(7);
    }
    BASE_SPECS.iter().position(|&(x, y, w, h, r)| {
        let dx = lx - lx.clamp(x + r, x + w - r);
        let dy = ly - ly.clamp(y + r, y + h - r);
        dx * dx + dy * dy <= r * r
    })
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
    hover_vals: &[f32; 14],
    press_vals: &[f32; 14],
    detail_bottom: Option<f32>,
    dark: bool,
) -> (
    [[f32; 4]; MAX_GLASS_BUBBLES],
    [[f32; 4]; MAX_GLASS_BUBBLES],
    usize,
) {
    let mut rects = [[0.0_f32; 4]; MAX_GLASS_BUBBLES];
    let mut flags = [[0.0_f32; 4]; MAX_GLASS_BUBBLES];
    let count = if detail_bottom.is_some() {
        8
    } else {
        BASE_SPECS.len()
    };
    let bloom_k = 0.89 + 0.11 * open_ease;
    for i in 0..count {
        let (x, y, w, h, r, active) = if let Some(bottom) = detail_bottom
            && i == 7
        {
            (12.0, 252.0, 334.0, bottom - 252.0, 26.0, false)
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
        flags[i] = [r * scale * k, f32::from(active && !dark), hov, 0.0];
    }
    (rects, flags, count)
}

pub fn build_control_center_cmds(ctx: &CcDrawCtx<'_>, expanded: bool) -> Vec<OverlayDrawCmd> {
    let mut cmds = Vec::with_capacity(80);
    push_top_row(ctx, &mut cmds);
    push_theme_studio_content(ctx, &mut cmds);
    push_middle_row(ctx, &mut cmds);
    if !expanded {
        push_glow_slider(ctx, &mut cmds);
        push_bottom_circles(ctx, &mut cmds);
    }
    cmds
}

fn accent(ctx: &CcDrawCtx<'_>) -> [f32; 4] {
    if ctx.fg[0] > 0.5 {
        [0.42, 0.80, 1., ctx.alpha]
    } else {
        [0.04, 0.46, 0.98, ctx.alpha]
    }
}

// Leave the refracted glass visible under the selected control in dark themes.
fn toggle_ink(
    ctx: &CcDrawCtx<'_>,
    index: usize,
    enabled: bool,
    cmds: &mut Vec<OverlayDrawCmd>,
) -> [f32; 4] {
    if !enabled {
        return ctx.fg;
    }
    if ctx.fg[0] > 0.5 {
        let (x, y, w, h, _) = BASE_SPECS[index];
        let s = ctx.s;
        cmds.push(OverlayDrawCmd::RadialGlow {
            cx: (x + w * 0.5) * s,
            cy: (y + h * 0.5) * s,
            r: w * 0.47 * s,
            color: [0.04, 0.50, 1., 0.32 * ctx.alpha],
        });
    }
    accent(ctx)
}

fn push_top_row(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    let blue = accent(ctx);
    let active_badge = if ctx.fg[0] > 0.5 {
        [0.11, 0.48, 0.93, 0.24 * ctx.alpha]
    } else {
        [0.04, 0.46, 0.98, 0.16 * ctx.alpha]
    };
    let dim_badge = if ctx.fg[0] > 0.5 {
        [1.0, 1.0, 1.0, 0.18 * ctx.alpha]
    } else {
        [0.08, 0.12, 0.20, 0.08 * ctx.alpha]
    };
    let is_eth = ctx.net_kind == Some(ConnectionKind::Ethernet);
    let title = match ctx.net_kind {
        Some(ConnectionKind::Ethernet) => "Ethernet  ›",
        Some(ConnectionKind::Wifi) => "Wi-Fi  ›",
        Some(ConnectionKind::Other) => "Network  ›",
        Some(ConnectionKind::Offline) | None => "Wi-Fi  ›",
    };
    cmds.extend([
        OverlayDrawCmd::Circle {
            cx: 44.0 * s,
            cy: 44.0 * s,
            r: 22.0 * s,
            fill: if ctx.wifi == Some(true) {
                active_badge
            } else {
                dim_badge
            },
        },
        OverlayDrawCmd::Text {
            text: title.into(),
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
            text: ctx.i18n.text(match ctx.wifi {
                Some(true) => "cc-online",
                Some(false) => "cc-wifi-offline",
                None if ctx.network_ready => "cc-unavailable",
                None => "cc-loading",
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
    let wf_col = if ctx.wifi == Some(true) { blue } else { ctx.fg };
    if is_eth {
        push_ethernet_icon(44.0 * s, 44.0 * s, s * 1.15, true, wf_col, cmds);
    } else {
        push_wifi_icon(
            44.0 * s,
            44.0 * s,
            s * 1.22,
            ctx.wifi != Some(false),
            wf_col,
            cmds,
        );
    }

    let gg_col = toggle_ink(ctx, 1, ctx.guard.config.game_guard.enabled, cmds);
    let rep_col = toggle_ink(
        ctx,
        2,
        ctx.guard.config.taskbar_mode == TaskbarMode::ReplaceWindows,
        cmds,
    );
    push_shield_icon(49.0 * s, 125.0 * s, s * 1.55, gg_col, cmds);
    push_dock_bar_icon(139.0 * s, 125.0 * s, s * 1.55, rep_col, cmds);
}

fn push_middle_row(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    let blue = accent(ctx);
    let desk_badge = if ctx.desktop_hidden && ctx.fg[0] > 0.5 {
        [0.11, 0.48, 0.93, 0.24 * ctx.alpha]
    } else if ctx.desktop_hidden {
        [0.04, 0.46, 0.98, 0.16 * ctx.alpha]
    } else if ctx.fg[0] > 0.5 {
        [1.0, 1.0, 1.0, 0.18 * ctx.alpha]
    } else {
        [0.08, 0.12, 0.20, 0.08 * ctx.alpha]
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

    let ah_col = toggle_ink(ctx, 5, ctx.guard.config.smart_autohide, cmds);
    let pv_col = toggle_ink(ctx, 6, ctx.guard.config.window_previews_enabled, cmds);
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
        OverlayDrawCmd::TabularText {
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
            r: 5.6 * s,
            fill: [1.0, 1.0, 1.0, ctx.alpha],
        },
        OverlayDrawCmd::StrokeCircle {
            cx: (track_x + fill_w).clamp(track_x + 5.0 * s, track_x + track_w - 5.0 * s),
            cy: 295.5 * s,
            r: 5.6 * s,
            width: 0.9 * s,
            color: [
                0.08,
                0.12,
                0.20,
                if ctx.fg[0] > 0.5 {
                    0.0
                } else {
                    0.24 * ctx.alpha
                },
            ],
        },
    ]);
    push_sun_icon(36.0 * s, 295.5 * s, s * 0.82, ctx.fg, cmds);
    push_sun_icon(322.0 * s, 295.5 * s, s * 1.05, ctx.fg, cmds);
}

fn push_bottom_circles(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    let centers = [49.0_f32, 134.0, 224.0, 309.0];
    push_gear_icon(centers[0] * s, 543.0 * s, s * 1.45, ctx.fg, cmds);
    push_tray_chevron_icon(centers[1] * s, 543.0 * s, s * 1.65, ctx.fg, cmds);
    push_terminal_icon(centers[2] * s, 543.0 * s, s * 1.50, ctx.fg, cmds);
    push_desktop_clean_icon(centers[3] * s, 543.0 * s, s * 1.45, ctx.fg, cmds);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_active_buttons_keep_the_glass_material() {
        let hover = [0.; 14];
        for dark in [true, false] {
            let (_, flags, count) = build_cc_bubble_layout(
                2., 48., 1., true, true, true, true, &hover, &hover, None, dark,
            );
            assert_eq!(count, 14);
            for (i, flag) in flags.iter().enumerate().take(count) {
                assert_eq!(flag[1], f32::from(!dark && matches!(i, 1 | 2 | 5 | 6)));
            }
        }
    }
}
