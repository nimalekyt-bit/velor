use super::{OverlayDrawCmd, OverlayTextAlign, PopupAction, PopupItem};

pub(super) struct RowRect {
    pub y: f32,
    pub h: f32,
    pub action: Option<PopupAction>,
}

pub(super) fn measure_popup_rows(
    items: &[PopupItem],
    scale: f32,
    overlay: Option<&render_engine::D2DOverlayRenderer>,
) -> (f32, f32, Vec<RowRect>) {
    let max_w = items
        .iter()
        .filter_map(|i| match i {
            PopupItem::Action {
                label, shortcut, ..
            } => {
                let lbl_w = overlay
                    .and_then(|ov| ov.measure_text_width(label, 13.0 * scale, false))
                    .map(|px| px / scale)
                    .unwrap_or_else(|| label.chars().count() as f32 * 7.6);
                let sc_w = if shortcut.is_empty() { 0.0 } else { 62.0 };
                Some(lbl_w + sc_w + 52.0)
            }
            PopupItem::Separator => None,
        })
        .fold(0.0_f32, f32::max);
    let w_dip = max_w.clamp(240.0, 380.0);
    let mut h_dip = 14.0_f32;
    let mut rows = Vec::with_capacity(items.len());
    let mut cur_y = 7.0_f32;
    for item in items {
        match item {
            PopupItem::Separator => {
                rows.push(RowRect {
                    y: cur_y,
                    h: 9.0,
                    action: None,
                });
                cur_y += 9.0;
                h_dip += 9.0;
            }
            PopupItem::Action { action, .. } => {
                rows.push(RowRect {
                    y: cur_y,
                    h: 28.0,
                    action: Some(action.clone()),
                });
                cur_y += 28.0;
                h_dip += 28.0;
            }
        }
    }
    (w_dip, h_dip, rows)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn push_popup_row(
    item: &PopupItem,
    y: f32,
    h: f32,
    sw: f32,
    s: f32,
    alpha: f32,
    text_col: [f32; 4],
    hint_col: [f32; 4],
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    match item {
        PopupItem::Separator => cmds.push(OverlayDrawCmd::Line {
            x1: 12.0 * s,
            y1: y + h * 0.5,
            x2: sw - 12.0 * s,
            y2: y + h * 0.5,
            width: s,
            color: [text_col[0], text_col[1], text_col[2], 0.14 * alpha],
        }),
        PopupItem::Action {
            label,
            shortcut,
            checked,
            ..
        } => {
            if *checked {
                cmds.push(OverlayDrawCmd::Text {
                    text: "✓".to_owned(),
                    x: 10.0 * s,
                    y,
                    w: 18.0 * s,
                    h,
                    color: text_col,
                    size_px: 12.5 * s,
                    bold: true,
                    align: OverlayTextAlign::Center,
                });
            }
            let hint_w = if shortcut.is_empty() { 0.0 } else { 58.0 * s };
            cmds.push(OverlayDrawCmd::Text {
                text: label.clone(),
                x: 28.0 * s,
                y,
                w: sw - 38.0 * s - hint_w,
                h,
                color: text_col,
                size_px: 13.0 * s,
                bold: false,
                align: OverlayTextAlign::Left,
            });
            if !shortcut.is_empty() {
                cmds.push(OverlayDrawCmd::Text {
                    text: (*shortcut).to_owned(),
                    x: sw - 14.0 * s - hint_w,
                    y,
                    w: hint_w,
                    h,
                    color: hint_col,
                    size_px: 11.5 * s,
                    bold: false,
                    align: OverlayTextAlign::Right,
                });
            }
        }
    }
}
