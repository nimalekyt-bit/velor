use super::*;

impl ControlCenterPopup {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_overlay(
        &self,
        alpha: f32,
        dark: bool,
        i18n: &I18nService,
        guard: &VelorAppState,
        theme: &ThemeConfig,
        rctx: &RenderContext,
    ) {
        let Some(ref overlay) = rctx.overlay else {
            return;
        };
        let Ok(surface) = self.dcomp.backbuffer_surface() else {
            return;
        };
        let fg = if dark || guard.background_luma < 0.62 {
            [1.0, 1.0, 1.0, 0.98 * alpha]
        } else {
            [0.09, 0.11, 0.16, 0.96 * alpha]
        };
        let mut cmds = build_control_center_cmds(&CcDrawCtx {
            s: self.scale,
            alpha,
            fg,
            sub: [fg[0], fg[1], fg[2], 0.76 * alpha],
            net_online: self.net_online,
            desktop_hidden: self.desktop_hidden,
            brightness: self.brightness,
            has_album_art: !self.art_key.is_empty(),
            volume: self.volume,
            muted: self.muted,
            mixer_open: self.mixer_open,
            sessions: &self.sessions,
            now_playing: self.now_playing.as_ref(),
            i18n,
            guard,
            theme,
        });
        let pad_px = FLOATING_SHADOW_PAD * self.scale;
        offset_overlay_cmds(
            &mut cmds,
            pad_px,
            pad_px - (1.0 - alpha) * 14.0 * self.scale,
        );
        overlay.draw_on_surface(&surface, &cmds);
    }
}

pub(super) fn art_icon_items<'a>(
    cache: &'a IconGpuCache,
    key: &str,
    pad_px: f32,
    scale: f32,
    alpha: f32,
) -> Vec<IconDrawItem<'a>> {
    if key.is_empty() {
        return Vec::new();
    }
    let Some(srv) = cache.get(key) else {
        return Vec::new();
    };
    let art_slide = -(1.0 - alpha) * (12.0 + 26.0 * 0.025) * scale;
    vec![IconDrawItem::plain(
        [pad_px + 204.0 * scale, pad_px + 26.0 * scale + art_slide],
        [44.0 * scale, 44.0 * scale],
        0.0,
        alpha,
        srv,
    )]
}
