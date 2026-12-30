mod icons;
use super::*;
struct Canvas<'a> {
    metrics: &'a render_engine::D2DOverlayRenderer,
    out: Vec<OverlayDrawCmd>,
    s: f32,
    alpha: f32,
    fg: [f32; 4],
    focus: usize,
    layout: Layout,
    i18n: &'a I18nService,
}
#[allow(clippy::too_many_arguments)]
pub(super) fn commands(
    snapshot: &Snapshot,
    layout: Layout,
    offset: usize,
    focus: usize,
    s: f32,
    alpha: f32,
    theme: &ThemeConfig,
    background_luma: f32,
    i18n: &I18nService,
    metrics: &render_engine::D2DOverlayRenderer,
) -> Vec<OverlayDrawCmd> {
    let ink = ink(theme, background_luma);
    let mut fg = ink.fg;
    fg[3] *= alpha;
    let mut c = Canvas {
        metrics,
        out: vec![],
        s,
        alpha,
        fg,
        focus,
        layout,
        i18n,
    };
    c.out.push(OverlayDrawCmd::RoundedPill {
        x: 0.,
        y: 0.,
        w: W * s,
        h: layout.height * s,
        radius: 22. * s,
        fill: [
            ink.scrim[0],
            ink.scrim[1],
            ink.scrim[2],
            ink.scrim[3] * alpha,
        ],
        border: [0.; 4],
    });
    c.header(snapshot);
    if layout.rows == 0 {
        c.empty(snapshot);
    } else {
        c.history(snapshot, offset);
    }
    c.footer(snapshot.access);
    c.out
}
impl Canvas<'_> {
    fn text(&mut self, text: String, rect: [f32; 4], size: f32, bold: bool) {
        self.text_aligned(text, rect, size, bold, OverlayTextAlign::Left);
    }
    fn text_aligned(
        &mut self,
        text: String,
        rect: [f32; 4],
        size: f32,
        bold: bool,
        align: OverlayTextAlign,
    ) {
        let [x, y, w, h] = rect;
        let s = self.s;
        self.out.push(OverlayDrawCmd::Text {
            text,
            x: x * s,
            y: y * s,
            w: w * s,
            h: h * s,
            color: self.fg,
            size_px: size * s,
            bold,
            align,
        });
    }
    fn button(&mut self, rect: [f32; 4], index: usize) {
        let [x, y, w, h] = rect;
        let s = self.s;
        let fg = self.fg;
        self.out.push(OverlayDrawCmd::RoundedPill {
            x: x * s,
            y: y * s,
            w: w * s,
            h: h * s,
            radius: 9. * s,
            fill: [fg[0], fg[1], fg[2], 0.10 * self.alpha],
            border: [
                fg[0],
                fg[1],
                fg[2],
                if self.focus == index {
                    0.45 * self.alpha
                } else {
                    0.12 * self.alpha
                },
            ],
        });
    }
    fn header(&mut self, snapshot: &Snapshot) {
        self.text(
            self.i18n.text("notifications-title"),
            [18., 10., W - 36., 28.],
            17.,
            true,
        );
        for (i, (y, key, value)) in [
            (50., "notifications-dnd-title", snapshot.dnd),
            (96., "notifications-focus-title", snapshot.focus),
        ]
        .into_iter()
        .enumerate()
        {
            self.tile(i, y, key, value);
        }
    }
    fn tile(&mut self, index: usize, y: f32, key: &str, value: Option<bool>) {
        let state = self.i18n.text(match value {
            Some(true) => "notifications-on",
            Some(false) => "notifications-off",
            None => "notifications-managed",
        });
        self.button([12., y, W - 24., 40.], index);
        if value == Some(true) {
            self.out.push(OverlayDrawCmd::RoundedPill {
                x: 22. * self.s,
                y: (y + 9.) * self.s,
                w: 22. * self.s,
                h: 22. * self.s,
                radius: 7. * self.s,
                fill: [0.25, 0.60, 0.88, 0.24 * self.alpha],
                border: [0.42, 0.74, 1., 0.22 * self.alpha],
            });
        }
        icons::tile(
            &mut self.out,
            index,
            [33. * self.s, (y + 20.) * self.s],
            self.s,
            self.fg,
        );
        let status_w = (self
            .metrics
            .measure_text_width(&state, 11. * self.s, false)
            .unwrap_or(120. * self.s)
            / self.s)
            .min(136.);
        let right = W - 43.;
        self.text(
            self.i18n.text(key),
            [53., y + 6., right - status_w - 72., 28.],
            12.,
            true,
        );
        if value == Some(true) {
            self.out.push(OverlayDrawCmd::RoundedPill {
                x: (right - status_w - 10.) * self.s,
                y: (y + 10.) * self.s,
                w: (status_w + 14.) * self.s,
                h: 20. * self.s,
                radius: 10. * self.s,
                fill: [0.22, 0.56, 0.94, 0.30 * self.alpha],
                border: [0.45, 0.78, 1., 0.32 * self.alpha],
            });
            self.text_aligned(
                state,
                [right - status_w - 10., y + 6., status_w + 14., 28.],
                10.5,
                true,
                OverlayTextAlign::Center,
            );
        } else {
            self.text_aligned(
                state,
                [right - status_w, y + 6., status_w, 28.],
                11.,
                false,
                OverlayTextAlign::Right,
            );
        }
        icons::chevron(
            &mut self.out,
            [(W - 27.) * self.s, (y + 20.) * self.s],
            self.s,
            self.fg,
        );
    }
    fn empty(&mut self, snapshot: &Snapshot) {
        let s = self.s;
        let fg = self.fg;
        self.out.push(OverlayDrawCmd::RoundedPill {
            x: 12. * s,
            y: 148. * s,
            w: (W - 24.) * s,
            h: 64. * s,
            radius: 13. * s,
            fill: [fg[0], fg[1], fg[2], 0.055 * self.alpha],
            border: [fg[0], fg[1], fg[2], 0.09 * self.alpha],
        });
        self.out.push(OverlayDrawCmd::Bell {
            cx: 34. * s,
            cy: 180. * s,
            scale: s * 1.05,
            color: [fg[0], fg[1], fg[2], fg[3] * 0.7],
        });
        let key = if snapshot.action_failed {
            "notifications-action-failed"
        } else if snapshot.access == Access::Allowed {
            "notifications-empty"
        } else if snapshot.access == Access::NoIdentity {
            "notifications-no-identity-short"
        } else {
            snapshot.access.key()
        };
        let text = self.i18n.text(key);
        let lines = wrap(&text, (W - 82.) * s, |t| {
            self.metrics
                .measure_text_width(t, 12. * s, false)
                .unwrap_or(0.)
        });
        let count = lines.len().min(3);
        for (i, line) in lines.into_iter().take(count).enumerate() {
            self.text(
                line,
                [
                    56.,
                    148. + (64. - count as f32 * 16.) * 0.5 + i as f32 * 16.,
                    W - 82.,
                    16.,
                ],
                12.,
                false,
            );
        }
    }
    fn wrapped(&mut self, text: &str, rect: [f32; 4], size: f32, bold: bool) {
        let [x, y, w, h] = rect;
        let lines = wrap(text, w * self.s, |text| {
            self.metrics
                .measure_text_width(text, size * self.s, bold)
                .unwrap_or(text.chars().count() as f32 * size * 0.55 * self.s)
        });
        let leading = size + 4.;
        for (index, line) in lines.into_iter().take((h / leading) as usize).enumerate() {
            self.text(
                line,
                [x, y + index as f32 * leading, w, leading],
                size,
                bold,
            );
        }
    }
    fn history(&mut self, snapshot: &Snapshot, offset: usize) {
        let heading = if snapshot.access == Access::Allowed {
            format!(
                "{}  ·  {}",
                self.i18n.text("notifications-history"),
                snapshot.entries.len()
            )
        } else {
            self.i18n.text("notifications-history")
        };
        self.text(heading, [18., 148., W - 36., 24.], 12., true);
        for (row, entry) in snapshot.entries.iter().skip(offset).take(ROWS).enumerate() {
            let y = layout::LIST_Y + row as f32 * layout::ROW_H;
            let s = self.s;
            let fg = self.fg;
            self.out.push(OverlayDrawCmd::RoundedPill {
                x: 12. * s,
                y: y * s,
                w: (W - 24.) * s,
                h: 66. * s,
                radius: 11. * s,
                fill: [fg[0], fg[1], fg[2], 0.065 * self.alpha],
                border: [fg[0], fg[1], fg[2], 0.09 * self.alpha],
            });
            self.out.push(OverlayDrawCmd::Circle {
                cx: 23. * s,
                cy: (y + 18.) * s,
                r: 2.8 * s,
                fill: [0.36, 0.72, 1., 0.92 * self.alpha],
            });
            self.text(
                caption(&entry.app, &entry.title),
                [32., y + 7., W - 54., 22.],
                12.,
                true,
            );
            self.wrapped(&entry.body, [22., y + 30., W - 44., 32.], 11., false);
        }
    }
    fn footer(&mut self, access: Access) {
        for (i, (x, key)) in [
            (12., "notifications-settings"),
            (
                W / 2. + 4.,
                if access == Access::Unspecified {
                    "notifications-grant"
                } else {
                    "notifications-refresh"
                },
            ),
        ]
        .into_iter()
        .enumerate()
        {
            self.button([x, self.layout.footer(), W / 2. - 16., 34.], i + 2);
            self.text_aligned(
                self.i18n.text(key),
                [x + 6., self.layout.footer() + 3., W / 2. - 28., 28.],
                11.,
                true,
                OverlayTextAlign::Center,
            );
        }
    }
}
fn wrap(text: &str, width: f32, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let next = if line.is_empty() {
                word.into()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && measure(&next) > width {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        if !line.is_empty() {
            out.push(line);
        }
    }
    out
}
fn ink(theme: &ThemeConfig, background_luma: f32) -> render_engine::glass::Ink {
    render_engine::glass::Contrast::default().resolve(
        render_engine::glass::Sample::flat(background_luma),
        [
            theme.tint_color[0],
            theme.tint_color[1],
            theme.tint_color[2],
            0.72,
        ],
        1.,
        true,
    )
}
fn caption(app: &str, title: &str) -> String {
    [app, title]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn access_status_wrap_preserves_all_words_in_both_locales() {
        for locale in ["ru", "en"] {
            let i18n = I18nService::new(locale, None);
            let status = i18n.text("notifications-no-identity");
            let lines = wrap(&status, W - 36., |s| s.chars().count() as f32 * 6.5);
            assert!(lines.len() > 1 && lines.len() <= 4);
            assert_eq!(lines.join(" "), status);
            assert!(
                lines
                    .iter()
                    .all(|s| s.chars().count() as f32 * 6.5 <= W - 36.)
            );
        }
    }
    #[test]
    fn colored_tints_use_all_channels_and_the_backdrop() {
        let mut theme = crate::popup_frames::theme("dark");
        theme.tint_color = [0.01, 0.96, 0.92, 0.72];
        assert!(ink(&theme, 0.9).fg[0] < 0.5);
        theme.tint_color = [0.01, 0.02, 0.06, 0.72];
        assert!(ink(&theme, 0.02).fg[0] > 0.5);
        assert_eq!(caption("", "Title"), "Title");
        assert_eq!(caption("App", ""), "App");
        assert_eq!(caption("", ""), "");
    }
}
