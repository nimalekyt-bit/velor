use config::ThemeConfig;
use core_types::{DipRect, DockPosition, LayoutMode, MonitorInfo, PhysicalRect, WindowState};
use physics::layout::LayoutFrame;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::icon_atlas::IconGpuCache;
use render_engine::materials::IconDrawItem;
use render_engine::{
    D2DOverlayRenderer, DCompSurface, GpuDevice, IndicatorDrawItem, MaterialFrameParams,
    MaterialUniforms, PanelRenderEngine, RenderFrameRequest, RenderScheduler,
};
use win_platform::icons::extract_app_icon_styled;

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
    mon_bounds: PhysicalRect,
    cap: &mut DesktopCaptureRoi,
    gpu: &GpuDevice,
    guard: &mut VelorAppState,
) {
    let bgra = win_platform::image_decode::sample_wallpaper_roi_bgra(bounds, mon_bounds)
        .or_else(|| win_platform::desktop_snapshot::capture_desktop_roi_bgra(bounds));
    if let Some(bgra) = bgra {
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
    if guard.icon_cache_dirty {
        guard.icon_cache_dirty = false;
        rctx.icon_cache.clear();
    }
    let scale = mon.scale_factor().factor();
    let slide = compute_slide_px(cur_frame, scale, guard);
    let (draw_icons, indicators, hovered_tip) =
        collect_draw_items(cur_frame, theme, scale, slide, guard, rctx);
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
        slide,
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
    guard.hovered_anchor_screen = hovered_tip.as_ref().map(|(_, pos)| {
        (
            mon.bounds.left + (cur_frame.surface_bounds.x * scale) as i32 + pos[0] as i32,
            mon.bounds.top + (cur_frame.surface_bounds.y * scale) as i32 + pos[1] as i32,
        )
    });
    if !guard.preview_open {
        crate::dock_drop_ui::draw_dock_tooltip(hovered_tip, theme, scale, guard, rctx);
    }
    crate::dock_drop_ui::draw_external_drop_overlay(cur_frame, theme, scale, guard, rctx);
    let _ = rctx.dcomp.present();
    guard.fps_estimate = 1.0 / dt;
    guard.gpu_frame_ms = dt * 1000.0;
}

fn compute_slide_px(cur_frame: &LayoutFrame, scale: f32, guard: &VelorAppState) -> [f32; 2] {
    let t = (1.0 - guard.hide_spring.value.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    if t <= 0.001 {
        return [0.0, 0.0];
    }
    let _ = cur_frame;
    let dist = t * 24.0 * scale;
    match guard.config.position {
        DockPosition::Bottom => [0.0, dist],
        DockPosition::Top => [0.0, -dist],
        DockPosition::Left => [-dist, 0.0],
        DockPosition::Right => [dist, 0.0],
    }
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
    slide: [f32; 2],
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
        ensure_icon_uploaded(&app.exe_path, guard.config.uniform_macos_icons, rctx);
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
        let (px, py) = (
            (x_dip - sb.x) * scale + slide[0],
            (y_dip - sb.y) * scale + slide[1],
        );
        draw_icons.push((
            app.exe_path.clone(),
            [px, py],
            [sz_dip * scale, sz_dip * scale],
            (sz_dip / base - 1.0).max(0.0),
            1.0,
        ));
        if guard.hovered_index == Some(idx)
            && guard.dragging_index.is_none()
            && !guard.external_drag_active
        {
            hovered_tip = Some((app.title.clone(), [px + sz_dip * scale * 0.5, py]));
        }
        if app.window_count > 0 {
            let mut ind = build_app_indicator(
                app,
                guard.config.position,
                island,
                sb,
                smooth_axis,
                scale,
                theme.accent_color,
            );
            ind.rect_pos[0] += slide[0];
            ind.rect_pos[1] += slide[1];
            indicators.push(ind);
        }
    }
    for mut div in build_dock_dividers(guard, cur_frame, island, scale) {
        div.rect_pos[0] += slide[0];
        div.rect_pos[1] += slide[1];
        indicators.push(div);
    }
    if let Some(dragged) = dragged_icon {
        draw_icons.push(dragged);
    }
    (draw_icons, indicators, hovered_tip)
}

fn ensure_icon_uploaded(exe_path: &str, uniform_squircle: bool, rctx: &mut RenderContext) {
    if rctx.icon_cache.get(exe_path).is_none()
        && let Some(extracted) = extract_app_icon_styled(exe_path, 128, uniform_squircle)
    {
        let _ = rctx.icon_cache.get_or_upload(
            &rctx.gpu.device,
            exe_path,
            extracted.width,
            extracted.height,
            &extracted.pixels_rgba,
        );
    }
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
        13.0
    } else if app.window_count > 1 {
        8.5
    } else {
        4.2
    } * scale;
    let thick = 3.2 * scale;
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
                (island.y + island.height - 9.2 - sb.y) * scale,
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

fn divider_at(
    slot: usize,
    guard: &VelorAppState,
    frame: &LayoutFrame,
    island: DipRect,
    scale: f32,
) -> Option<IndicatorDrawItem> {
    if slot == 0 || slot >= guard.apps.len() {
        return None;
    }
    let c_prev = guard.icon_x_offsets.get(slot - 1)?.value;
    let c_next = guard.icon_x_offsets.get(slot)?.value;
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

fn build_dock_dividers(
    guard: &VelorAppState,
    frame: &LayoutFrame,
    island: DipRect,
    scale: f32,
) -> Vec<IndicatorDrawItem> {
    let mut list = Vec::new();
    let has_bin = guard
        .apps
        .last()
        .is_some_and(|a| a.id == "velor:recycle_bin");
    let bin_idx = guard.apps.len().saturating_sub(1);
    let p = guard.pinned_count;
    if p > 0
        && (!has_bin || p < bin_idx)
        && let Some(d) = divider_at(p, guard, frame, island, scale)
    {
        list.push(d);
    }
    if has_bin
        && bin_idx > 0
        && let Some(d) = divider_at(bin_idx, guard, frame, island, scale)
    {
        list.push(d);
    }
    list
}

#[allow(clippy::too_many_arguments)]
fn build_uniforms(
    cur_frame: &LayoutFrame,
    theme: &ThemeConfig,
    scale: f32,
    slide: [f32; 2],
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
    let rel_cx = (island.x + island.width * 0.5 - cur_frame.surface_bounds.x) * scale + slide[0];
    let rel_cy = (island.y + island.height * 0.5 - cur_frame.surface_bounds.y) * scale + slide[1];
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
