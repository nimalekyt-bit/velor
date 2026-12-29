use super::*;
#[allow(clippy::too_many_arguments)]
pub(super) fn build_uniforms(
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
