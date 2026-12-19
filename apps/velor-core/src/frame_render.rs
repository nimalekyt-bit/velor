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

use crate::glow_style::{
    ResolvedIconGlow, build_app_indicator, build_dock_dividers, compute_dock_hide_motion,
    icon_hide_wave_offset, resolve_icon_glow,
};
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
    let render_start = std::time::Instant::now();
    if guard.icon_cache_dirty {
        guard.icon_cache_dirty = false;
        rctx.icon_cache.clear();
    }
    let scale = mon.scale_factor().factor();
    let island = main_dock_island(cur_frame, guard.config.layout);
    let vis = guard.hide_spring.value;
    let (slide, capsule_scale_k, dim_alpha) =
        compute_dock_hide_motion(vis, island, guard.config.position, scale);
    let (draw_icons, indicators, hovered_tip) =
        collect_draw_items(cur_frame, theme, scale, slide, guard, rctx);
    let srv_items: Vec<IconDrawItem<'_>> = draw_icons
        .iter()
        .filter_map(|item| {
            rctx.icon_cache.get(&item.key).map(|srv| IconDrawItem {
                rect_pos: item.pos,
                rect_size: item.size,
                highlight: item.highlight,
                opacity: item.opacity,
                glow_color: item.glow_color,
                glow_color2: item.glow_color2,
                glow_mode: item.glow_mode,
                phase_offset: item.phase_offset,
                active_energy: item.active_energy,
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
        capsule_scale_k,
        dim_alpha,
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
        bg_generation: rctx.capture.as_ref().map_or(0, |c| c.generation),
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
    sync_tooltip_target(guard, &hovered_tip, scale);
    draw_frame_overlays(cur_frame, theme, scale, dim_alpha, &draw_icons, guard, rctx);
    let _ = rctx.dcomp.present();
    guard.update_perf_metrics(dt, render_start);
}

fn draw_frame_overlays(
    cur_frame: &LayoutFrame,
    theme: &ThemeConfig,
    scale: f32,
    dim_alpha: f32,
    draw_icons: &[PreparedIconDraw],
    guard: &VelorAppState,
    rctx: &RenderContext,
) {
    let badges: Vec<(f32, f32, u32)> = draw_icons
        .iter()
        .filter(|d| d.badge_count > 0)
        .map(|d| (d.pos[0] + d.size[0], d.pos[1], d.badge_count))
        .collect();
    crate::dock_drop_ui::draw_dock_badges(&badges, scale, dim_alpha, rctx);
    if !guard.preview_open {
        crate::dock_drop_ui::draw_dock_tooltip(theme, scale, guard, rctx);
    }
    crate::dock_drop_ui::draw_external_drop_overlay(cur_frame, theme, scale, guard, rctx);
}

fn sync_tooltip_target(guard: &mut VelorAppState, hovered_tip: &TooltipAnchor, scale: f32) {
    if let Some((label, anchor)) = hovered_tip {
        let target_w =
            (label.chars().take(28).count() as f32 * 7.6 + 26.0).clamp(68.0, 236.0) * scale;
        guard.tooltip_label.clone_from(label);
        if !guard.tooltip_init {
            guard.tooltip_x = physics::Spring::new(anchor[0]);
            guard.tooltip_y = physics::Spring::new(anchor[1]);
            guard.tooltip_w = physics::Spring::new(target_w);
            guard.tooltip_init = true;
        } else {
            guard.tooltip_x.set_target(anchor[0]);
            guard.tooltip_y.set_target(anchor[1]);
            guard.tooltip_w.set_target(target_w);
        }
    }
}

struct PreparedIconDraw {
    key: String,
    pos: [f32; 2],
    size: [f32; 2],
    highlight: f32,
    opacity: f32,
    glow_color: [f32; 4],
    glow_color2: [f32; 4],
    glow_mode: f32,
    phase_offset: f32,
    active_energy: f32,
    badge_count: u32,
}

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

fn make_dragged_item(
    app: &core_types::AppItem,
    idx: usize,
    cur_frame: &LayoutFrame,
    scale: f32,
    guard: &VelorAppState,
    glow: ResolvedIconGlow,
) -> Option<PreparedIconDraw> {
    let (dx, dy) = guard.drag_cursor_dip?;
    let sb = cur_frame.surface_bounds;
    let drag_sz = cur_frame.effective_icon_size * 1.24;
    Some(PreparedIconDraw {
        key: app.exe_path.clone(),
        pos: [
            (dx - drag_sz * 0.5 - sb.x) * scale,
            (dy - drag_sz * 0.5 - 12.0 - sb.y) * scale,
        ],
        size: [drag_sz * scale, drag_sz * scale],
        highlight: 0.95,
        opacity: guard.drag_poof_alpha,
        glow_color: glow.color1,
        glow_color2: glow.color2,
        glow_mode: glow.mode,
        phase_offset: idx as f32 * 0.65,
        active_energy: 1.0,
        badge_count: app.badge_count,
    })
}

#[allow(clippy::too_many_arguments)]
fn push_item_draw_and_ind(
    idx: usize,
    item: &physics::layout::LayoutItemRect,
    app: &core_types::AppItem,
    cur_frame: &LayoutFrame,
    island: DipRect,
    theme: &ThemeConfig,
    scale: f32,
    slide: [f32; 2],
    guard: &VelorAppState,
    glow: ResolvedIconGlow,
    draw_icons: &mut Vec<PreparedIconDraw>,
    indicators: &mut Vec<IndicatorDrawItem>,
    hovered_tip: &mut TooltipAnchor,
) {
    let (sb, base) = (cur_frame.surface_bounds, cur_frame.effective_icon_size);
    let (x_dip, y_dip, sz_dip, smooth_axis) =
        compute_icon_geometry(idx, item.rect, item.scale, base, island, guard);
    let wave = icon_hide_wave_offset(
        guard.hide_spring.value,
        idx,
        cur_frame.items.len(),
        guard.config.position,
        scale,
    );
    let (px, py) = (
        (x_dip - sb.x) * scale + slide[0] + wave[0],
        (y_dip - sb.y) * scale + slide[1] + wave[1],
    );
    let active_energy = if guard.hovered_index == Some(idx) {
        1.0
    } else if app.state == WindowState::Focused {
        0.72
    } else if app.window_count > 0 {
        0.38
    } else {
        0.0
    };
    let hl = guard
        .icon_glows
        .get(idx)
        .map_or((sz_dip / base - 1.0).max(0.0), |s| s.value);
    draw_icons.push(PreparedIconDraw {
        key: app.exe_path.clone(),
        pos: [px, py],
        size: [sz_dip * scale, sz_dip * scale],
        highlight: hl,
        opacity: 1.0,
        glow_color: glow.color1,
        glow_color2: glow.color2,
        glow_mode: glow.mode,
        phase_offset: idx as f32 * 0.65,
        active_energy,
        badge_count: app.badge_count,
    });
    if guard.hovered_index == Some(idx)
        && guard.dragging_index.is_none()
        && !guard.external_drag_active
    {
        let sz_px = sz_dip * scale;
        let anchor = match guard.config.position {
            DockPosition::Bottom => [px + sz_px * 0.5, py],
            DockPosition::Top => [px + sz_px * 0.5, py + sz_px],
            DockPosition::Left => [px + sz_px, py + sz_px * 0.5],
            DockPosition::Right => [px, py + sz_px * 0.5],
        };
        *hovered_tip = Some((app.title.clone(), anchor));
    }
    if app.window_count > 0 {
        let ind_col = if glow.mode > 0.5 {
            [glow.color1[0], glow.color1[1], glow.color1[2], 1.0]
        } else {
            theme.accent_color
        };
        let mut ind = build_app_indicator(
            app,
            guard.config.position,
            island,
            sb,
            smooth_axis,
            scale,
            ind_col,
        );
        ind.rect_pos[0] += slide[0] + wave[0];
        ind.rect_pos[1] += slide[1] + wave[1];
        indicators.push(ind);
    }
}

fn collect_draw_items(
    cur_frame: &LayoutFrame,
    theme: &ThemeConfig,
    scale: f32,
    slide: [f32; 2],
    guard: &VelorAppState,
    rctx: &mut RenderContext,
) -> (Vec<PreparedIconDraw>, Vec<IndicatorDrawItem>, TooltipAnchor) {
    let mut draw_icons = Vec::with_capacity(cur_frame.items.len());
    let mut indicators = Vec::with_capacity(cur_frame.items.len() + 1);
    let mut dragged_icon: Option<PreparedIconDraw> = None;
    let mut hovered_tip: TooltipAnchor = None;
    let island = main_dock_island(cur_frame, guard.config.layout);

    for (idx, item) in cur_frame.items.iter().enumerate() {
        let Some(app) = guard.apps.get(idx) else {
            continue;
        };
        ensure_icon_uploaded(&app.exe_path, guard.config.uniform_macos_icons, rctx);
        let glow = resolve_icon_glow(
            &guard.config,
            theme,
            rctx.icon_cache.dominant_color(&app.exe_path),
        );
        if guard.dragging_index == Some(idx)
            && let Some(d) = make_dragged_item(app, idx, cur_frame, scale, guard, glow)
        {
            dragged_icon = Some(d);
            continue;
        }
        push_item_draw_and_ind(
            idx,
            item,
            app,
            cur_frame,
            island,
            theme,
            scale,
            slide,
            guard,
            glow,
            &mut draw_icons,
            &mut indicators,
            &mut hovered_tip,
        );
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

#[allow(clippy::too_many_arguments)]
fn build_uniforms(
    cur_frame: &LayoutFrame,
    theme: &ThemeConfig,
    scale: f32,
    slide: [f32; 2],
    capsule_scale_k: f32,
    dim_alpha: f32,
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
        [
            (smooth_span * scale) * 0.5 * capsule_scale_k,
            (island.height * scale) * 0.5 * capsule_scale_k,
        ]
    } else {
        [
            (island.width * scale) * 0.5 * capsule_scale_k,
            (smooth_span * scale) * 0.5 * capsule_scale_k,
        ]
    };
    let rel_cx = (island.x + island.width * 0.5 - cur_frame.surface_bounds.x) * scale + slide[0];
    let rel_cy = (island.y + island.height * 0.5 - cur_frame.surface_bounds.y) * scale + slide[1];
    let presence = guard.hover_presence.value.clamp(0.0, 1.0);
    let leave_melt = (1.0 - presence) * 180.0 * scale;
    let cursor_pos = if guard.cursor_tracker_init {
        [
            (guard.cursor_smooth_x.value - cur_frame.surface_bounds.x) * scale + slide[0],
            (guard.cursor_smooth_y.value - cur_frame.surface_bounds.y) * scale
                + slide[1]
                + leave_melt,
        ]
    } else {
        [rel_cx, rel_cy + 180.0 * scale]
    };
    MaterialUniforms {
        surface_size: [sw as f32, sh as f32],
        panel_center: [rel_cx, rel_cy],
        panel_half_size,
        cursor_pos,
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
        dim_factor: dim_alpha,
        time_sec,
    }
}
