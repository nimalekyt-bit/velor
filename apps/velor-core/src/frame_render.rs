use config::ThemeConfig;
use core_types::{DipRect, DockPosition, LayoutMode, MonitorInfo, PhysicalRect, WindowState};
use physics::layout::LayoutFrame;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::icon_atlas::IconGpuCache;
use render_engine::materials::IconDrawItem;
use render_engine::{
    D2DOverlayRenderer, DCompSurface, GpuDevice, IndicatorDrawItem, MaterialFrameParams,
    MaterialUniforms, OverlayDrawCmd, OverlayTextAlign, PanelRenderEngine, RenderFrameRequest,
    RenderScheduler,
};
use win_platform::icons::extract_app_icon;

use crate::state::VelorAppState;

pub struct RenderContext {
    pub gpu: GpuDevice,
    pub dcomp: DCompSurface,
    pub render_engine: PanelRenderEngine,
    pub overlay: Option<D2DOverlayRenderer>,
    pub capture: Option<DesktopCaptureRoi>,
    pub icon_cache: IconGpuCache,
    pub scheduler: RenderScheduler,
    pub use_capture: bool,
}

pub fn capture_static_roi(
    bounds: PhysicalRect,
    cap: &mut DesktopCaptureRoi,
    gpu: &GpuDevice,
    guard: &mut VelorAppState,
) {
    if let Some(bgra) = win_platform::desktop_snapshot::capture_desktop_roi_bgra(bounds) {
        let w = bounds.width().max(1) as u32;
        let h = bounds.height().max(1) as u32;
        if cap.upload_bgra_fallback(&gpu.context, w, h, &bgra) {
            guard.background_luma =
                render_engine::luminance::estimate_luma_from_rgba_sample(&bgra).background_luma;
        }
    }
}

#[must_use]
pub fn main_dock_island(frame: &LayoutFrame, layout: LayoutMode) -> DipRect {
    let idx = match layout {
        LayoutMode::SplitIslands | LayoutMode::DualBar => 1,
        _ => 0,
    };
    frame
        .islands
        .get(idx)
        .or_else(|| frame.islands.first())
        .copied()
        .unwrap_or(frame.surface_bounds)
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
    let (draw_icons, indicators, hovered_tip) =
        collect_draw_items(cur_frame, theme, scale, guard, rctx);
    let srv_items: Vec<IconDrawItem<'_>> = draw_icons
        .iter()
        .filter_map(|(k, pos, size, hl, op)| {
            rctx.icon_cache.get(k).map(|srv| IconDrawItem {
                rect_pos: *pos,
                rect_size: *size,
                highlight: *hl,
                opacity: *op,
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
    draw_dock_tooltip(hovered_tip, theme, scale, guard, rctx);
    let _ = rctx.dcomp.present();
    guard.fps_estimate = 1.0 / dt;
    guard.gpu_frame_ms = dt * 1000.0;
}

type DrawIconTuple = (String, [f32; 2], [f32; 2], f32, f32);
type TooltipAnchor = Option<(String, [f32; 2])>;

fn compute_icon_geometry(
    idx: usize,
    item_rect: DipRect,
    item_scale: f32,
    base: f32,
    island: DipRect,
    guard: &VelorAppState,
) -> (f32, f32, f32, f32) {
    let pos = guard.config.position;
    let horizontal = matches!(pos, DockPosition::Bottom | DockPosition::Top);
    let smooth_scale = guard
        .icon_scales
        .get(idx)
        .map_or(item_scale, |s| s.value)
        .max(0.2);
    let default_axis = if horizontal {
        item_rect.x + item_rect.width * 0.5
    } else {
        item_rect.y + item_rect.height * 0.5
    };
    let smooth_axis = guard
        .icon_x_offsets
        .get(idx)
        .map_or(default_axis, |s| s.value);
    let bounce = guard.icon_bounce_y.get(idx).map_or(0.0, |s| s.value);
    let sz_dip = base * smooth_scale;
    let lift_dip = (smooth_scale - 1.0).max(0.0) * base * 0.35 + bounce;
    let (x_dip, y_dip) = match pos {
        DockPosition::Bottom => (
            smooth_axis - sz_dip * 0.5,
            island.y + 10.0 - lift_dip - (sz_dip - base),
        ),
        DockPosition::Top => (smooth_axis - sz_dip * 0.5, island.y + 10.0 + lift_dip),
        DockPosition::Left => (island.x + 10.0 + lift_dip, smooth_axis - sz_dip * 0.5),
        DockPosition::Right => (
            island.x + 10.0 - lift_dip - (sz_dip - base),
            smooth_axis - sz_dip * 0.5,
        ),
    };
    (x_dip, y_dip, sz_dip, smooth_axis)
}

fn collect_draw_items(
    cur_frame: &LayoutFrame,
    theme: &ThemeConfig,
    scale: f32,
    guard: &VelorAppState,
    rctx: &mut RenderContext,
) -> (Vec<DrawIconTuple>, Vec<IndicatorDrawItem>, TooltipAnchor) {
    let mut draw_icons = Vec::with_capacity(cur_frame.items.len());
    let mut indicators = Vec::with_capacity(cur_frame.items.len() + 1);
    let mut dragged_icon: Option<DrawIconTuple> = None;
    let mut hovered_tip: TooltipAnchor = None;
    let island = main_dock_island(cur_frame, guard.config.layout);
    let sb = cur_frame.surface_bounds;
    let base = cur_frame.effective_icon_size;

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
        let (x_dip, y_dip, sz_dip, smooth_axis) =
            compute_icon_geometry(idx, item.rect, item.scale, base, island, guard);
        if guard.dragging_index == Some(idx)
            && let Some((dx, dy)) = guard.drag_cursor_dip
        {
            let drag_sz = base * 1.24;
            dragged_icon = Some((
                app.exe_path.clone(),
                [
                    (dx - drag_sz * 0.5 - sb.x) * scale,
                    (dy - drag_sz * 0.5 - 12.0 - sb.y) * scale,
                ],
                [drag_sz * scale, drag_sz * scale],
                0.65,
                guard.drag_poof_alpha,
            ));
            continue;
        }
        let (px, py) = ((x_dip - sb.x) * scale, (y_dip - sb.y) * scale);
        draw_icons.push((
            app.exe_path.clone(),
            [px, py],
            [sz_dip * scale, sz_dip * scale],
            (sz_dip / base - 1.0).max(0.0),
            1.0,
        ));
        if guard.hovered_index == Some(idx) && guard.dragging_index.is_none() {
            hovered_tip = Some((app.title.clone(), [px + sz_dip * scale * 0.5, py]));
        }
        if app.window_count > 0 {
            indicators.push(build_app_indicator(
                app,
                guard.config.position,
                island,
                sb,
                smooth_axis,
                scale,
                theme.accent_color,
            ));
        }
    }
    if let Some(div) = build_pinned_divider(guard, cur_frame, island, scale) {
        indicators.push(div);
    }
    if let Some(dragged) = dragged_icon {
        draw_icons.push(dragged);
    }
    (draw_icons, indicators, hovered_tip)
}

fn draw_dock_tooltip(
    hovered_tip: TooltipAnchor,
    theme: &ThemeConfig,
    scale: f32,
    guard: &VelorAppState,
    rctx: &RenderContext,
) {
    let Some((label, [cx, top_y])) = hovered_tip else {
        return;
    };
    let alpha = guard.tooltip_alpha.value.clamp(0.0, 1.0);
    if alpha < 0.04 || !matches!(guard.config.position, DockPosition::Bottom) {
        return;
    }
    let Some(ref overlay) = rctx.overlay else {
        return;
    };
    let Ok(surface) = rctx.dcomp.backbuffer_surface() else {
        return;
    };
    let (sw, _) = rctx.dcomp.size();
    let chars = label.chars().take(28).count() as f32;
    let w = (chars * 7.6 + 24.0).clamp(64.0, 230.0) * scale;
    let h = 25.0 * scale;
    let x = (cx - w * 0.5).clamp(6.0 * scale, (sw as f32 - w - 6.0 * scale).max(6.0));
    let y = (top_y - h - 10.0 * scale).max(2.0);
    let dark = theme.tint_color[0] < 0.45;
    let fill = if dark {
        [0.09, 0.11, 0.16, 0.86 * alpha]
    } else {
        [0.95, 0.96, 0.99, 0.90 * alpha]
    };
    let text_col = if dark {
        [0.96, 0.97, 1.0, alpha]
    } else {
        [0.08, 0.09, 0.12, alpha]
    };
    let cmds = [
        OverlayDrawCmd::RoundedPill {
            x,
            y,
            w,
            h,
            radius: 8.0 * scale,
            fill,
            border: [
                theme.rim_color[0],
                theme.rim_color[1],
                theme.rim_color[2],
                0.42 * alpha,
            ],
        },
        OverlayDrawCmd::Text {
            text: label,
            x: x + 8.0 * scale,
            y,
            w: w - 16.0 * scale,
            h,
            color: text_col,
            size_px: 12.5 * scale,
            bold: true,
            align: OverlayTextAlign::Center,
        },
    ];
    overlay.draw_on_surface(&surface, &cmds);
}

fn build_app_indicator(
    app: &core_types::AppItem,
    pos: DockPosition,
    island: DipRect,
    sb: DipRect,
    smooth_axis: f32,
    scale: f32,
    accent: [f32; 4],
) -> IndicatorDrawItem {
    let focused = app.state == WindowState::Focused;
    let len = if focused {
        16.0
    } else if app.window_count > 1 {
        9.0
    } else {
        5.0
    } * scale;
    let thick = 3.5 * scale;
    let rel_axis = (smooth_axis
        - if matches!(pos, DockPosition::Bottom | DockPosition::Top) {
            sb.x
        } else {
            sb.y
        })
        * scale;
    let (rect_pos, rect_size) = match pos {
        DockPosition::Bottom => (
            [
                rel_axis - len * 0.5,
                (island.y + island.height - 8.5 - sb.y) * scale,
            ],
            [len, thick],
        ),
        DockPosition::Top => (
            [rel_axis - len * 0.5, (island.y + 5.0 - sb.y) * scale],
            [len, thick],
        ),
        DockPosition::Left => (
            [(island.x + 5.0 - sb.x) * scale, rel_axis - len * 0.5],
            [thick, len],
        ),
        DockPosition::Right => (
            [
                (island.x + island.width - 8.5 - sb.x) * scale,
                rel_axis - len * 0.5,
            ],
            [thick, len],
        ),
    };
    let color = if focused {
        accent
    } else {
        [0.88, 0.92, 0.98, 0.72]
    };
    IndicatorDrawItem {
        rect_pos,
        rect_size,
        color,
    }
}

fn build_pinned_divider(
    guard: &VelorAppState,
    frame: &LayoutFrame,
    island: DipRect,
    scale: f32,
) -> Option<IndicatorDrawItem> {
    let p = guard.pinned_count;
    if p == 0 || p >= guard.apps.len() {
        return None;
    }
    let c_prev = guard.icon_x_offsets.get(p - 1)?.value;
    let c_next = guard.icon_x_offsets.get(p)?.value;
    let mid = (c_prev + c_next) * 0.5;
    let sb = frame.surface_bounds;
    let (rect_pos, rect_size) = match guard.config.position {
        DockPosition::Bottom | DockPosition::Top => (
            [
                (mid - sb.x) * scale - 0.75 * scale,
                (island.y + (island.height - 26.0) * 0.5 - sb.y) * scale,
            ],
            [1.5 * scale, 26.0 * scale],
        ),
        DockPosition::Left | DockPosition::Right => (
            [
                (island.x + (island.width - 26.0) * 0.5 - sb.x) * scale,
                (mid - sb.y) * scale - 0.75 * scale,
            ],
            [26.0 * scale, 1.5 * scale],
        ),
    };
    Some(IndicatorDrawItem {
        rect_pos,
        rect_size,
        color: [0.85, 0.90, 1.0, 0.24],
    })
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
    let island = main_dock_island(cur_frame, guard.config.layout);
    let horizontal = matches!(
        guard.config.position,
        DockPosition::Bottom | DockPosition::Top
    );
    let smooth_span = if guard.island_width_spring.value > 1.0 {
        guard.island_width_spring.value
    } else if horizontal {
        island.width
    } else {
        island.height
    };
    let panel_half_size = if horizontal {
        [(smooth_span * scale) * 0.5, (island.height * scale) * 0.5]
    } else {
        [(island.width * scale) * 0.5, (smooth_span * scale) * 0.5]
    };
    let rel_cx = (island.x + island.width * 0.5 - cur_frame.surface_bounds.x) * scale;
    let rel_cy = (island.y + island.height * 0.5 - cur_frame.surface_bounds.y) * scale;
    MaterialUniforms {
        surface_size: [sw as f32, sh as f32],
        panel_center: [rel_cx, rel_cy],
        panel_half_size,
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
