use super::*;
impl SpotlightPopup {
    pub(super) fn draw_search_body(
        &self,
        i18n: &I18nService,
        alpha: f32,
        fg: [f32; 4],
        sub: [f32; 4],
        icon_rows: &[usize],
        cmds: &mut Vec<OverlayDrawCmd>,
    ) {
        let s = self.scale;
        if let Some(text) = &self.notice {
            cmds.push(OverlayDrawCmd::Text {
                text: text.clone(),
                x: (SPOT_W_DIP - 176.) * s,
                y: 16. * s,
                w: 154. * s,
                h: 34. * s,
                color: fg,
                size_px: 12. * s,
                bold: true,
                align: OverlayTextAlign::Right,
            });
        }
        let clip_h = (self.height_spring.value - SPOT_EMPTY_H_DIP).max(0.0);
        if clip_h > 0.0 {
            cmds.push(OverlayDrawCmd::PushClipRounded {
                x: 0.0,
                y: SPOT_EMPTY_H_DIP * s,
                w: SPOT_W_DIP * s,
                h: clip_h * s,
                radius: 0.0,
            });
            if self.total() == 0 {
                let text = if i18n.active_locale().starts_with("ru") {
                    "Нет совпадений. Попробуйте другое название."
                } else {
                    "No matches. Try another name."
                };
                cmds.push(OverlayDrawCmd::Text {
                    text: text.into(),
                    x: 24. * s,
                    y: (SPOT_EMPTY_H_DIP + 6.) * s,
                    w: (SPOT_W_DIP - 48.) * s,
                    h: SPOT_ROW_H_DIP * s,
                    color: sub,
                    size_px: 13. * s,
                    bold: false,
                    align: OverlayTextAlign::Left,
                });
            } else {
                self.push_results_overlay(s, alpha, fg, sub, icon_rows, cmds);
            }
            cmds.push(OverlayDrawCmd::PopClip);
        }
    }
    fn push_results_overlay(
        &self,
        s: f32,
        alpha: f32,
        fg: [f32; 4],
        sub: [f32; 4],
        icon_rows: &[usize],
        cmds: &mut Vec<OverlayDrawCmd>,
    ) {
        let count = self.visible_count();
        if count == 0 {
            return;
        }
        cmds.push(OverlayDrawCmd::Line {
            x1: 18.0 * s,
            y1: SPOT_EMPTY_H_DIP * s,
            x2: (SPOT_W_DIP - 18.0) * s,
            y2: SPOT_EMPTY_H_DIP * s,
            width: 1.0 * s,
            color: [fg[0], fg[1], fg[2], 0.14 * alpha],
        });
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: if self.in_history() { 57. * s } else { 12. * s },
            y: self.sel_y.value * s,
            w: (SPOT_W_DIP - if self.in_history() { 69. } else { 24.0 }) * s,
            h: (SPOT_ROW_H_DIP - 4.0) * s,
            radius: 10.0 * s,
            fill: [0.01, 0.36, 0.83, 0.96 * alpha],
            border: [1.0, 1.0, 1.0, 0.18 * alpha],
        });
        if self.total() > SPOT_MAX_ROWS {
            let track = count as f32 * SPOT_ROW_H_DIP - 6.0;
            let height = (track * count as f32 / self.total() as f32).max(18.0);
            let travel = (track - height) * self.offset as f32 / (self.total() - count) as f32;
            cmds.push(OverlayDrawCmd::RoundedPill {
                x: (SPOT_W_DIP - 9.0) * s,
                y: (SPOT_EMPTY_H_DIP + 7.0 + travel) * s,
                w: 3.0 * s,
                h: height * s,
                radius: 1.5 * s,
                fill: [fg[0], fg[1], fg[2], 0.35 * alpha],
                border: [0.0; 4],
            });
        }
        for row_idx in 0..count {
            if let Some(entry) = self.entry_at_row(row_idx) {
                push_spot_row(
                    row_idx,
                    row_idx + self.offset == self.selected,
                    icon_rows.contains(&row_idx),
                    entry,
                    SPOT_W_DIP,
                    SPOT_EMPTY_H_DIP,
                    SPOT_ROW_H_DIP,
                    s,
                    alpha,
                    fg,
                    sub,
                    cmds,
                );
            }
        }
    }
}
