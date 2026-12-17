use config::ThemeConfig;
use core_types::{MonitorInfo, WindowState};
use physics::layout::LayoutFrame;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::icon_atlas::IconGpuCache;
use render_engine::materials::IconDrawItem;
use render_engine::{
    DCompSurface, GpuDevice, IndicatorDrawItem, MaterialFrameParams, MaterialUniforms,
    PanelRenderEngine, RenderFrameRequest, RenderScheduler,
};
use win_platform::icons::extract_app_icon;

use crate::state::VelorAppState;

pub struct RenderContext {
    pub gpu: GpuDevice,
    pub dcomp: DCompSurface,
    pub render_engine: PanelRenderEngine,
    pub capture: Option<DesktopCaptureRoi>,
    pub icon_cache: IconGpuCache,
    pub scheduler: RenderScheduler,
    pub use_capture: bool,
}

pub fn render_single_frame(
    mon: &MonitorInfo,
    cur_frame: &LayoutFrame,
    theme: &ThemeConfig,
    time_sec: f32,
    dt: f32,
    guard: &mut VelorAppState,
    rctx: &mut RenderContext,
) {
    let scale = mon.scale_factor().factor();
    let (draw_icons, indicators) = collect_draw_items(cur_frame, theme, scale, guard, rctx);
    let srv_items: Vec<IconDrawItem<'_>> = draw_icons
        .iter()
        .filter_map(|(k, pos, size, hl)| {
            rctx.icon_cache.get(k).map(|srv| IconDrawItem {
                rect_pos: *pos,
                rect_size: *size,
                highlight: *hl,
                srv,
            })
        })
        .collect();

    let (sw, sh) = rctx.dcomp.size();
    let has_live_bg = rctx.capture.as_ref().is_some_and(|c| c.has_valid_frame);
    let uniforms = build_uniforms(
        cur_frame,
        theme,
        scale,
        sw,
        sh,
        time_sec,
        has_live_bg,
        guard,
    );
    let bg_srv = if has_live_bg {
        rctx.capture.as_ref().map(|c| c.srv())
    } else {
        None
    };
    let frame_params = MaterialFrameParams {
        theme: theme.clone(),
        uniforms,
    };
    rctx.render_engine.render_frame(&RenderFrameRequest {
        device: &rctx.gpu.device,
        context: &rctx.gpu.context,
        rtv: rctx.dcomp.rtv(),
        width: sw,
        height: sh,
        bg_srv,
        frame: &frame_params,
        icons: &srv_items,
        indicators: &indicators,
    });
    let _ = rctx.dcomp.present();
    guard.fps_estimate = 1.0 / dt;
    guard.gpu_frame_ms = dt * 1000.0;
}

type DrawIconTuple = (String, [f32; 2], [f32; 2], f32);

fn collect_draw_items(
    cur_frame: &LayoutFrame,
    theme: &ThemeConfig,
    scale: f32,
    guard: &VelorAppState,
    rctx: &mut RenderContext,
) -> (Vec<DrawIconTuple>, Vec<IndicatorDrawItem>) {
    let mut draw_icons = Vec::with_capacity(cur_frame.items.len());
    let mut indicators = Vec::with_capacity(cur_frame.items.len());
    let island = cur_frame
        .islands
        .first()
        .copied()
        .unwrap_or(cur_frame.surface_bounds);
    let ind_y = (island.y + island.height - 8.5 - cur_frame.surface_bounds.y) * scale;

    for (idx, item) in cur_frame.items.iter().enumerate() {
        let Some(app) = guard.apps.get(idx) else {
            continue;
        };
        if rctx.icon_cache.get(&app.exe_path).is_none()
            && let Some(extracted) = extract_app_icon(&app.exe_path, 128)
        {
            let _ = rctx.icon_cache.get_or_upload(
                &rctx.gpu.device,
                &app.exe_path,
                extracted.width,
                extracted.height,
                &extracted.pixels_rgba,
            );
        }

        let smooth_scale = guard
            .icon_scales
            .get(idx)
            .map_or(item.scale, |s| s.value)
            .max(0.5);
        let smooth_cx = guard
            .icon_x_offsets
            .get(idx)
            .map_or(item.rect.x + item.rect.width * 0.5, |s| s.value);

        let base = cur_frame.effective_icon_size;
        let sz_dip = base * smooth_scale;
        let lift_dip = (smooth_scale - 1.0).max(0.0) * base * 0.35;
        let x_dip = smooth_cx - sz_dip * 0.5;
        let y_dip = island.y + 10.0 - lift_dip - (sz_dip - base);

        let rx = (x_dip - cur_frame.surface_bounds.x) * scale;
        let ry = (y_dip - cur_frame.surface_bounds.y) * scale;
        draw_icons.push((
            app.exe_path.clone(),
            [rx, ry],
            [sz_dip * scale, sz_dip * scale],
            (smooth_scale - 1.0).max(0.0),
        ));

        if app.window_count > 0 {
            let focused = app.state == WindowState::Focused;
            let pill_w = if focused { 16.0 } else { 5.0 } * scale;
            let pill_h = 3.5 * scale;
            let pill_x = (smooth_cx - cur_frame.surface_bounds.x) * scale - pill_w * 0.5;
            let color = if focused {
                theme.accent_color
            } else {
                [0.88, 0.92, 0.98, 0.72]
            };
            indicators.push(IndicatorDrawItem {
                rect_pos: [pill_x, ind_y],
                rect_size: [pill_w, pill_h],
                color,
            });
        }
    }
    (draw_icons, indicators)
}

#[allow(clippy::too_many_arguments)]
fn build_uniforms(
    cur_frame: &LayoutFrame,
    theme: &ThemeConfig,
    scale: f32,
    sw: u32,
    sh: u32,
    time_sec: f32,
    has_live_bg: bool,
    guard: &VelorAppState,
) -> MaterialUniforms {
    let island = cur_frame
        .islands
        .first()
        .copied()
        .unwrap_or(cur_frame.surface_bounds);
    let smooth_w = if guard.island_width_spring.value > 1.0 {
        guard.island_width_spring.value
    } else {
        island.width
    };
    let rel_cx = (island.x + island.width * 0.5 - cur_frame.surface_bounds.x) * scale;
    let rel_cy = (island.y + island.height * 0.5 - cur_frame.surface_bounds.y) * scale;
    MaterialUniforms {
        surface_size: [sw as f32, sh as f32],
        panel_center: [rel_cx, rel_cy],
        panel_half_size: [(smooth_w * scale) * 0.5, (island.height * scale) * 0.5],
        cursor_pos: guard
            .cursor_local_dip
            .map(|(cx, cy)| {
                [
                    (cx - cur_frame.surface_bounds.x) * scale,
                    (cy - cur_frame.surface_bounds.y) * scale,
                ]
            })
            .unwrap_or([rel_cx, rel_cy]),
        tint_color: theme.tint_color,
        rim_color: theme.rim_color,
        accent_color: theme.accent_color,
        corner_radius: theme.corner_radius * scale,
        squircle_power: theme.squircle_power,
        refraction_ior: theme.refraction_ior,
        chromatic_aberration: theme.chromatic_aberration,
        specular_strength: theme.specular_strength,
        background_luma: if has_live_bg {
            guard.background_luma
        } else {
            -1.0
        },
        dim_factor: guard.hide_spring.value.clamp(0.0, 1.0),
        time_sec,
    }
}
