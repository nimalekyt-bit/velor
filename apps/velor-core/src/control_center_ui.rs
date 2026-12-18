use config::ThemeConfig;
use config::schema::GlowEffect;
use core_types::TaskbarMode;
use i18n::I18nService;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::macos_icons::{
    push_autohide_icon, push_desktop_clean_icon, push_dock_bar_icon, push_gear_icon,
    push_shield_icon, push_sparkle_icon, push_speaker_icon, push_terminal_icon,
    push_tray_chevron_icon, push_wifi_icon, push_windows_preview_icon,
};
use crate::state::VelorAppState;

pub const CC_W_DIP: f32 = 336.0;
pub const CC_H_DIP: f32 = 358.0;

pub struct CcDrawCtx<'a> {
    pub s: f32,
    pub alpha: f32,
    pub dark: bool,
    pub fg: [f32; 4],
    pub sub: [f32; 4],
    pub net_online: bool,
    pub desktop_hidden: bool,
    pub volume: f32,
    pub i18n: &'a I18nService,
    pub guard: &'a VelorAppState,
    pub theme: &'a ThemeConfig,
}

pub fn build_control_center_cmds(ctx: &CcDrawCtx<'_>) -> Vec<OverlayDrawCmd> {
    let mut cmds = Vec::with_capacity(64);
    push_top_row(ctx, &mut cmds);
    push_theme_studio_card(ctx, &mut cmds);
    push_middle_row(ctx, &mut cmds);
    push_sound_capsule(ctx, &mut cmds);
    push_bottom_circles(ctx, &mut cmds);
    cmds
}

fn glass_fill(ctx: &CcDrawCtx<'_>) -> ([f32; 4], [f32; 4]) {
    let fill = if ctx.dark {
        [1.0, 1.0, 1.0, 0.13 * ctx.alpha]
    } else {
        [1.0, 1.0, 1.0, 0.44 * ctx.alpha]
    };
    let border = if ctx.dark {
        [1.0, 1.0, 1.0, 0.28 * ctx.alpha]
    } else {
        [1.0, 1.0, 1.0, 0.62 * ctx.alpha]
    };
    (fill, border)
}

fn active_circle_style(ctx: &CcDrawCtx<'_>, active: bool) -> ([f32; 4], [f32; 4], [f32; 4]) {
    if active {
        (
            [0.98, 0.99, 1.0, 0.96 * ctx.alpha],
            [1.0, 1.0, 1.0, 0.85 * ctx.alpha],
            [0.04, 0.46, 0.98, ctx.alpha],
        )
    } else {
        let (f, b) = glass_fill(ctx);
        (f, b, ctx.fg)
    }
}

fn push_top_row(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    let (fill, border) = glass_fill(ctx);
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: 14.0 * s,
        y: 14.0 * s,
        w: 150.0 * s,
        h: 62.0 * s,
        radius: 31.0 * s,
        fill,
        border,
    });
    let (wf, _, wi) = active_circle_style(ctx, ctx.net_online);
    cmds.extend([
        OverlayDrawCmd::Circle {
            cx: 45.0 * s,
            cy: 45.0 * s,
            r: 20.0 * s,
            fill: wf,
        },
        OverlayDrawCmd::Text {
            text: ctx.i18n.text("cc-network"),
            x: 73.0 * s,
            y: 25.0 * s,
            w: 82.0 * s,
            h: 18.0 * s,
            color: ctx.fg,
            size_px: 12.6 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: ctx.i18n.text(if ctx.net_online {
                "cc-online"
            } else {
                "cc-offline"
            }),
            x: 73.0 * s,
            y: 44.0 * s,
            w: 82.0 * s,
            h: 16.0 * s,
            color: ctx.sub,
            size_px: 11.2 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
    ]);
    push_wifi_icon(45.0 * s, 45.0 * s, s * 0.94, ctx.net_online, wi, cmds);

    let gg_on = ctx.guard.config.game_guard.enabled;
    let rep_on = ctx.guard.config.taskbar_mode == TaskbarMode::ReplaceWindows;
    for (cx, active, kind) in [(45.0_f32, gg_on, 0_u8), (129.0, rep_on, 1)] {
        let (cf, cb, gi) = active_circle_style(ctx, active);
        cmds.extend([
            OverlayDrawCmd::Circle {
                cx: cx * s,
                cy: 118.0 * s,
                r: 31.0 * s,
                fill: cf,
            },
            OverlayDrawCmd::StrokeCircle {
                cx: cx * s,
                cy: 118.0 * s,
                r: 30.5 * s,
                width: 1.0 * s,
                color: cb,
            },
        ]);
        if kind == 0 {
            push_shield_icon(cx * s, 118.0 * s, s * 1.15, gi, cmds);
        } else {
            push_dock_bar_icon(cx * s, 118.0 * s, s * 1.15, gi, cmds);
        }
    }
}

fn push_theme_studio_card(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    let (fill, border) = glass_fill(ctx);
    let glow_key = match ctx.guard.config.glow_effect {
        GlowEffect::Auto => "glow-auto",
        GlowEffect::SoftBloom => "glow-bloom",
        GlowEffect::LiquidFlow => "glow-flow",
        GlowEffect::NeonRing => "glow-neon",
        GlowEffect::AuroraPrism => "glow-prism",
        GlowEffect::Off => "glow-off",
    };
    let orb_top = [
        ctx.theme.accent_color[0],
        ctx.theme.accent_color[1],
        ctx.theme.accent_color[2],
        0.95 * ctx.alpha,
    ];
    let orb_bot = [
        ctx.theme.tint_color[0].max(0.10),
        ctx.theme.tint_color[1].max(0.12),
        ctx.theme.tint_color[2].max(0.18),
        0.95 * ctx.alpha,
    ];
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: 174.0 * s,
            y: 14.0 * s,
            w: 148.0 * s,
            h: 136.0 * s,
            radius: 24.0 * s,
            fill,
            border,
        },
        OverlayDrawCmd::GradientPill {
            x: 188.0 * s,
            y: 26.0 * s,
            w: 38.0 * s,
            h: 38.0 * s,
            radius: 11.0 * s,
            top: orb_top,
            bottom: orb_bot,
            border: [1.0, 1.0, 1.0, 0.45 * ctx.alpha],
        },
        OverlayDrawCmd::Text {
            text: ctx.theme.name.clone(),
            x: 188.0 * s,
            y: 70.0 * s,
            w: 122.0 * s,
            h: 18.0 * s,
            color: ctx.fg,
            size_px: 12.6 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: ctx.i18n.text(glow_key),
            x: 188.0 * s,
            y: 89.0 * s,
            w: 122.0 * s,
            h: 16.0 * s,
            color: ctx.sub,
            size_px: 11.0 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
    ]);
    push_studio_nav_controls(ctx, cmds);
}

fn push_studio_nav_controls(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    cmds.extend([
        OverlayDrawCmd::Text {
            text: "‹‹".to_owned(),
            x: 184.0 * s,
            y: 112.0 * s,
            w: 36.0 * s,
            h: 28.0 * s,
            color: ctx.fg,
            size_px: 15.0 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        },
        OverlayDrawCmd::Text {
            text: "››".to_owned(),
            x: 276.0 * s,
            y: 112.0 * s,
            w: 36.0 * s,
            h: 28.0 * s,
            color: ctx.fg,
            size_px: 15.0 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        },
    ]);
    push_sparkle_icon(248.0 * s, 126.0 * s, s * 1.05, ctx.fg, cmds);
}

fn push_middle_row(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    let (fill, border) = glass_fill(ctx);
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: 14.0 * s,
        y: 160.0 * s,
        w: 150.0 * s,
        h: 60.0 * s,
        radius: 30.0 * s,
        fill,
        border,
    });
    let (df, _, di) = active_circle_style(ctx, ctx.desktop_hidden);
    cmds.extend([
        OverlayDrawCmd::Circle {
            cx: 44.0 * s,
            cy: 190.0 * s,
            r: 19.0 * s,
            fill: df,
        },
        OverlayDrawCmd::Text {
            text: ctx.i18n.text("cc-clean-desktop"),
            x: 70.0 * s,
            y: 170.0 * s,
            w: 84.0 * s,
            h: 40.0 * s,
            color: ctx.fg,
            size_px: 12.0 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
    ]);
    push_desktop_clean_icon(44.0 * s, 190.0 * s, s * 0.90, di, cmds);

    let ah_on = ctx.guard.config.smart_autohide;
    let pv_on = ctx.guard.config.window_previews_enabled;
    for (cx, active, kind) in [(206.0_f32, ah_on, 0_u8), (290.0, pv_on, 1)] {
        let (cf, cb, gi) = active_circle_style(ctx, active);
        cmds.extend([
            OverlayDrawCmd::Circle {
                cx: cx * s,
                cy: 190.0 * s,
                r: 30.0 * s,
                fill: cf,
            },
            OverlayDrawCmd::StrokeCircle {
                cx: cx * s,
                cy: 190.0 * s,
                r: 29.5 * s,
                width: 1.0 * s,
                color: cb,
            },
        ]);
        if kind == 0 {
            push_autohide_icon(cx * s, 190.0 * s, s * 1.15, gi, cmds);
        } else {
            push_windows_preview_icon(cx * s, 190.0 * s, s * 1.15, gi, cmds);
        }
    }
}

fn push_sound_capsule(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    let (fill, border) = glass_fill(ctx);
    let track_x = 28.0 * s;
    let track_w = (CC_W_DIP - 56.0) * s;
    let fill_w = (track_w * ctx.volume).max(20.0 * s);
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: 14.0 * s,
            y: 230.0 * s,
            w: (CC_W_DIP - 28.0) * s,
            h: 62.0 * s,
            radius: 31.0 * s,
            fill,
            border,
        },
        OverlayDrawCmd::Text {
            text: ctx.i18n.text("cc-sound"),
            x: 30.0 * s,
            y: 237.0 * s,
            w: 160.0 * s,
            h: 18.0 * s,
            color: ctx.fg,
            size_px: 11.8 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: format!("{}%", (ctx.volume * 100.0).round() as i32),
            x: (CC_W_DIP - 94.0) * s,
            y: 237.0 * s,
            w: 64.0 * s,
            h: 18.0 * s,
            color: ctx.sub,
            size_px: 11.5 * s,
            bold: true,
            align: OverlayTextAlign::Right,
        },
        OverlayDrawCmd::RoundedPill {
            x: track_x,
            y: 260.0 * s,
            w: track_w,
            h: 18.0 * s,
            radius: 9.0 * s,
            fill: [1.0, 1.0, 1.0, 0.16 * ctx.alpha],
            border: [1.0, 1.0, 1.0, 0.14 * ctx.alpha],
        },
        OverlayDrawCmd::RoundedPill {
            x: track_x,
            y: 260.0 * s,
            w: fill_w,
            h: 18.0 * s,
            radius: 9.0 * s,
            fill: [0.97, 0.98, 1.0, 0.94 * ctx.alpha],
            border: [0.0; 4],
        },
    ]);
    push_speaker_icon(
        40.0 * s,
        269.0 * s,
        s * 0.72,
        ctx.volume,
        false,
        [0.10, 0.14, 0.22, ctx.alpha],
        cmds,
    );
}

fn push_bottom_circles(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    let (fill, border) = glass_fill(ctx);
    let centers = [48.0_f32, 128.0, 208.0, 288.0];
    for (idx, cx) in centers.into_iter().enumerate() {
        cmds.extend([
            OverlayDrawCmd::Circle {
                cx: cx * s,
                cy: 326.0 * s,
                r: 22.0 * s,
                fill,
            },
            OverlayDrawCmd::StrokeCircle {
                cx: cx * s,
                cy: 326.0 * s,
                r: 21.5 * s,
                width: 1.0 * s,
                color: border,
            },
        ]);
        match idx {
            0 => push_gear_icon(cx * s, 326.0 * s, s * 0.95, ctx.fg, cmds),
            1 => push_tray_chevron_icon(cx * s, 326.0 * s, s * 1.15, ctx.fg, cmds),
            2 => push_terminal_icon(cx * s, 326.0 * s, s * 1.05, ctx.fg, cmds),
            _ => push_desktop_clean_icon(cx * s, 326.0 * s, s * 0.95, ctx.fg, cmds),
        }
    }
}
