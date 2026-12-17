use config::ThemeConfig;
use core_types::MaterialKind;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::materials::IconDrawItem;
use render_engine::{
    DCompSurface, GpuDevice, MaterialFrameParams, MaterialUniforms, OverlayDrawCmd,
    OverlayTextAlign, PanelRenderEngine, RenderFrameRequest,
};

use crate::frame_render::RenderContext;
use crate::macos_icons::{
    push_battery_icon, push_cc_icon, push_search_icon, push_speaker_icon, push_tray_chevron_icon,
    push_wifi_icon,
};
use crate::top_bar::TopZone;

pub const FLOATING_SHADOW_PAD: f32 = 24.0;

pub struct GlassPanelParams<'a> {
    pub dcomp: &'a DCompSurface,
    pub capture: Option<&'a DesktopCaptureRoi>,
    pub theme: &'a ThemeConfig,
    pub material_override: Option<MaterialKind>,
    pub background_luma: f32,
    pub scale: f32,
    pub shadow_pad_dip: f32,
    pub corner_radius_dip: f32,
    pub squircle_power: f32,
    pub refraction_ior: f32,
    pub chromatic_aberration: f32,
    pub specular_strength: f32,
    pub tint_color: [f32; 4],
    pub rim_color: [f32; 4],
    pub size_k: f32,
    pub alpha: f32,
    pub time_sec: f32,
}

pub fn render_glass_panel(p: GlassPanelParams<'_>, rctx: &mut RenderContext) {
    render_glass_panel_with_icons(p, &[], &rctx.gpu, &mut rctx.render_engine);
}

pub fn render_glass_panel_with_icons(
    p: GlassPanelParams<'_>,
    icons: &[IconDrawItem<'_>],
    gpu: &GpuDevice,
    render_engine: &mut PanelRenderEngine,
) {
    let (sw, sh) = p.dcomp.size();
    let has_bg = p.capture.is_some_and(|c| c.has_valid_frame);
    let bg_srv = has_bg.then(|| p.capture.map(|c| c.srv())).flatten();
    let mut panel_theme = p.theme.clone();
    panel_theme.corner_radius = p.corner_radius_dip;
    if let Some(mat) = p.material_override {
        panel_theme.material = mat;
    }
    let margin = if p.shadow_pad_dip > 0.0 {
        p.shadow_pad_dip * p.scale
    } else if p.corner_radius_dip > 0.0 {
        2.0
    } else {
        0.0
    };
    let uniforms = MaterialUniforms {
        surface_size: [sw as f32, sh as f32],
        panel_center: [sw as f32 * 0.5, sh as f32 * 0.5],
        panel_half_size: [
            (sw as f32 * 0.5 - margin) * p.size_k,
            (sh as f32 * 0.5 - margin) * p.size_k,
        ],
        cursor_pos: [sw as f32 * 0.5, sh as f32 * 0.5],
        tint_color: p.tint_color,
        rim_color: p.rim_color,
        accent_color: p.theme.accent_color,
        corner_radius: p.corner_radius_dip * p.scale,
        squircle_power: p.squircle_power,
        refraction_ior: p.refraction_ior,
        chromatic_aberration: p.chromatic_aberration,
        specular_strength: p.specular_strength,
        background_luma: if has_bg { p.background_luma } else { -1.0 },
        dim_factor: p.alpha,
        time_sec: p.time_sec,
    };
    let frame_params = MaterialFrameParams {
        theme: panel_theme,
        uniforms,
    };
    PanelRenderEngine::render_frame(
        render_engine,
        &RenderFrameRequest {
            device: &gpu.device,
            context: &gpu.context,
            rtv: p.dcomp.rtv(),
            width: sw,
            height: sh,
            bg_srv,
            frame: &frame_params,
            icons,
            indicators: &[],
        },
    );
}

#[allow(clippy::too_many_arguments)]
pub fn push_top_bar_zone(
    zone: TopZone,
    x: f32,
    w: f32,
    h: f32,
    s: f32,
    fg: [f32; 4],
    clock_text: &str,
    layout_tag: &str,
    volume: f32,
    muted: bool,
    battery_pct: Option<u8>,
    net_connected: bool,
    tray_count: usize,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let cy = h * 0.5;
    match zone {
        TopZone::Clock => cmds.push(OverlayDrawCmd::Text {
            text: clock_text.to_owned(),
            x,
            y: 0.0,
            w,
            h,
            color: fg,
            size_px: 12.3 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        }),
        TopZone::Battery => {
            if let Some(pct) = battery_pct {
                push_battery_icon(x + 2.0 * s, cy, s, pct, fg, cmds);
            }
        }
        TopZone::Keyboard => cmds.extend([
            OverlayDrawCmd::RoundedPill {
                x: x + 4.0 * s,
                y: 6.5 * s,
                w: w - 8.0 * s,
                h: h - 13.0 * s,
                radius: 4.5 * s,
                fill: [fg[0], fg[1], fg[2], 0.14],
                border: [fg[0], fg[1], fg[2], 0.34],
            },
            OverlayDrawCmd::Text {
                text: layout_tag.to_owned(),
                x,
                y: 0.0,
                w,
                h,
                color: fg,
                size_px: 10.8 * s,
                bold: true,
                align: OverlayTextAlign::Center,
            },
        ]),
        TopZone::Volume => {
            push_speaker_icon(x + 14.0 * s, cy, s, volume, muted, fg, cmds);
            let txt = if muted {
                "0%".to_owned()
            } else {
                format!("{}%", (volume * 100.0).round() as i32)
            };
            cmds.push(OverlayDrawCmd::Text {
                text: txt,
                x: x + 22.0 * s,
                y: 0.0,
                w: w - 24.0 * s,
                h,
                color: fg,
                size_px: 11.5 * s,
                bold: false,
                align: OverlayTextAlign::Center,
            });
        }
        TopZone::Network => push_wifi_icon(x + w * 0.5, cy, s, net_connected, fg, cmds),
        TopZone::ControlCenter => push_cc_icon(x + w * 0.5, cy, s, fg, cmds),
        TopZone::Search => push_search_icon(x + w * 0.5, cy, s, fg, cmds),
        TopZone::Tray => push_tray_zone(x, w, h, s, fg, tray_count, cmds),
        TopZone::System | TopZone::File | TopZone::View | TopZone::Windows => {}
    }
}

fn push_tray_zone(
    x: f32,
    w: f32,
    h: f32,
    s: f32,
    fg: [f32; 4],
    tray_count: usize,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let cy = h * 0.5;
    if tray_count > 0 {
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: x + 2.0 * s,
            y: 5.5 * s,
            w: w - 4.0 * s,
            h: h - 11.0 * s,
            radius: 6.0 * s,
            fill: [fg[0], fg[1], fg[2], 0.12],
            border: [fg[0], fg[1], fg[2], 0.24],
        });
        push_tray_chevron_icon(x + 12.0 * s, cy, s, fg, cmds);
        cmds.push(OverlayDrawCmd::Text {
            text: tray_count.to_string(),
            x: x + 19.0 * s,
            y: 0.0,
            w: w - 22.0 * s,
            h,
            color: fg,
            size_px: 11.2 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        });
    } else {
        push_tray_chevron_icon(x + w * 0.5, cy, s, fg, cmds);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn push_top_bar_header(
    s: f32,
    sw: f32,
    sh: f32,
    bar_h_dip: f32,
    fg: [f32; 4],
    accent: [f32; 4],
    active_app: &str,
    hovered_bounds: Option<(f32, f32)>,
    menu_labels: &[(f32, f32, &str)],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    if let Some((x1, x2)) = hovered_bounds {
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: x1 * s,
            y: 3.0 * s,
            w: (x2 - x1) * s,
            h: (bar_h_dip - 6.0) * s,
            radius: 6.0 * s,
            fill: [1.0, 1.0, 1.0, 0.16],
            border: [0.0; 4],
        });
    }
    let app_w = (active_app.chars().take(18).count() as f32 * 7.6 + 18.0).clamp(64.0, 155.0);
    cmds.extend([
        OverlayDrawCmd::Text {
            text: "◆".to_owned(),
            x: 8.0 * s,
            y: 0.0,
            w: 28.0 * s,
            h: sh,
            color: [accent[0], accent[1], accent[2], 1.0],
            size_px: 15.0 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        },
        OverlayDrawCmd::Text {
            text: active_app.to_owned(),
            x: 42.0 * s,
            y: 0.0,
            w: app_w * s,
            h: sh,
            color: fg,
            size_px: 13.0 * s,
            bold: true,
            align: OverlayTextAlign::Left,
        },
        OverlayDrawCmd::Line {
            x1: 0.0,
            y1: sh - 0.5,
            x2: sw,
            y2: sh - 0.5,
            width: 1.0,
            color: [1.0, 1.0, 1.0, 0.16],
        },
    ]);
    for &(x1, x2, txt) in menu_labels {
        cmds.push(OverlayDrawCmd::Text {
            text: txt.to_owned(),
            x: x1 * s,
            y: 0.0,
            w: (x2 - x1) * s,
            h: sh,
            color: [fg[0], fg[1], fg[2], 0.88],
            size_px: 12.6 * s,
            bold: false,
            align: OverlayTextAlign::Center,
        });
    }
}

pub fn offset_overlay_cmds(cmds: &mut [OverlayDrawCmd], dx: f32, dy: f32) {
    if dx == 0.0 && dy == 0.0 {
        return;
    }
    for cmd in cmds {
        match cmd {
            OverlayDrawCmd::RoundedPill { x, y, .. }
            | OverlayDrawCmd::GradientPill { x, y, .. }
            | OverlayDrawCmd::Text { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
            OverlayDrawCmd::Circle { cx, cy, .. }
            | OverlayDrawCmd::StrokeCircle { cx, cy, .. }
            | OverlayDrawCmd::Arc { cx, cy, .. } => {
                *cx += dx;
                *cy += dy;
            }
            OverlayDrawCmd::Line { x1, y1, x2, y2, .. } => {
                *x1 += dx;
                *y1 += dy;
                *x2 += dx;
                *y2 += dy;
            }
        }
    }
}
