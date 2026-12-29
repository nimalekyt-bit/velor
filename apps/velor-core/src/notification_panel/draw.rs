use super::*;
struct Canvas<'a> {
    metrics: &'a render_engine::D2DOverlayRenderer,
    out: Vec<OverlayDrawCmd>,
    s: f32,
    alpha: f32,
    fg: [f32; 4],
    focus: usize,
    i18n: &'a I18nService,
}
#[allow(clippy::too_many_arguments)]
pub(super) fn commands(
    snapshot: &Snapshot,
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
        i18n,
    };
    c.out.push(OverlayDrawCmd::RoundedPill {
        x: 0.,
        y: 0.,
        w: W * s,
        h: H * s,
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
    c.history(snapshot, offset);
    c.footer(snapshot.access);
    c.out
}
impl Canvas<'_> {
    fn text(&mut self, text: String, rect: [f32; 4], size: f32, bold: bool) {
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
            align: OverlayTextAlign::Left,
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
            (44., "notifications-dnd", snapshot.dnd),
            (82., "notifications-focus", snapshot.focus),
        ]
        .into_iter()
        .enumerate()
        {
            let state = self.i18n.text(match value {
                Some(true) => "notifications-on",
                Some(false) => "notifications-off",
                None => "notifications-managed",
            });
            self.button([12., y, W - 24., 34.], i);
            self.text(
                format!("{} · {} ›", self.i18n.text(key), state),
                [24., y + 3., W - 48., 28.],
                12.,
                true,
            );
        }
        let status = self.i18n.text(if snapshot.action_failed {
            "notifications-action-failed"
        } else {
            snapshot.access.key()
        });
        let lines = wrap(&status, (W - 36.) * self.s, |text| {
            self.metrics
                .measure_text_width(text, 12. * self.s, false)
                .unwrap_or(text.chars().count() as f32 * 7. * self.s)
        });
        for (index, line) in lines.into_iter().take(4).enumerate() {
            self.text(
                line,
                [18., 128. + index as f32 * 16., W - 36., 16.],
                12.,
                false,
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
        self.text(heading, [18., 202., W - 36., 24.], 12., true);
        if snapshot.access == Access::Allowed && snapshot.entries.is_empty() {
            self.text(
                self.i18n.text("notifications-empty"),
                [18., 240., W - 36., 54.],
                12.,
                false,
            );
        }
        for (row, entry) in snapshot.entries.iter().skip(offset).take(ROWS).enumerate() {
            let y = 234. + row as f32 * 74.;
            let s = self.s;
            let fg = self.fg;
            self.out.push(OverlayDrawCmd::RoundedPill {
                x: 12. * s,
                y: y * s,
                w: (W - 24.) * s,
                h: 68. * s,
                radius: 10. * s,
                fill: [fg[0], fg[1], fg[2], 0.06 * self.alpha],
                border: [0.; 4],
            });
            self.text(
                caption(&entry.app, &entry.title),
                [22., y + 4., W - 44., 22.],
                12.,
                true,
            );
            self.text(entry.body.clone(), [22., y + 28., W - 44., 36.], 11., false);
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
            self.button([x, 544., W / 2. - 16., 34.], i + 2);
            self.text(
                self.i18n.text(key),
                [x + 12., 547., W / 2. - 40., 28.],
                11.,
                true,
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
