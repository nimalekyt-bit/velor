use config::ThemeConfig;
use core_types::TaskbarMode;
use i18n::I18nService;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::macos_icons::{
    push_desktop_clean_icon, push_dock_bar_icon, push_gear_icon, push_shield_icon,
    push_speaker_icon, push_wifi_icon,
};
use crate::state::VelorAppState;

pub const CC_W_DIP: f32 = 328.0;
pub const CC_H_DIP: f32 = 294.0;

pub struct CcDrawCtx<'a> {
    pub s: f32,
    pub alpha: f32,
    pub card: [f32; 4],
    pub border: [f32; 4],
    pub ac: [f32; 4],
    pub fg: [f32; 4],
    pub sub: [f32; 4],
    pub net_online: bool,
    pub desktop_hidden: bool,
    pub settings_hovered: bool,
    pub volume: f32,
    pub i18n: &'a I18nService,
    pub guard: &'a VelorAppState,
    pub theme: &'a ThemeConfig,
}

pub fn build_control_center_cmds(ctx: &CcDrawCtx<'_>) -> Vec<OverlayDrawCmd> {
    let mut cmds = Vec::new();
    push_left_bento(ctx, &mut cmds);
    push_right_bento(ctx, &mut cmds);
    push_sound_module(ctx, &mut cmds);
    push_footer_row(ctx, &mut cmds);
    cmds
}

fn push_left_bento(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    let div = [1.0, 1.0, 1.0, 0.06 * ctx.alpha];
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: 14.0 * s,
            y: 14.0 * s,
            w: 146.0 * s,
            h: 144.0 * s,
            radius: 15.0 * s,
            fill: ctx.card,
            border: ctx.border,
        },
        OverlayDrawCmd::Line {
            x1: 26.0 * s,
            y1: 62.0 * s,
            x2: 148.0 * s,
            y2: 62.0 * s,
            width: 1.0,
            color: div,
        },
        OverlayDrawCmd::Line {
            x1: 26.0 * s,
            y1: 110.0 * s,
            x2: 148.0 * s,
            y2: 110.0 * s,
            width: 1.0,
            color: div,
        },
    ]);
    let rep = ctx.guard.config.taskbar_mode == TaskbarMode::ReplaceWindows;
    let rows = [
        (
            38.0,
            ctx.net_online,
            ctx.i18n.text("cc-network"),
            ctx.i18n.text(if ctx.net_online {
                "cc-online"
            } else {
                "cc-offline"
            }),
        ),
        (
            86.0,
            ctx.guard.config.game_guard.enabled,
            ctx.i18n.text("cc-game-guard"),
            ctx.i18n.text(if ctx.guard.config.game_guard.enabled {
                "cc-active"
            } else {
                "cc-off"
            }),
        ),
        (
            134.0,
            rep,
            ctx.i18n.text("cc-taskbar-short"),
            ctx.i18n.text(if rep { "cc-hidden" } else { "cc-shown" }),
        ),
    ];
    for (cy, active, title, status) in rows {
        push_left_row(ctx, cy, active, title, status, cmds);
    }
    push_wifi_icon(36.0 * s, 38.0 * s, s * 0.84, ctx.net_online, ctx.fg, cmds);
    push_shield_icon(36.0 * s, 86.0 * s, s * 0.90, ctx.fg, cmds);
    push_dock_bar_icon(36.0 * s, 134.0 * s, s * 0.88, ctx.fg, cmds);
}

fn push_left_row(
    ctx: &CcDrawCtx<'_>,
    cy: f32,
    active: bool,
    title: String,
    status: String,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let s = ctx.s;
    let fill = if active {
        ctx.ac
    } else {
        [1.0, 1.0, 1.0, 0.14 * ctx.alpha]
    };
    cmds.extend([
        OverlayDrawCmd::Circle {
            cx: 36.0 * s,
            cy: cy * s,
            r: 13.5 * s,
            fill,
        },
        OverlayDrawCmd::Text {
            text: title,
            x: 56.0 * s,
            y: (cy - 15.0) * s,
            w: 96.0 * s,
            h: 16.0 * s,
            color: ctx.fg,
            size_px: 12.0 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: status,
            x: 56.0 * s,
            y: (cy + 1.0) * s,
            w: 96.0 * s,
            h: 14.0 * s,
            color: ctx.sub,
            size_px: 10.8 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
    ]);
}

fn push_right_bento(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    push_right_tile(
        ctx,
        14.0,
        ctx.ac,
        ctx.i18n.text("menu-theme"),
        ctx.theme.name.clone(),
        cmds,
    );
    let desk_fill = if ctx.desktop_hidden {
        ctx.ac
    } else {
        [1.0, 1.0, 1.0, 0.14 * ctx.alpha]
    };
    push_right_tile(
        ctx,
        90.0,
        desk_fill,
        ctx.i18n.text("cc-clean-desktop"),
        ctx.i18n.text(if ctx.desktop_hidden {
            "cc-active"
        } else {
            "cc-off"
        }),
        cmds,
    );
    push_desktop_clean_icon(190.0 * s, 124.0 * s, s * 0.88, ctx.fg, cmds);
}

fn push_right_tile(
    ctx: &CcDrawCtx<'_>,
    y: f32,
    circle_fill: [f32; 4],
    title: String,
    subtitle: String,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let s = ctx.s;
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: 168.0 * s,
            y: y * s,
            w: 146.0 * s,
            h: 68.0 * s,
            radius: 15.0 * s,
            fill: ctx.card,
            border: ctx.border,
        },
        OverlayDrawCmd::Circle {
            cx: 190.0 * s,
            cy: (y + 34.0) * s,
            r: 13.5 * s,
            fill: circle_fill,
        },
        OverlayDrawCmd::Text {
            text: title,
            x: 210.0 * s,
            y: (y + 18.0) * s,
            w: 96.0 * s,
            h: 16.0 * s,
            color: ctx.fg,
            size_px: 12.0 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: subtitle,
            x: 210.0 * s,
            y: (y + 35.0) * s,
            w: 96.0 * s,
            h: 15.0 * s,
            color: ctx.sub,
            size_px: 10.8 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
    ]);
}

fn push_sound_module(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    let track_w = (CC_W_DIP - 52.0) * s;
    let fill_w = (track_w * ctx.volume).max(20.0 * s);
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: 14.0 * s,
            y: 166.0 * s,
            w: (CC_W_DIP - 28.0) * s,
            h: 68.0 * s,
            radius: 15.0 * s,
            fill: ctx.card,
            border: ctx.border,
        },
        OverlayDrawCmd::Text {
            text: ctx.i18n.text("cc-sound"),
            x: 26.0 * s,
            y: 173.0 * s,
            w: 160.0 * s,
            h: 18.0 * s,
            color: ctx.fg,
            size_px: 12.0 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: format!("{}%", (ctx.volume * 100.0).round() as i32),
            x: (CC_W_DIP - 90.0) * s,
            y: 173.0 * s,
            w: 64.0 * s,
            h: 18.0 * s,
            color: ctx.sub,
            size_px: 11.5 * s,
            bold: true,
            align: OverlayTextAlign::Right,
        },
        OverlayDrawCmd::RoundedPill {
            x: 26.0 * s,
            y: 199.0 * s,
            w: track_w,
            h: 20.0 * s,
            radius: 10.0 * s,
            fill: [1.0, 1.0, 1.0, 0.14 * ctx.alpha],
            border: [1.0, 1.0, 1.0, 0.10 * ctx.alpha],
        },
        OverlayDrawCmd::RoundedPill {
            x: 26.0 * s,
            y: 199.0 * s,
            w: fill_w,
            h: 20.0 * s,
            radius: 10.0 * s,
            fill: [0.96, 0.98, 1.0, 0.92 * ctx.alpha],
            border: [0.0; 4],
        },
    ]);
    push_speaker_icon(
        38.0 * s,
        209.0 * s,
        s * 0.72,
        ctx.volume,
        false,
        [0.10, 0.12, 0.18, ctx.alpha],
        cmds,
    );
}

fn push_footer_row(ctx: &CcDrawCtx<'_>, cmds: &mut Vec<OverlayDrawCmd>) {
    let s = ctx.s;
    if ctx.settings_hovered {
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: 14.0 * s,
            y: 244.0 * s,
            w: (CC_W_DIP - 28.0) * s,
            h: 36.0 * s,
            radius: 11.0 * s,
            fill: [1.0, 1.0, 1.0, 0.12 * ctx.alpha],
            border: [0.0; 4],
        });
    }
    push_gear_icon(34.0 * s, 262.0 * s, s * 0.85, ctx.fg, cmds);
    cmds.push(OverlayDrawCmd::Text {
        text: ctx.i18n.text("menu-settings"),
        x: 50.0 * s,
        y: 244.0 * s,
        w: (CC_W_DIP - 74.0) * s,
        h: 36.0 * s,
        color: ctx.fg,
        size_px: 12.5 * s,
        bold: true,
        align: OverlayTextAlign::Left,
    });
}
