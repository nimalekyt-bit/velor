use config::ThemeConfig;
use core_types::{DipRect, DockPosition, LayoutMode, MonitorInfo, PhysicalRect};
use physics::layout::LayoutFrame;
use render_engine::capture_dxgi::DesktopCaptureRoi;
use render_engine::dcomp_surface::PresentOutcome;
use render_engine::hdr_tonemap::HdrOutputInfo;
use render_engine::icon_atlas::IconGpuCache;
use render_engine::materials::IconDrawItem;
use render_engine::{
    D2DOverlayRenderer, DCompSurface, GpuDevice, IndicatorDrawItem, MaterialFrameParams,
    MaterialUniforms, PanelRenderEngine, RenderFrameRequest, RenderScheduler,
};
mod app_icons;
use app_icons::ensure_icon_uploaded;

use crate::glow_style::{
    ResolvedIconGlow, build_dock_dividers, icon_hide_wave_offset, resolve_icon_glow,
};
use crate::state::VelorAppState;

mod backdrop;
pub(crate) mod resonance;
pub use backdrop::capture_static_roi;
pub use backdrop::check_dock_cover;

pub struct RenderContext {
    pub sound: [f32; 4],
    pub sound_glass: [f32; 4],
    pub wallpapers: render_engine::capture_dxgi::WallpaperFrames,
    pub gpu: GpuDevice,
    pub dcomp: DCompSurface,
    pub render_engine: PanelRenderEngine,
    pub overlay: Option<D2DOverlayRenderer>,
    pub capture: Option<DesktopCaptureRoi>,
    pub icon_cache: IconGpuCache,
    pub scheduler: RenderScheduler,
    pub hdr_info: HdrOutputInfo,
    pub use_capture: bool,
    pub capture_allowed: bool,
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

#[allow(clippy::too_many_lines)]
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
    let (slide, capsule_scale_k, dim_alpha) =
        crate::dock_drop_ui::compute_dock_motion(dt, island, scale, guard);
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
                glow_params: item.glow_params,
                srv,
            })
        })
        .collect();

    let (sw, sh) = rctx.dcomp.size();
    let has_live_bg = rctx
        .capture
        .as_ref()
        .is_some_and(|c| c.has_valid_frame && (c.desktop_frame || !guard.dock_covered));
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
        rctx.hdr_info.specular_headroom_scale,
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
    let music = guard.config.audio_reactive_dock
        && guard.audio_peak > 0.015
        && guard.config.sound_surface != "off";
    let mut request = RenderFrameRequest {
        device: &rctx.gpu.device,
        context: &rctx.gpu.context,
        rtv: rctx.dcomp.rtv(),
        width: sw,
        height: sh,
        bg_srv,
        bg_generation: rctx.capture.as_ref().map_or(0, |c| c.generation),
        frame: &frame_params,
        icons: if music { &[] } else { &srv_items },
        indicators: &indicators,
    };
    rctx.render_engine.render_frame(&request);
    if music {
        crate::dock_fx::draw_audio_layer(cur_frame, theme, scale, dim_alpha, slide, guard, rctx);
        request.icons = &srv_items;
        rctx.render_engine.composite_icons(&request);
    }
    guard.hovered_anchor_screen = hovered_tip.as_ref().map(|(_, pos)| {
        (
            mon.bounds.left + (cur_frame.surface_bounds.x * scale) as i32 + pos[0] as i32,
            mon.bounds.top + (cur_frame.surface_bounds.y * scale) as i32 + pos[1] as i32,
        )
    });
    crate::dock_drop_ui::sync_tooltip_target(guard, &hovered_tip, scale, rctx.overlay.as_ref());
    present_with_overlays(
        (cur_frame, theme, scale, dim_alpha, time_sec, dt),
        slide,
        &draw_icons,
        render_start,
        guard,
        rctx,
    );
}

fn present_with_overlays(
    p: (&LayoutFrame, &ThemeConfig, f32, f32, f32, f32),
    slide: [f32; 2],
    draw_icons: &[PreparedIconDraw],
    render_start: std::time::Instant,
    guard: &mut VelorAppState,
    rctx: &mut RenderContext,
) {
    let (cur_frame, theme, scale, dim_alpha, time_sec, dt) = p;
    crate::dock_fx::draw_dock_fx_overlays(
        cur_frame, theme, scale, dim_alpha, time_sec, slide, guard, rctx,
    );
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
    crate::wireframe_ui::draw_wireframe_overlay(cur_frame, scale, guard, rctx);
    if guard.secondary_pass {
        if rctx.dcomp.present_immediate().is_err() {
            guard.gpu_recovery_needed |= rctx.gpu.is_device_lost();
        }
        return;
    }
    if matches!(rctx.dcomp.present_checked(), PresentOutcome::DeviceLost(_)) {
        guard.gpu_recovery_needed = true;
    }
    guard.update_perf_metrics(dt, render_start);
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
    glow_params: [f32; 4],
    badge_count: u32,
}

type TooltipAnchor = Option<(String, [f32; 2])>;

pub(crate) fn compute_icon_geometry(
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
        glow_params: [glow.params[0], glow.params[1], glow.params[2], 2.0],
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
    _theme: &ThemeConfig,
    scale: f32,
    slide: [f32; 2],
    guard: &VelorAppState,
    glow: ResolvedIconGlow,
    draw_icons: &mut Vec<PreparedIconDraw>,
    _indicators: &mut Vec<IndicatorDrawItem>,
    hovered_tip: &mut TooltipAnchor,
) {
    let (sb, base) = (cur_frame.surface_bounds, cur_frame.effective_icon_size);
    let (x_dip, y_dip, sz_dip, _smooth_axis) =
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
    let focus = guard
        .icon_focus
        .get(idx)
        .map_or(0.0, |s| s.value.clamp(0.0, 1.0));
    let active_energy = if app.window_count > 0 {
        0.18 + focus * 0.82
    } else {
        0.0
    };
    let hl = guard
        .icon_glows
        .get(idx)
        .map_or((sz_dip / base - 1.0).max(0.0), |s| s.value);
    let elevation = ((sz_dip / base - 1.0) * 1.7
        + guard
            .icon_bounce_y
            .get(idx)
            .map_or(0.0, |s| s.value / base * 2.0))
    .clamp(0.0, 1.0);
    let mut params = glow.params;
    params[3] = if guard.config.animation_preset == config::schema::AnimationPreset::ReduceMotion {
        -1.0
    } else {
        1.0 + elevation
    };
    let (pos, size) = app_icons::placement(guard, idx, [px, py], sz_dip, base, scale, elevation);
    draw_icons.push(PreparedIconDraw {
        key: app.exe_path.clone(),
        pos,
        size: [size, size],
        highlight: hl,
        opacity: 1.0,
        glow_color: glow.color1,
        glow_color2: glow.color2,
        glow_mode: glow.mode,
        phase_offset: idx as f32 * 0.65,
        active_energy,
        glow_params: params,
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
        let peak =
            cur_frame.effective_icon_size * scale * guard.config.magnification_scale.max(1.24);
        ensure_icon_uploaded(app, guard.config.uniform_macos_icons, peak, rctx);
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
    hdr_specular_scale: f32,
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
        tint_color: [
            theme.tint_color[0],
            theme.tint_color[1],
            theme.tint_color[2],
            (theme.tint_color[3] * theme.opacity_scale).clamp(0.0, 1.0),
        ],
        rim_color: theme.rim_color,
        accent_color: theme.accent_color,
        corner_radius: theme.corner_radius * scale,
        squircle_power: theme.squircle_power,
        refraction_ior: theme.refraction_ior,
        chromatic_aberration: theme.chromatic_aberration,
        specular_strength: theme.specular_strength
            * hdr_specular_scale
            * (1. + crate::dock_fx::light(guard, 1)),
        background_luma: if has_live_bg {
            guard.background_luma
        } else {
            -1.0
        },
        dim_factor: dim_alpha,
        time_sec,
        resonance: resonance::parameters(guard, false),
    }
}
