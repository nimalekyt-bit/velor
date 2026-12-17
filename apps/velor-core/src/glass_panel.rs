use config::ThemeConfig;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::{
    DCompSurface, MaterialFrameParams, MaterialUniforms, OverlayDrawCmd, OverlayTextAlign,
    PanelRenderEngine, RenderFrameRequest,
};

use crate::frame_render::RenderContext;
use crate::top_bar::TopZone;

pub struct GlassPanelParams<'a> {
    pub dcomp: &'a DCompSurface,
    pub capture: Option<&'a DesktopCaptureRoi>,
    pub theme: &'a ThemeConfig,
    pub background_luma: f32,
    pub scale: f32,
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
    let (sw, sh) = p.dcomp.size();
    let has_bg = p.capture.is_some_and(|c| c.has_valid_frame);
    let bg_srv = has_bg.then(|| p.capture.map(|c| c.srv())).flatten();
    let mut panel_theme = p.theme.clone();
    panel_theme.corner_radius = p.corner_radius_dip;
    let margin = if p.corner_radius_dip > 0.0 { 2.0 } else { 0.0 };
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
        &mut rctx.render_engine,
        &RenderFrameRequest {
            device: &rctx.gpu.device,
            context: &rctx.gpu.context,
            rtv: p.dcomp.rtv(),
            width: sw,
            height: sh,
            bg_srv,
            frame: &frame_params,
            icons: &[],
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
    accent: [f32; 4],
    clock_text: &str,
    layout_tag: &str,
    volume_text: &str,
    battery_pct: Option<u8>,
    net_connected: bool,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    match zone {
        TopZone::Clock => cmds.push(OverlayDrawCmd::Text {
            text: clock_text.to_owned(),
            x,
            y: 0.0,
            w,
            h,
            color: fg,
            size_px: 12.5 * s,
            bold: true,
            align: OverlayTextAlign::Center,
        }),
        TopZone::Battery => {
            if let Some(pct) = battery_pct {
                cmds.push(OverlayDrawCmd::Text {
                    text: format!("{pct}%"),
                    x,
                    y: 0.0,
                    w,
                    h,
                    color: fg,
                    size_px: 11.5 * s,
                    bold: false,
                    align: OverlayTextAlign::Center,
                });
            }
        }
        TopZone::Keyboard => cmds.extend([
            OverlayDrawCmd::RoundedPill {
                x: x + 3.0 * s,
                y: 6.0 * s,
                w: w - 6.0 * s,
                h: h - 12.0 * s,
                radius: 4.0 * s,
                fill: [fg[0], fg[1], fg[2], 0.12],
                border: [fg[0], fg[1], fg[2], 0.28],
            },
            OverlayDrawCmd::Text {
                text: layout_tag.to_owned(),
                x,
                y: 0.0,
                w,
                h,
                color: fg,
                size_px: 11.0 * s,
                bold: true,
                align: OverlayTextAlign::Center,
            },
        ]),
        TopZone::Volume => cmds.push(OverlayDrawCmd::Text {
            text: volume_text.to_owned(),
            x,
            y: 0.0,
            w,
            h,
            color: fg,
            size_px: 12.0 * s,
            bold: false,
            align: OverlayTextAlign::Center,
        }),
        _ => push_top_bar_icon_zone(zone, x, w, h, s, fg, accent, net_connected, cmds),
    }
}

#[allow(clippy::too_many_arguments)]
fn push_top_bar_icon_zone(
    zone: TopZone,
    x: f32,
    w: f32,
    h: f32,
    s: f32,
    fg: [f32; 4],
    accent: [f32; 4],
    net_connected: bool,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    match zone {
        TopZone::Network => cmds.push(OverlayDrawCmd::Circle {
            cx: x + w * 0.5,
            cy: h * 0.5,
            r: 4.2 * s,
            fill: if net_connected {
                accent
            } else {
                [0.95, 0.35, 0.35, 0.9]
            },
        }),
        TopZone::ControlCenter => cmds.extend([
            OverlayDrawCmd::RoundedPill {
                x: x + 6.0 * s,
                y: 8.5 * s,
                w: 15.0 * s,
                h: 5.5 * s,
                radius: 2.8 * s,
                fill: [fg[0], fg[1], fg[2], 0.35],
                border: fg,
            },
            OverlayDrawCmd::RoundedPill {
                x: x + 6.0 * s,
                y: 16.5 * s,
                w: 15.0 * s,
                h: 5.5 * s,
                radius: 2.8 * s,
                fill: accent,
                border: fg,
            },
        ]),
        TopZone::Search => cmds.extend([
            OverlayDrawCmd::Circle {
                cx: x + w * 0.45,
                cy: h * 0.45,
                r: 4.5 * s,
                fill: [fg[0], fg[1], fg[2], 0.25],
            },
            OverlayDrawCmd::Line {
                x1: x + w * 0.45 + 3.2 * s,
                y1: h * 0.45 + 3.2 * s,
                x2: x + w * 0.45 + 7.2 * s,
                y2: h * 0.45 + 7.2 * s,
                width: 1.8 * s,
                color: fg,
            },
        ]),
        _ => {}
    }
}
