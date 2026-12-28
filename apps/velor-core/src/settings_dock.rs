use core_types::{DockPosition, LayoutMode, TaskbarMode};
use i18n::I18nService;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::settings_controls::{
    CONTENT_W, CONTENT_X, ControlAction, ControlRegion, ThemePalette, push_group_toggle,
    push_grouped_card, push_heading, push_row_divider, push_section_label, push_slider,
};
use crate::state::VelorAppState;

pub fn build_dock_tab(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    push_heading(i18n.text("settings-tab-dock"), 12.0, p, cmds);
    push_section_label(i18n.text("settings-dock-section"), 64.0, p, cmds);
    push_grouped_card(88.0, 198.0, p, cmds);
    build_dock_sliders(p, i18n, guard, cmds, hits);
    push_row_divider(152.0, p, cmds);
    push_popup_row(
        i18n.text("settings-dock-pos-row"),
        pos_label(i18n, guard.config.position),
        152.0,
        40.0,
        ControlAction::CyclePosition,
        p,
        cmds,
        hits,
    );
    push_row_divider(192.0, p, cmds);
    push_popup_row(
        i18n.text("settings-dock-layout-row"),
        layout_label(i18n, guard.config.layout),
        192.0,
        40.0,
        ControlAction::CycleLayout,
        p,
        cmds,
        hits,
    );
    push_row_divider(232.0, p, cmds);
    let sp_ratio = ((guard.config.icon_spacing_dip - 2.0) / 14.0).clamp(0.0, 1.0);
    push_slider(
        i18n.text("settings-spacing"),
        format!("{:.0} px", guard.config.icon_spacing_dip),
        237.0,
        sp_ratio,
        ControlAction::SliderSpacing,
        p,
        cmds,
        hits,
    );
    build_dock_toggles(p, i18n, guard, cmds, hits);
}

fn pos_label(i18n: &I18nService, pos: DockPosition) -> String {
    match pos {
        DockPosition::Bottom => i18n.text("pos-bottom"),
        DockPosition::Top => i18n.text("pos-top"),
        DockPosition::Left => i18n.text("pos-left"),
        DockPosition::Right => i18n.text("pos-right"),
    }
}

fn layout_label(i18n: &I18nService, layout: LayoutMode) -> String {
    match layout {
        LayoutMode::DualBar => i18n.text("layout-short-dual-bar"),
        LayoutMode::FloatingDock => i18n.text("layout-short-floating-dock"),
        LayoutMode::FullTaskbar => i18n.text("layout-short-full-taskbar"),
        LayoutMode::SplitIslands => i18n.text("layout-short-split-islands"),
    }
}

fn build_dock_toggles(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    push_grouped_card(298.0, 168.0, p, cmds);
    push_group_toggle(
        i18n.text("cc-replace-taskbar"),
        guard.config.taskbar_mode == TaskbarMode::ReplaceWindows,
        298.0,
        42.0,
        ControlAction::ToggleReplaceTaskbar,
        p,
        cmds,
        hits,
    );
    push_row_divider(340.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-smart-autohide"),
        guard.config.smart_autohide,
        340.0,
        42.0,
        ControlAction::ToggleSmartAutoHide,
        p,
        cmds,
        hits,
    );
    push_row_divider(382.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-window-previews"),
        guard.config.window_previews_enabled,
        382.0,
        42.0,
        ControlAction::ToggleWindowPreviews,
        p,
        cmds,
        hits,
    );
    push_row_divider(424.0, p, cmds);
    push_group_toggle(
        i18n.text("settings-topbar-transparent"),
        guard.config.top_bar_transparent,
        424.0,
        42.0,
        ControlAction::ToggleTopBarTransparent,
        p,
        cmds,
        hits,
    );
    crate::settings_controls::push_section_label(i18n.text("ind-heading"), 478.0, p, cmds);
    crate::settings_previews::push_desc_text(i18n.text("ind-desc"), 497.0, p, cmds);
    crate::settings_previews::push_indicator_preview_cards(
        520.0,
        guard.config.indicator_style,
        i18n,
        p,
        cmds,
        hits,
    );
}

fn build_dock_sliders(
    p: ThemePalette<'_>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let icon_ratio = ((guard.config.icon_size_dip - 36.0) / 32.0).clamp(0.0, 1.0);
    let mag_ratio = ((guard.config.magnification_scale - 1.0) / 0.8).clamp(0.0, 1.0);
    push_half_slider(
        i18n.text("settings-icon-size"),
        i18n.text("settings-size-small"),
        i18n.text("settings-size-large"),
        CONTENT_X + 16.0,
        94.0,
        238.0,
        icon_ratio,
        ControlAction::SliderIconSize,
        p,
        cmds,
        hits,
    );
    push_half_slider(
        i18n.text("settings-magnification"),
        i18n.text("settings-mag-off"),
        i18n.text("settings-size-large"),
        CONTENT_X + 274.0,
        94.0,
        238.0,
        mag_ratio,
        ControlAction::SliderMag,
        p,
        cmds,
        hits,
    );
}

#[allow(clippy::too_many_arguments)]
fn push_half_slider(
    label: String,
    left_cap: String,
    right_cap: String,
    x: f32,
    y: f32,
    w: f32,
    ratio: f32,
    action: ControlAction,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    let fill_w = (w * ratio).max(9.0);
    let track_col = if p.dark {
        [1.0, 1.0, 1.0, 0.18 * p.alpha]
    } else {
        [0.0, 0.0, 0.0, 0.12 * p.alpha]
    };
    let thumb_cx = (x + fill_w).clamp(x + 9.0, x + w - 9.0);
    cmds.extend([
        OverlayDrawCmd::Text {
            text: label,
            x: x * s,
            y: y * s,
            w: w * s,
            h: 18.0 * s,
            color: p.fg,
            size_px: 12.2 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::RoundedPill {
            x: x * s,
            y: (y + 24.0) * s,
            w: w * s,
            h: 4.5 * s,
            radius: 2.25 * s,
            fill: track_col,
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: x * s,
            y: (y + 24.0) * s,
            w: fill_w * s,
            h: 4.5 * s,
            radius: 2.25 * s,
            fill: [0.04, 0.48, 1.00, p.alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: (thumb_cx - 9.0) * s,
            y: (y + 21.2) * s,
            w: 18.0 * s,
            h: 12.5 * s,
            radius: 6.25 * s,
            fill: [0.0, 0.0, 0.0, 0.22 * p.alpha],
            border: [0.0; 4],
        },
        OverlayDrawCmd::RoundedPill {
            x: (thumb_cx - 9.0) * s,
            y: (y + 20.0) * s,
            w: 18.0 * s,
            h: 12.5 * s,
            radius: 6.25 * s,
            fill: [1.0, 1.0, 1.0, p.alpha],
            border: [0.0, 0.0, 0.0, 0.16 * p.alpha],
        },
    ]);
    push_slider_ticks(x, y, w, &left_cap, &right_cap, p, cmds);
    hits.push(ControlRegion {
        x,
        y: y + 12.0,
        w,
        h: 34.0,
        action,
    });
}

fn push_slider_ticks(
    x: f32,
    y: f32,
    w: f32,
    left_cap: &str,
    right_cap: &str,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let s = p.s;
    let tick_col = [p.sub[0], p.sub[1], p.sub[2], 0.28 * p.alpha];
    cmds.extend([
        OverlayDrawCmd::Text {
            text: left_cap.to_owned(),
            x: x * s,
            y: (y + 37.0) * s,
            w: (w * 0.5) * s,
            h: 14.0 * s,
            color: p.sub,
            size_px: 10.4 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: right_cap.to_owned(),
            x: (x + w * 0.5) * s,
            y: (y + 37.0) * s,
            w: (w * 0.5) * s,
            h: 14.0 * s,
            color: p.sub,
            size_px: 10.4 * s,
            bold: false,
            align: OverlayTextAlign::Right,
        },
    ]);
    for step in 0..=4 {
        let tx = (x + 9.0 + (w - 18.0) * (step as f32 / 4.0)) * s;
        cmds.push(OverlayDrawCmd::Line {
            x1: tx,
            y1: (y + 30.0) * s,
            x2: tx,
            y2: (y + 33.5) * s,
            width: 1.0,
            color: tick_col,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn push_popup_row(
    label: String,
    val: String,
    y: f32,
    row_h: f32,
    action: ControlAction,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let s = p.s;
    let chev_bg = if p.dark {
        [1.0, 1.0, 1.0, 0.12 * p.alpha]
    } else {
        [0.0, 0.0, 0.0, 0.06 * p.alpha]
    };
    cmds.extend([
        OverlayDrawCmd::Text {
            text: label,
            x: (CONTENT_X + 16.0) * s,
            y: y * s,
            w: (CONTENT_W - 180.0) * s,
            h: row_h * s,
            color: p.fg,
            size_px: 12.8 * s,
            bold: false,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Text {
            text: val,
            x: (CONTENT_X + CONTENT_W - 170.0) * s,
            y: y * s,
            w: 130.0 * s,
            h: row_h * s,
            color: p.sub,
            size_px: 12.4 * s,
            bold: false,
            align: OverlayTextAlign::Right,
        },
        OverlayDrawCmd::RoundedPill {
            x: (CONTENT_X + CONTENT_W - 32.0) * s,
            y: (y + (row_h - 18.0) * 0.5) * s,
            w: 16.0 * s,
            h: 18.0 * s,
            radius: 5.0 * s,
            fill: chev_bg,
            border: [0.0; 4],
        },
        OverlayDrawCmd::Line {
            x1: (CONTENT_X + CONTENT_W - 27.0) * s,
            y1: (y + row_h * 0.5 - 2.0) * s,
            x2: (CONTENT_X + CONTENT_W - 24.0) * s,
            y2: (y + row_h * 0.5 - 5.0) * s,
            width: 1.45 * s,
            color: p.fg,
        },
        OverlayDrawCmd::Line {
            x1: (CONTENT_X + CONTENT_W - 24.0) * s,
            y1: (y + row_h * 0.5 - 5.0) * s,
            x2: (CONTENT_X + CONTENT_W - 21.0) * s,
            y2: (y + row_h * 0.5 - 2.0) * s,
            width: 1.45 * s,
            color: p.fg,
        },
        OverlayDrawCmd::Line {
            x1: (CONTENT_X + CONTENT_W - 27.0) * s,
            y1: (y + row_h * 0.5 + 2.0) * s,
            x2: (CONTENT_X + CONTENT_W - 24.0) * s,
            y2: (y + row_h * 0.5 + 5.0) * s,
            width: 1.45 * s,
            color: p.fg,
        },
        OverlayDrawCmd::Line {
            x1: (CONTENT_X + CONTENT_W - 24.0) * s,
            y1: (y + row_h * 0.5 + 5.0) * s,
            x2: (CONTENT_X + CONTENT_W - 21.0) * s,
            y2: (y + row_h * 0.5 + 2.0) * s,
            width: 1.45 * s,
            color: p.fg,
        },
    ]);
    hits.push(ControlRegion {
        x: CONTENT_X,
        y,
        w: CONTENT_W,
        h: row_h,
        action,
    });
}
