use super::*;
impl TopBarController {
    pub(super) fn draw_overlay(
        &self,
        theme: &ThemeConfig,
        guard: &VelorAppState,
        rctx: &RenderContext,
    ) {
        let Some(ref overlay) = rctx.overlay else {
            return;
        };
        let Ok(surface) = self.dcomp.backbuffer_surface() else {
            return;
        };
        let s = self.scale;
        let (sw, sh) = self.dcomp.size();
        let transparent = guard.config.top_bar_transparent;
        let fg = if transparent {
            if guard.background_luma < 0.62 {
                [1.0, 1.0, 1.0, 0.98]
            } else {
                [0.08, 0.10, 0.14, 0.96]
            }
        } else if is_dark_tint(theme.tint_color) {
            [0.96, 0.97, 1.0, 0.96]
        } else {
            [0.08, 0.10, 0.14, 0.96]
        };
        let rim = if transparent {
            [0.0; 4]
        } else {
            theme.rim_color
        };
        let mut cmds = self.build_header_cmds(s, sw as f32, sh as f32, fg, rim);
        let (vol, muted) = self
            .audio
            .map_or((0.5, false), |a| (a.volume_scalar, a.muted));
        for &(zone, x1, x2) in &self.zones {
            push_top_bar_zone(
                zone,
                x1 * s,
                (x2 - x1) * s,
                sh as f32,
                s,
                fg,
                &self.clock_text,
                &self.layout_tag,
                vol,
                muted,
                self.battery_pct,
                self.net_connected,
                self.tray_count,
                &mut cmds,
            );
        }
        if guard.config.perf_hud_enabled
            && let Some(&(_, tx1, _)) = self.zones.iter().find(|&&(z, _, _)| z == TopZone::Tray)
        {
            let snap = guard.snapshot(theme.material);
            push_perf_hud_pill(
                tx1,
                sh as f32,
                s,
                fg,
                snap.fps_estimate,
                snap.gpu_frame_ms,
                snap.working_set_mb,
                &mut cmds,
            );
        }
        crate::dock_fx::spectrum::header(
            guard,
            theme,
            s,
            [sw as f32, sh as f32],
            &self.zones,
            &mut cmds,
        );
        overlay.draw_on_surface(&surface, &cmds);
    }
}
