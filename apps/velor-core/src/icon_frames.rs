//! Hidden native comparison of the shared icons on the three review backgrounds.
use crate::{
    frame_render::RenderContext,
    macos_icons::*,
    popup_frames::{KINDS, Studio, theme},
};
use core_types::{MaterialKind, PhysicalRect};
use render_engine::{
    DCompSurface, OverlayDrawCmd as Cmd, OverlayTextAlign as Align, capture_dxgi::DesktopCaptureRoi,
};
#[test]
fn export_native_vector_icon_sheet() {
    let Some(mut studio) = Studio::new() else {
        return;
    };
    let scale = 2.;
    let size = (2072, 352);
    let bounds = PhysicalRect {
        left: 0,
        top: 0,
        right: size.0,
        bottom: size.1,
    };
    let host = win_platform::window_host::HostWindow::create_no_activate(
        bounds,
        false,
        std::sync::mpsc::channel().0,
    )
    .unwrap();
    let surface = DCompSurface::create(&studio.ctx.gpu.device, host.hwnd(), bounds).unwrap();
    let mut capture =
        DesktopCaptureRoi::new(&studio.ctx.gpu.device, size.0 as u32, size.1 as u32).unwrap();
    for kind in KINDS {
        studio.background(&mut capture, (size.0 as u32, size.1 as u32), kind, "icons");
        let fg = backdrop(&mut studio, kind, &surface, &capture, scale);
        let mut cmds = Vec::new();
        for (index, label) in [
            "Bell",
            "Mute",
            "Speaker 50%",
            "Speaker 100%",
            "Previous",
            "Next",
            "Shield",
            "Gear",
            "Sun",
            "Battery 5%",
            "Battery 50%",
            "Battery 100%",
            "Control Center",
            "Wi-Fi",
        ]
        .into_iter()
        .enumerate()
        {
            let x = (index % 7) as f32 * 148. + 74.;
            let y = (index / 7) as f32 * 88. + 30.;
            glyph(index, x * scale, y * scale, scale, fg, &mut cmds);
            cmds.push(Cmd::Text {
                text: label.into(),
                x: (x - 70.) * scale,
                y: (y + 20.) * scale,
                w: 140. * scale,
                h: 24. * scale,
                color: fg,
                size_px: 11. * scale,
                bold: false,
                align: Align::Center,
            });
        }
        paint(&surface, &studio.ctx, &cmds);
        studio.save((size.0 as u32, size.1 as u32), kind, "vector-icons");
    }
}
fn paint(surface: &DCompSurface, ctx: &RenderContext, commands: &[Cmd]) {
    ctx.overlay
        .as_ref()
        .unwrap()
        .draw_on_surface(&surface.backbuffer_surface().unwrap(), commands);
    crate::popup_frames::capture(surface, ctx);
    let _ = surface.present_immediate();
}
fn glyph(index: usize, x: f32, y: f32, s: f32, fg: [f32; 4], out: &mut Vec<Cmd>) {
    match index {
        0 => out.push(Cmd::Bell {
            cx: x,
            cy: y,
            scale: s,
            color: fg,
        }),
        1..=3 => push_speaker_icon(
            x,
            y,
            s,
            if index == 2 { 0.5 } else { 1. },
            index == 1,
            fg,
            out,
        ),
        4 | 5 => push_media_arrows(x, y, s, index == 5, fg, out),
        6 => push_shield_icon(x, y, s, fg, out),
        7 => push_gear_icon(x, y, s, fg, out),
        8 => push_sun_icon(x, y, s, fg, out),
        9..=11 => push_battery_icon(x - 26. * s, y, s, [5, 50, 100][index - 9], fg, out),
        12 => push_cc_icon(x, y, s, fg, out),
        _ => push_wifi_icon(x, y, s, true, fg, out),
    }
}

fn backdrop(
    studio: &mut Studio,
    kind: &str,
    surface: &DCompSurface,
    capture: &DesktopCaptureRoi,
    scale: f32,
) -> [f32; 4] {
    let tint = if kind == "light" {
        [0.95, 0.97, 1., 0.70]
    } else {
        [0.05, 0.07, 0.12, 0.70]
    };
    let fg = if kind == "light" {
        [0.05, 0.07, 0.10, 1.]
    } else {
        [0.97, 0.98, 1., 1.]
    };
    let material = theme(kind);
    crate::glass_panel::render_glass_panel(
        crate::glass_panel::GlassPanelParams {
            dcomp: surface,
            capture: Some(capture),
            theme: &material,
            material_override: Some(MaterialKind::FrostedGlass),
            background_luma: 0.5,
            scale,
            shadow_pad_dip: 0.,
            corner_radius_dip: 16.,
            squircle_power: 2.,
            refraction_ior: 1.02,
            chromatic_aberration: 0.,
            specular_strength: 0.5,
            tint_color: tint,
            rim_color: material.rim_color,
            size_k: 1.,
            alpha: 1.,
            time_sec: 0.,
        },
        &mut studio.ctx,
    );
    fg
}
