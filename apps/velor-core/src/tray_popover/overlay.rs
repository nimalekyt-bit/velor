use super::*;
impl TrayPopover {
    pub(super) fn draw_overlay(
        &self,
        alpha: f32,
        dark: bool,
        i18n: &I18nService,
        rctx: &RenderContext,
        theme: &ThemeConfig,
    ) {
        let Some(ref overlay) = rctx.overlay else {
            return;
        };
        let Ok(surface) = self.dcomp.backbuffer_surface() else {
            return;
        };
        let s = self.scale;
        let start = self.scroll_row * COLS;
        let vis_slice = &self.entries[start.min(self.entries.len())..];
        let has_hover_name = self
            .hovered_idx
            .and_then(|i| vis_slice.get(i))
            .is_some_and(|e| !e.tooltip.trim().is_empty() || !e.process_name.is_empty());
        let focus = self.motion.levels();
        let mut cmds = build_tray_chrome_cmds(TrayChromeParams {
            title: i18n.text("tray-title"),
            count: self.entries.len(),
            footer: tray_footer_label(vis_slice, self.hovered_idx, i18n),
            has_hover_name,
            first_row: self.scroll_row,
            inner_h: self.inner_h,
            scale: s,
            alpha,
            dark,
            accent: theme.accent_color,
            focus: &focus[..vis_slice.len().min(COLS * ROWS)],
            refresh: self.motion.refresh_level(),
            turn: self.motion.turn(),
        });
        for (idx, entry) in vis_slice.iter().take(COLS * ROWS).enumerate() {
            if entry.icon_rgba.is_none() || self.tray_icons.get(&entry.key).is_none() {
                crate::tray_chrome::push_missing_icon(&mut cmds, idx, entry, alpha, s);
            }
        }
        offset_overlay_cmds(
            &mut cmds,
            FLOATING_SHADOW_PAD * s,
            (FLOATING_SHADOW_PAD + self.motion.slide(alpha)) * s,
        );
        overlay.draw_on_surface(&surface, &cmds);
    }
}
