pub(crate) mod news;
use core_types::TaskbarMode;
use i18n::I18nService;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::state::VelorAppState;

pub const WIN_W: f32 = 640.0;
pub const WIN_H: f32 = 506.0;
pub const STYLE_IDS: &[&str] = &[
    "liquid_glass_dark",
    "liquid_glass_light",
    "macos_frosted",
    "oled_stealth",
];

#[derive(Clone, Copy, Default)]
pub struct OnboardingHover {
    pub lights: bool,
    pub lang: Option<usize>,
    pub style: Option<usize>,
    pub mode: Option<usize>,
    pub cta: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn build_onboarding_cmds(
    s: f32,
    alpha: f32,
    dark: bool,
    hover: OnboardingHover,
    i18n: &I18nService,
    guard: &VelorAppState,
    highlight: f32,
) -> Vec<OverlayDrawCmd> {
    let fg = if dark {
        [0.97, 0.98, 1.0, alpha]
    } else {
        [0.09, 0.11, 0.15, alpha]
    };
    let sub = [fg[0], fg[1], fg[2], 0.66 * alpha];
    let mut cmds = Vec::with_capacity(96);

    close_button(s, alpha, hover.lights, &mut cmds);
    push_emblem(s, alpha, dark, &mut cmds);
    push_header_text(s, alpha, dark, fg, sub, i18n, &mut cmds);
    push_lang_section(s, alpha, dark, fg, sub, hover.lang, i18n, guard, &mut cmds);
    crate::onboarding_cards::push_style_section(
        s,
        alpha,
        dark,
        fg,
        sub,
        hover.style,
        i18n,
        guard,
        &mut cmds,
    );
    push_mode_section(s, alpha, dark, fg, sub, hover.mode, i18n, guard, &mut cmds);
    push_cta_button(s, alpha, highlight, i18n, &mut cmds);
    cmds
}

fn close_button(s: f32, alpha: f32, hover: bool, cmds: &mut Vec<OverlayDrawCmd>) {
    cmds.push(OverlayDrawCmd::Circle {
        cx: 24. * s,
        cy: 23. * s,
        r: if hover { 8. * s } else { 7. * s },
        fill: [1., 0.36, 0.32, alpha],
    });
    for d in [-3., 3.] {
        cmds.push(OverlayDrawCmd::Line {
            x1: 21. * s,
            y1: (23. + d) * s,
            x2: 27. * s,
            y2: (23. - d) * s,
            width: 1.4 * s,
            color: [0.34, 0.04, 0.06, alpha],
        });
    }
}

fn push_emblem(s: f32, alpha: f32, dark: bool, cmds: &mut Vec<OverlayDrawCmd>) {
    let cx = WIN_W * 0.5;
    let ex = cx - 28.0;
    let ey = 22.0;
    cmds.extend([
        OverlayDrawCmd::RadialGlow {
            cx: cx * s,
            cy: (ey + 28.0) * s,
            r: 65.0 * s,
            color: [0.06, 0.52, 1.0, (if dark { 0.46 } else { 0.25 }) * alpha],
        },
        OverlayDrawCmd::RoundedPill {
            x: ex * s,
            y: (ey + 4.0) * s,
            w: 56.0 * s,
            h: 56.0 * s,
            radius: 15.0 * s,
            fill: [0.0, 0.0, 0.0, 0.34 * alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: ex * s,
            y: ey * s,
            w: 56.0 * s,
            h: 56.0 * s,
            radius: 15.0 * s,
            fill: [0.05, 0.14, 0.30, 0.96 * alpha],
            border: [0.36, 0.78, 1.0, 0.65 * alpha],
        },
        OverlayDrawCmd::RoundedPill {
            x: (ex + 3.0) * s,
            y: (ey + 3.0) * s,
            w: 50.0 * s,
            h: 24.0 * s,
            radius: 11.0 * s,
            fill: [0.28, 0.68, 1.0, 0.20 * alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::Line {
            x1: (cx - 12.0) * s,
            y1: (ey + 18.0) * s,
            x2: cx * s,
            y2: (ey + 40.0) * s,
            width: 4.4 * s,
            color: [0.92, 0.98, 1.0, alpha],
        },
        OverlayDrawCmd::Line {
            x1: (cx + 12.0) * s,
            y1: (ey + 18.0) * s,
            x2: cx * s,
            y2: (ey + 40.0) * s,
            width: 4.4 * s,
            color: [0.50, 0.88, 1.0, alpha],
        },
    ]);
}

fn push_header_text(
    s: f32,
    alpha: f32,
    dark: bool,
    fg: [f32; 4],
    sub: [f32; 4],
    i18n: &I18nService,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    cmds.extend([
        OverlayDrawCmd::Text {
            text: i18n.text("onboarding-title"),
            x: 36.0 * s,
            y: 88.0 * s,
            w: (WIN_W - 72.0) * s,
            h: 32.0 * s,
            color: fg,
            size_px: 23.0 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        },
        OverlayDrawCmd::Text {
            text: i18n.text("onboarding-subtitle"),
            x: 36.0 * s,
            y: 120.0 * s,
            w: (WIN_W - 72.0) * s,
            h: 22.0 * s,
            color: sub,
            size_px: 12.6 * s,
            bold: false,
            align: OverlayTextAlign::Center,
        },
        OverlayDrawCmd::RoundedPill {
            x: (WIN_W - 144.0) * s,
            y: 15.0 * s,
            w: 126.0 * s,
            h: 20.0 * s,
            radius: 10.0 * s,
            fill: [1.0, 1.0, 1.0, (if dark { 0.08 } else { 0.55 }) * alpha],
            border: [1.0, 1.0, 1.0, 0.14 * alpha],
        },
        OverlayDrawCmd::Text {
            text: format!("Velor {}", env!("CARGO_PKG_VERSION")),
            x: (WIN_W - 144.0) * s,
            y: 15.0 * s,
            w: 126.0 * s,
            h: 20.0 * s,
            color: sub,
            size_px: 10.0 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        },
    ]);
}

#[allow(clippy::too_many_arguments)]
fn push_lang_section(
    s: f32,
    alpha: f32,
    dark: bool,
    fg: [f32; 4],
    sub: [f32; 4],
    hovered: Option<usize>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let x0 = 36.0;
    let w = WIN_W - 72.0;
    let track_bg = if dark {
        [1.0, 1.0, 1.0, 0.07 * alpha]
    } else {
        [0.0, 0.0, 0.0, 0.06 * alpha]
    };
    cmds.extend([
        OverlayDrawCmd::Text {
            text: i18n.text("onboarding-lang-label"),
            x: x0 * s,
            y: 152.0 * s,
            w: w * s,
            h: 18.0 * s,
            color: sub,
            size_px: 11.4 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::RoundedPill {
            x: x0 * s,
            y: 172.0 * s,
            w: w * s,
            h: 36.0 * s,
            radius: 10.0 * s,
            fill: track_bg,
            border: [1.0, 1.0, 1.0, (if dark { 0.10 } else { 0.25 }) * alpha],
        },
    ]);
    let cell = w / 3.0;
    for (i, (label, code)) in [("Русский", "ru"), ("English", "en"), ("Auto", "auto")]
        .iter()
        .enumerate()
    {
        let active = guard.config.locale == *code;
        let is_hov = hovered == Some(i) && !active;
        let cx = x0 + i as f32 * cell + 3.0;
        let fill = if active {
            [0.04, 0.48, 1.0, 0.96 * alpha]
        } else {
            [1.0, 1.0, 1.0, (if dark { 0.11 } else { 0.48 }) * alpha]
        };
        if active || is_hov {
            let border = if active {
                [1.0, 1.0, 1.0, 0.26 * alpha]
            } else {
                [0.0; 4]
            };
            cmds.push(OverlayDrawCmd::RoundedPill {
                x: cx * s,
                y: 175.0 * s,
                w: (cell - 6.0) * s,
                h: 30.0 * s,
                radius: 7.5 * s,
                fill,
                border,
            });
        }
        cmds.push(OverlayDrawCmd::Text {
            text: (*label).to_owned(),
            x: cx * s,
            y: 175.0 * s,
            w: (cell - 6.0) * s,
            h: 30.0 * s,
            color: if active { [1.0, 1.0, 1.0, alpha] } else { fg },
            size_px: 12.4 * s,
            bold: active,
            align: OverlayTextAlign::Center,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn push_mode_section(
    s: f32,
    alpha: f32,
    dark: bool,
    fg: [f32; 4],
    sub: [f32; 4],
    hovered: Option<usize>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    cmds.push(OverlayDrawCmd::Text {
        text: i18n.text("onboarding-taskbar-label"),
        x: 36.0 * s,
        y: 342.0 * s,
        w: (WIN_W - 72.0) * s,
        h: 18.0 * s,
        color: sub,
        size_px: 11.4 * s,
        bold: true,
        align: OverlayTextAlign::Left,
    });
    let cw = (WIN_W - 84.0) * 0.5;
    let cards = [
        (
            i18n.text("onboarding-replace-title"),
            if i18n.active_locale().starts_with("ru") {
                "При выходе вернётся панель Windows"
            } else {
                "The Windows taskbar returns on exit"
            }
            .to_owned(),
            TaskbarMode::ReplaceWindows,
        ),
        (
            i18n.text("onboarding-keep-title"),
            if i18n.active_locale().starts_with("ru") {
                "Док работает рядом с панелью"
            } else {
                "Use the dock alongside the taskbar"
            }
            .to_owned(),
            TaskbarMode::KeepWindows,
        ),
    ];
    for (i, (title, desc, mode)) in cards.into_iter().enumerate() {
        let active = guard.config.taskbar_mode == mode;
        let x = 36.0 + i as f32 * (cw + 12.0);
        push_mode_card(
            x,
            364.0,
            cw,
            &title,
            &desc,
            active,
            hovered == Some(i),
            dark,
            s,
            alpha,
            fg,
            sub,
            cmds,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn push_mode_card(
    x: f32,
    y: f32,
    cw: f32,
    title: &str,
    desc: &str,
    active: bool,
    hovered: bool,
    dark: bool,
    s: f32,
    alpha: f32,
    fg: [f32; 4],
    sub: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let fill = if active {
        [0.04, 0.44, 0.96, (if dark { 0.24 } else { 0.14 }) * alpha]
    } else if hovered {
        [1.0, 1.0, 1.0, (if dark { 0.11 } else { 0.55 }) * alpha]
    } else {
        [1.0, 1.0, 1.0, (if dark { 0.06 } else { 0.42 }) * alpha]
    };
    let border = if active {
        [0.18, 0.60, 1.0, 0.92 * alpha]
    } else {
        [1.0, 1.0, 1.0, (if dark { 0.12 } else { 0.26 }) * alpha]
    };
    let inner_col = if active {
        [1.0, 1.0, 1.0, alpha]
    } else if dark {
        [0.12, 0.14, 0.20, 0.9 * alpha]
    } else {
        [0.94, 0.96, 0.99, 0.9 * alpha]
    };
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: x * s,
            y: y * s,
            w: cw * s,
            h: 58.0 * s,
            radius: 12.0 * s,
            fill,
            border,
        },
        OverlayDrawCmd::Circle {
            cx: (x + 22.0) * s,
            cy: (y + 29.0) * s,
            r: 8.5 * s,
            fill: if active {
                [0.04, 0.48, 1.0, alpha]
            } else {
                [1.0, 1.0, 1.0, (if dark { 0.14 } else { 0.20 }) * alpha]
            },
        },
        OverlayDrawCmd::Circle {
            cx: (x + 22.0) * s,
            cy: (y + 29.0) * s,
            r: (if active { 3.4 } else { 6.2 }) * s,
            fill: inner_col,
        },
        OverlayDrawCmd::Text {
            text: title.to_owned(),
            x: (x + 40.0) * s,
            y: (y + 10.0) * s,
            w: (cw - 50.0) * s,
            h: 20.0 * s,
            color: fg,
            size_px: 12.2 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: desc.to_owned(),
            x: (x + 40.0) * s,
            y: (y + 30.0) * s,
            w: (cw - 50.0) * s,
            h: 18.0 * s,
            color: sub,
            size_px: 10.4 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
    ]);
}

fn push_cta_button(
    s: f32,
    alpha: f32,
    highlight: f32,
    i18n: &I18nService,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let bw = 264.0;
    let bx = (WIN_W - bw) * 0.5;
    let by = 440.0;
    let fill = [0.07 + 0.06 * highlight, 0.48 + 0.12 * highlight, 1., alpha];
    cmds.extend([
        OverlayDrawCmd::RoundedPill {
            x: bx * s,
            y: (by + 4.0) * s,
            w: bw * s,
            h: 44.0 * s,
            radius: 13.0 * s,
            fill: [0.02, 0.34, 0.86, 0.38 * alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::GradientPill {
            x: bx * s,
            y: by * s,
            w: bw * s,
            h: 44.0 * s,
            radius: 13.0 * s,
            top: fill,
            bottom: [0.05, 0.31 + 0.08 * highlight, 0.81, alpha],
            border: [0.64, 0.86, 1.0, 0.46 * alpha],
        },
        OverlayDrawCmd::Line {
            x1: (bx + 18.0) * s,
            y1: (by + 1.5) * s,
            x2: (bx + bw - 18.0) * s,
            y2: (by + 1.5) * s,
            width: 1.0,
            color: [1.0, 1.0, 1.0, 0.45 * alpha],
        },
        OverlayDrawCmd::Text {
            text: i18n.text("onboarding-start"),
            x: bx * s,
            y: by * s,
            w: bw * s,
            h: 44.0 * s,
            color: [1.0, 1.0, 1.0, alpha],
            size_px: 14.2 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        },
    ]);
}
