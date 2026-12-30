use super::*;
use plugins_api::{UiNode, WidgetHost};
use render_engine::OverlayTextAlign;
#[derive(Default)]
pub(super) struct Widgets {
    source: Option<config::schema::NoteSettings>,
    host: WidgetHost,
}
impl Widgets {
    pub(super) fn sync(&mut self, cfg: &config::schema::NoteSettings) -> bool {
        if self.source.as_ref() == Some(cfg) {
            return false;
        }
        self.source = Some(cfg.clone());
        if cfg.enabled && !cfg.text.trim().is_empty() {
            self.host
                .publish(plugins_api::note(&cfg.text))
                .unwrap_or(false)
        } else {
            self.host.remove("builtin.note")
        }
    }
    pub(super) fn place(&self, zones: &mut Vec<(TopZone, f32, f32)>) {
        let Some(widget) = self.host.get("builtin.note") else {
            return;
        };
        let left = zones
            .iter()
            .filter(|z| {
                matches!(
                    z.0,
                    TopZone::System
                        | TopZone::File
                        | TopZone::View
                        | TopZone::Windows
                        | TopZone::Desktops
                )
            })
            .map(|z| z.2)
            .fold(0., f32::max)
            + 8.;
        let right = zones
            .iter()
            .filter(|z| matches!(z.0, TopZone::Notifications | TopZone::Tray))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(left, |z| z.1)
            - 8.;
        let width = widget.width_dip().min(right - left - 150.);
        if width >= 64. {
            zones.push((TopZone::Widget, left, left + width));
        }
    }
    pub(super) fn draw(&self, rect: [f32; 4], s: f32, fg: [f32; 4], out: &mut Vec<OverlayDrawCmd>) {
        let Some(widget) = self.host.get("builtin.note") else {
            return;
        };
        let [x, y, w, h] = rect;
        out.push(OverlayDrawCmd::RoundedPill {
            x,
            y: y + 4. * s,
            w,
            h: h - 8. * s,
            radius: 6. * s,
            fill: [fg[0], fg[1], fg[2], 0.085],
            border: [fg[0], fg[1], fg[2], 0.16],
        });
        out.push(OverlayDrawCmd::PushClipRounded {
            x,
            y,
            w,
            h,
            radius: 7. * s,
        });
        draw(widget.root(), [x + 5. * s, y, w - 10. * s, h], s, fg, out);
        out.push(OverlayDrawCmd::PopClip);
    }
}
fn draw_icon(
    name: &str,
    x: f32,
    y: f32,
    h: f32,
    s: f32,
    fg: [f32; 4],
    out: &mut Vec<OverlayDrawCmd>,
) -> f32 {
    let cx = x + 7. * s;
    let cy = y + h * 0.5;
    match name {
        "clock" => {
            out.push(OverlayDrawCmd::StrokeCircle {
                cx,
                cy,
                r: 4.5 * s,
                width: 1.2 * s,
                color: fg,
            });
            out.push(OverlayDrawCmd::Line {
                x1: cx,
                y1: cy,
                x2: cx,
                y2: cy - 2.6 * s,
                width: 1.15 * s,
                color: fg,
            });
            out.push(OverlayDrawCmd::Line {
                x1: cx,
                y1: cy,
                x2: cx + 2.0 * s,
                y2: cy + 1.0 * s,
                width: 1.15 * s,
                color: fg,
            });
        }
        "check" | "info" => {
            out.push(OverlayDrawCmd::Text {
                text: if name == "check" { "✓" } else { "i" }.into(),
                x,
                y,
                w: 14. * s,
                h,
                color: fg,
                size_px: 12. * s,
                bold: true,
                align: OverlayTextAlign::Center,
            });
        }
        _ => {
            out.push(OverlayDrawCmd::RoundedPill {
                x: cx - 4.4 * s,
                y: cy - 5.0 * s,
                w: 8.8 * s,
                h: 10.0 * s,
                radius: 1.8 * s,
                fill: [fg[0], fg[1], fg[2], fg[3] * 0.14],
                border: [fg[0], fg[1], fg[2], fg[3] * 0.85],
            });
            for dy in [-1.8_f32, 0.8, 3.0] {
                let lw = if dy > 2. { 2.6 } else { 4.8 };
                out.push(OverlayDrawCmd::Line {
                    x1: cx - 2.4 * s,
                    y1: cy + (dy - 0.5) * s,
                    x2: cx - 2.4 * s + lw * s,
                    y2: cy + (dy - 0.5) * s,
                    width: 1.05 * s,
                    color: fg,
                });
            }
        }
    }
    14. * s
}

fn draw(node: &UiNode, rect: [f32; 4], s: f32, fg: [f32; 4], out: &mut Vec<OverlayDrawCmd>) -> f32 {
    let [x, y, w, h] = rect;
    match node {
        UiNode::Text(text) => {
            let count = (w / (6.5 * s)).floor().max(0.) as usize;
            let mut label: String = text.chars().take(count).collect();
            if text.chars().count() > count && count > 0 {
                label.pop();
                label.push('…');
            }
            out.push(OverlayDrawCmd::Text {
                text: label,
                x,
                y,
                w,
                h,
                color: fg,
                size_px: 11. * s,
                bold: false,
                align: OverlayTextAlign::Left,
            });
            w.min(text.chars().count() as f32 * 6.5 * s)
        }
        UiNode::Icon { name } => draw_icon(name, x, y, h, s, fg, out),
        UiNode::Spacer { width_dip } => width_dip * s,
        UiNode::ProgressBar { value_0_to_1 } => {
            out.push(OverlayDrawCmd::RoundedPill {
                x,
                y: y + h * 0.4,
                w: w * value_0_to_1,
                h: h * 0.2,
                radius: 2. * s,
                fill: fg,
                border: [0.; 4],
            });
            w
        }
        UiNode::Row {
            spacing_dip,
            children,
        } => {
            let mut used = 0.;
            for child in children {
                if used >= w {
                    break;
                }
                used += draw(child, [x + used, y, w - used, h], s, fg, out) + spacing_dip * s;
            }
            used.min(w)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn configuration_events_are_the_only_widget_work_source() {
        let mut widgets = Widgets::default();
        let cfg = config::schema::NoteSettings {
            enabled: true,
            text: "Read chapter 3".into(),
        };
        assert!(widgets.sync(&cfg));
        for _ in 0..100 {
            assert!(!widgets.sync(&cfg));
        }
        let mut zones = vec![
            (TopZone::Desktops, 400., 464.),
            (TopZone::Notifications, 900., 928.),
        ];
        widgets.place(&mut zones);
        assert!(zones.iter().any(|z| z.0 == TopZone::Widget));
    }
    #[test]
    fn export_note_widget_frames() {
        let Some(mut studio) = crate::popup_frames::Studio::new() else {
            return;
        };
        studio.guard.config.widgets.note = config::schema::NoteSettings {
            enabled: true,
            text: "Читать · глава 3".into(),
        };
        for kind in crate::popup_frames::KINDS {
            let mut bar = TopBarController::create(
                &studio.mon,
                &studio.locale,
                true,
                &mut studio.guard,
                &studio.ctx,
            )
            .unwrap();
            bar.active_app = "Velor".into();
            bar.widgets.sync(&studio.guard.config.widgets.note);
            bar.compute_zones();
            let size = bar.dcomp.size();
            studio.background(bar.capture.as_mut().unwrap(), size, kind, "widget");
            bar.render(
                0.,
                &crate::popup_frames::theme(kind),
                &studio.guard,
                &mut studio.ctx,
                &studio.locale,
            );
            studio.save(size, kind, "widget-note");
        }
    }
}
