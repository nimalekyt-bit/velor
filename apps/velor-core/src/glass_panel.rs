use config::ThemeConfig;
use core_types::MaterialKind;
use physics::{Spring, SpringParams};
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::materials::IconDrawItem;
use render_engine::{
    DCompSurface, GpuDevice, MaterialFrameParams, MaterialUniforms, OverlayDrawCmd,
    OverlayTextAlign, PanelRenderEngine, RenderFrameRequest,
};

use crate::frame_render::RenderContext;
use crate::macos_icons::{
    push_battery_icon, push_cc_icon, push_search_icon, push_speaker_icon, push_tray_chevron_icon,
    push_velor_logo, push_wifi_icon,
};
use crate::top_bar::TopZone;

pub const FLOATING_SHADOW_PAD: f32 = 24.0;

pub struct HoverPillSpring {
    x1: Spring,
    x2: Spring,
    alpha: Spring,
    init: bool,
}

impl HoverPillSpring {
    #[must_use]
    pub fn new() -> Self {
        Self {
            x1: Spring::new(0.0),
            x2: Spring::new(0.0),
            alpha: Spring::new(0.0),
            init: false,
        }
    }

    pub fn set_target(&mut self, bounds: Option<(f32, f32)>) {
        if let Some((a, b)) = bounds {
            if !self.init || self.alpha.value < 0.04 {
                self.x1 = Spring::new(a);
                self.x2 = Spring::new(b);
                self.init = true;
            } else {
                self.x1.set_target(a);
                self.x2.set_target(b);
            }
            self.alpha.set_target(1.0);
        } else {
            self.alpha.set_target(0.0);
        }
    }

    pub fn step(&mut self, dt: f32) -> bool {
        let glide = SpringParams {
            stiffness: crate::tokens::SPRING_K,
            damping: crate::tokens::SPRING_D,
        };
        let fade = SpringParams {
            stiffness: 300.0,
            damping: 26.0,
        };
        let mut active = self.alpha.step(dt, fade);
        if self.init {
            active |= self.x1.step(dt, glide);
            active |= self.x2.step(dt, glide);
            if self.alpha.value < 0.02 && self.alpha.target < 0.01 {
                self.init = false;
            }
        }
        active
    }

    #[must_use]
    pub fn current(&self) -> Option<(f32, f32, f32)> {
        let a = self.alpha.value.clamp(0.0, 1.0);
        (self.init && a > 0.03).then_some((self.x1.value, self.x2.value, a))
    }
}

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
    render_panel(p, icons, gpu, render_engine, Default::default());
}

pub fn render_header(
    p: GlassPanelParams<'_>,
    rctx: &mut RenderContext,
    guard: &crate::state::VelorAppState,
) {
    render_panel(
        p,
        &[],
        &rctx.gpu,
        &mut rctx.render_engine,
        crate::frame_render::resonance::parameters(guard, true),
    );
}

fn render_panel(
    p: GlassPanelParams<'_>,
    icons: &[IconDrawItem<'_>],
    gpu: &GpuDevice,
    render_engine: &mut PanelRenderEngine,
    resonance: [[f32; 4]; 4],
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
        tint_color: [
            p.tint_color[0],
            p.tint_color[1],
            p.tint_color[2],
            (p.tint_color[3] * p.theme.opacity_scale).clamp(0.0, 1.0),
        ],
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
        resonance,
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
            bg_generation: p.capture.map_or(0, |c| c.generation),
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
                x: x + 3.0 * s,
                y: 5.5 * s,
                w: w - 6.0 * s,
                h: h - 11.0 * s,
                radius: 4.5 * s,
                fill: [fg[0], fg[1], fg[2], 0.11],
                border: [0.0; 4],
            },
            OverlayDrawCmd::Text {
                text: layout_tag.to_owned(),
                x,
                y: 0.0,
                w,
                h,
                color: fg,
                size_px: 10.5 * s,
                bold: true,
                align: OverlayTextAlign::Center,
            },
        ]),
        TopZone::Volume => push_speaker_icon(x + w * 0.5, cy, s, volume, muted, fg, cmds),
        TopZone::Network => push_wifi_icon(x + w * 0.5, cy, s, net_connected, fg, cmds),
        TopZone::ControlCenter => push_cc_icon(x + w * 0.5, cy, s, fg, cmds),
        TopZone::Search => push_search_icon(x + w * 0.5, cy, s, fg, cmds),
        TopZone::Tray => push_tray_zone(x, w, h, s, fg, tray_count, cmds),
        TopZone::System
        | TopZone::File
        | TopZone::View
        | TopZone::Windows
        | TopZone::Desktops
        | TopZone::Notifications
        | TopZone::Widget => {}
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
        push_tray_chevron_icon(x + 10.5 * s, cy, s, fg, cmds);
        cmds.push(OverlayDrawCmd::Text {
            text: tray_count.to_string(),
            x: x + 16.0 * s,
            y: 0.0,
            w: w - 18.0 * s,
            h,
            color: [fg[0], fg[1], fg[2], fg[3] * 0.78],
            size_px: 10.6 * s,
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
    rim: [f32; 4],
    active_app: &str,
    hovered_pill: Option<(f32, f32, f32)>,
    menu_labels: &[(f32, f32, &str)],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    if let Some((x1, x2, ha)) = hovered_pill {
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: x1 * s,
            y: 2.5 * s,
            w: (x2 - x1).max(4.0) * s,
            h: (bar_h_dip - 5.0) * s,
            radius: 5.5 * s,
            fill: [fg[0], fg[1], fg[2], 0.17 * ha],
            border: [fg[0], fg[1], fg[2], 0.14 * ha],
        });
    }
    let app_w = (active_app.chars().take(18).count() as f32 * 7.6 + 18.0).clamp(64.0, 155.0);
    push_velor_logo(22.0 * s, sh * 0.5, s, fg, cmds);
    cmds.push(OverlayDrawCmd::Text {
        text: active_app.to_owned(),
        x: 42.0 * s,
        y: 0.0,
        w: app_w * s,
        h: sh,
        color: fg,
        size_px: 12.6 * s,
        bold: true,
        align: OverlayTextAlign::Left,
    });
    if rim[3] > 0.001 {
        cmds.push(OverlayDrawCmd::Line {
            x1: 0.0,
            y1: sh - 0.5,
            x2: sw,
            y2: sh - 0.5,
            width: 1.0,
            color: [rim[0], rim[1], rim[2], (rim[3] * 0.45).clamp(0.08, 0.32)],
        });
    }
    for &(x1, x2, txt) in menu_labels {
        cmds.push(OverlayDrawCmd::Text {
            text: txt.to_owned(),
            x: x1 * s,
            y: 0.0,
            w: (x2 - x1) * s,
            h: sh,
            color: [fg[0], fg[1], fg[2], 0.90],
            size_px: 12.4 * s,
            bold: false,
            align: OverlayTextAlign::Center,
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub fn push_perf_hud_pill(
    tray_x1_dip: f32,
    sh: f32,
    s: f32,
    fg: [f32; 4],
    fps: f32,
    gpu_ms: f32,
    ram_mb: f32,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    let pw = 166.0 * s;
    let px = (tray_x1_dip - 174.0) * s;
    cmds.push(OverlayDrawCmd::RoundedPill {
        x: px,
        y: 4.0 * s,
        w: pw,
        h: 18.0 * s,
        radius: 6.0 * s,
        fill: [fg[0], fg[1], fg[2], 0.085],
        border: [fg[0], fg[1], fg[2], 0.16],
    });
    cmds.push(OverlayDrawCmd::TabularText {
        text: format!("{fps:.0} FPS · {gpu_ms:.1}ms · {ram_mb:.0}MB"),
        x: px,
        y: 0.0,
        w: pw,
        h: sh,
        color: [fg[0], fg[1], fg[2], 0.90],
        size_px: 10.2 * s,
        bold: true,
        align: OverlayTextAlign::Center,
    });
}

pub fn compute_top_popover_bounds(
    mon: core_types::PhysicalRect,
    anchor_x: i32,
    scale: f32,
    pop_w: f32,
    inner_h: f32,
) -> core_types::PhysicalRect {
    let w_px = (pop_w * scale).round() as i32;
    let h_px = (inner_h * scale).round() as i32;
    let pad_px = (FLOATING_SHADOW_PAD * scale).round() as i32;
    let inner_left =
        (anchor_x - w_px / 2).clamp(mon.left + 8, (mon.right - w_px - 8).max(mon.left + 8));
    let inner_top = mon.top + (34.0 * scale).round() as i32;
    core_types::PhysicalRect {
        left: inner_left - pad_px,
        top: inner_top - pad_px,
        right: inner_left + w_px + pad_px,
        bottom: inner_top + h_px + pad_px,
    }
}

pub fn upload_tray_icons_local(
    entries: &[tray_widgets::system_tray_bridge::TrayIconEntry],
    gpu: &GpuDevice,
    cache: &mut render_engine::icon_atlas::IconGpuCache,
    uploaded_revs: &mut std::collections::HashMap<String, u64>,
    limit: usize,
) {
    for entry in entries.iter().take(limit) {
        let already = uploaded_revs.get(&entry.key).copied() == Some(entry.icon_revision);
        if already && cache.get(&entry.key).is_some() {
            continue;
        }
        if let Some((w, h, ref rgba)) = entry.icon_rgba
            && cache
                .insert_or_replace(&gpu.device, &entry.key, w, h, rgba)
                .is_some()
        {
            uploaded_revs.insert(entry.key.clone(), entry.icon_revision);
        }
    }
}

#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn compute_top_bar_zones(
    w_dip: f32,
    active_app: &str,
    file_label: &str,
    view_label: &str,
    win_label: &str,
    clock_text: &str,
    has_battery: bool,
    tray_count: usize,
) -> Vec<(TopZone, f32, f32)> {
    let mut lx =
        44.0 + (active_app.chars().take(18).count() as f32 * 7.6 + 18.0).clamp(108.0, 165.0);
    let fw = (file_label.chars().count() as f32 * 7.6 + 18.0).max(46.0);
    let vw = (view_label.chars().count() as f32 * 7.6 + 18.0).max(44.0);
    let ww = (win_label.chars().count() as f32 * 7.6 + 18.0).max(48.0);
    let mut zones = vec![(TopZone::System, 6.0, 38.0), (TopZone::File, lx, lx + fw)];
    lx += fw + 2.0;
    zones.push((TopZone::View, lx, lx + vw));
    lx += vw + 2.0;
    zones.push((TopZone::Windows, lx, lx + ww));
    let mut rx = w_dip - 8.0;
    let clock_w = (clock_text.chars().count() as f32 * 7.1 + 14.0).clamp(96.0, 168.0);
    zones.push((TopZone::Clock, rx - clock_w, rx));
    rx -= clock_w + 4.0;
    if has_battery {
        zones.push((TopZone::Battery, rx - 58.0, rx));
        rx -= 60.0;
    }
    for (z, w) in [
        (TopZone::ControlCenter, 26.0),
        (TopZone::Network, 26.0),
        (TopZone::Volume, 26.0),
        (TopZone::Keyboard, 30.0),
        (TopZone::Search, 26.0),
    ] {
        zones.push((z, rx - w, rx));
        rx -= w + 2.0;
    }
    let tray_w = if tray_count > 0 { 36.0 } else { 24.0 };
    zones.push((TopZone::Tray, rx - tray_w, rx));
    zones
}

pub fn offset_overlay_cmds(cmds: &mut [OverlayDrawCmd], dx: f32, dy: f32) {
    if dx == 0.0 && dy == 0.0 {
        return;
    }
    for cmd in cmds {
        match cmd {
            OverlayDrawCmd::RoundedPill { x, y, .. }
            | OverlayDrawCmd::TabularText { x, y, .. }
            | OverlayDrawCmd::GradientPill { x, y, .. }
            | OverlayDrawCmd::Text { x, y, .. }
            | OverlayDrawCmd::PushClipRounded { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
            OverlayDrawCmd::PopClip => {}
            OverlayDrawCmd::Circle { cx, cy, .. }
            | OverlayDrawCmd::RadialGlow { cx, cy, .. }
            | OverlayDrawCmd::StrokeCircle { cx, cy, .. }
            | OverlayDrawCmd::Bell { cx, cy, .. }
            | OverlayDrawCmd::Speaker { cx, cy, .. }
            | OverlayDrawCmd::Glyph { cx, cy, .. }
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
