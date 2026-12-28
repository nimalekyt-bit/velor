use super::{OnboardingHover, WIN_W, push_emblem};
use render_engine::{OverlayDrawCmd as Cmd, OverlayTextAlign as Align};

const BUTTONS: [(f32, f32); 2] = [(36., 272.), (320., 284.)];

pub(crate) fn action(x: f32, y: f32) -> Option<bool> {
    if !(440.0..=484.0).contains(&y) {
        return None;
    }
    BUTTONS
        .iter()
        .position(|(left, width)| x >= *left && x <= left + width)
        .map(|idx| idx == 0)
}

pub(crate) fn feature_at(x: f32, y: f32) -> Option<usize> {
    (0..4).find(|i| {
        let dx = x - 36. - (i % 2) as f32 * 290.;
        let dy = y - 157. - (i / 2) as f32 * 119.;
        (0.0..278.).contains(&dx) && (0.0..108.).contains(&dy)
    })
}
struct Paint {
    s: f32,
    a: f32,
    dark: bool,
    cmds: Vec<Cmd>,
}
impl Paint {
    fn text(
        &mut self,
        text: &str,
        rect: [f32; 4],
        size: f32,
        bold: bool,
        align: Align,
        brightness: f32,
    ) {
        let [x, y, w, h] = rect;
        let s = self.s;
        let color = if self.dark || brightness > 1. {
            [0.97, 0.99, 1., self.a * brightness.min(1.)]
        } else {
            [0.06, 0.10, 0.19, self.a * brightness]
        };
        self.cmds.push(Cmd::Text {
            text: text.into(),
            x: x * s,
            y: y * s,
            w: w * s,
            h: h * s,
            size_px: size * s,
            bold,
            color,
            align,
        });
    }
    fn tile(&mut self, rect: [f32; 4], radius: f32, top: [f32; 4], bottom: [f32; 4], rim: f32) {
        let s = self.s;
        let [x, y, w, h] = rect;
        self.cmds.push(Cmd::GradientPill {
            x: x * s,
            y: y * s,
            w: w * s,
            h: h * s,
            radius: radius * s,
            top,
            bottom,
            border: [0.87, 0.96, 1., rim * self.a],
        });
    }
    fn glyph(&mut self, i: usize, x: f32, y: f32, c: [f32; 3]) {
        let s = self.s;
        let a = self.a;
        let [r, g, b] = c;
        self.cmds.push(Cmd::RadialGlow {
            cx: (x + 16.) * s,
            cy: (y + 16.) * s,
            r: 30. * s,
            color: [r, g, b, 0.35 * a],
        });
        self.tile(
            [x, y, 32., 32.],
            10.,
            [r, g, b, a],
            [r * 0.51, g * 0.53, b * 0.81, a],
            0.49,
        );
        let white = [0.98, 1., 1., 0.98 * a];
        let mut line = |x1: f32, y1: f32, x2: f32, y2: f32, width: f32| {
            self.cmds.push(Cmd::Line {
                x1: (x + x1) * s,
                y1: (y + y1) * s,
                x2: (x + x2) * s,
                y2: (y + y2) * s,
                width: width * s,
                color: white,
            })
        };
        match i {
            0 => {
                for (k, h) in [3., 6., 10., 5., 2.].into_iter().enumerate() {
                    let dx = 8. + 4. * k as f32;
                    line(dx, 16. - h, dx, 16. + h, 2.3);
                }
            }
            1 => {
                line(5., 22., 13., 11., 2.1);
                line(13., 11., 20., 21., 2.1);
                line(17., 17., 21., 14., 2.1);
                line(21., 14., 27., 22., 2.1);
                self.cmds.push(Cmd::Circle {
                    cx: (x + 21.) * s,
                    cy: (y + 9.) * s,
                    r: 2.4 * s,
                    fill: white,
                });
            }
            2 => {
                for j in [0., 5.] {
                    self.cmds.push(Cmd::RoundedPill {
                        x: (x + 6. + j) * s,
                        y: (y + 7. + j) * s,
                        w: 15. * s,
                        h: 12. * s,
                        radius: 3. * s,
                        fill: [r * 0.7, g * 0.7, b * 0.9, a],
                        border: white,
                    });
                }
            }
            _ => {
                line(19., 19., 25., 25., 2.6);
                self.cmds.push(Cmd::StrokeCircle {
                    cx: (x + 14.) * s,
                    cy: (y + 14.) * s,
                    r: 7. * s,
                    width: 2.1 * s,
                    color: white,
                });
            }
        }
    }

    fn feature(&mut self, i: usize, copy: (&str, &str, &str), accent: [f32; 3]) {
        let x = 36. + (i % 2) as f32 * 290.;
        let y = 157. + (i / 2) as f32 * 119.;
        let a = self.a;
        let [r, g, b] = accent;
        let body = if self.dark {
            [0.06, 0.11, 0.22, 0.47 * a]
        } else {
            [1., 1., 1., 0.56 * a]
        };
        self.tile([x, y, 278., 108.], 16., [r, g, b, 0.16 * a], body, 0.26);
        self.glyph(i, x + 15., y + 13., accent);
        self.text(
            copy.0,
            [x + 57., y + 13., 209., 32.],
            15.,
            true,
            Align::Left,
            1.,
        );
        for (j, label) in [copy.1, copy.2].into_iter().enumerate() {
            self.text(
                label,
                [x + 16., y + 52. + j as f32 * 20., 248., 20.],
                12.6,
                false,
                Align::Left,
                0.85,
            );
        }
    }
}

fn features(ru: bool) -> [(&'static str, &'static str, &'static str); 4] {
    if ru {
        [
            (
                "Звуковая сцена",
                "8 эффектов и 4 пресета для дока,",
                "стекла, верхней панели и обоев.",
            ),
            (
                "Живые обои",
                "Капли оставляют следы на стекле.",
                "Все 4 сцены реагируют на музыку.",
            ),
            (
                "Окна и док",
                "Стеклянный Alt+Tab, новые значки",
                "и подстройка под верхнюю панель.",
            ),
            (
                "Настройки и поиск",
                "Ctrl+K открывает быстрый поиск.",
                "Выберите материал и свет дока.",
            ),
        ]
    } else {
        [
            (
                "Sound scene",
                "Under Animations, choose how your",
                "dock and wallpaper react to music.",
            ),
            (
                "Live wallpapers",
                "Move over raindrops to clear the glass",
                "or click the desktop to send out ripples.",
            ),
            (
                "Windows and dock",
                "Enable Alt+Tab under Dock & Bar.",
                "Hold Shift to cycle backwards.",
            ),
            (
                "Settings search",
                "Press Ctrl+K in Settings. Select a result",
                "with the arrow keys and press Enter.",
            ),
        ]
    }
}

pub(crate) fn draw(
    s: f32,
    a: f32,
    dark: bool,
    hover: OnboardingHover,
    focus: f32,
    ru: bool,
) -> Vec<Cmd> {
    let mut p = Paint {
        s,
        a,
        dark,
        cmds: Vec::with_capacity(72),
    };
    super::close_button(s, a, hover.lights, &mut p.cmds);
    push_emblem(s, a, dark, &mut p.cmds);
    let heading = if ru {
        "Velor обновлён"
    } else {
        "Velor updated"
    };
    p.text(
        &format!("{heading} · {}", env!("CARGO_PKG_VERSION")),
        [24., 85., WIN_W - 48., 35.],
        24.,
        true,
        Align::Center,
        1.,
    );
    p.text(
        if ru {
            "Ваши настройки сохранены. Нажмите на карточку, чтобы открыть раздел."
        } else {
            "Your settings are saved. Here’s what to try next."
        },
        [24., 120., WIN_W - 48., 22.],
        13.5,
        false,
        Align::Center,
        0.8,
    );
    let copy = features(ru);
    let colors = [
        [0.12, 0.79, 0.77],
        [0.24, 0.65, 1.],
        [0.69, 0.49, 0.99],
        [0.96, 0.49, 0.30],
    ];
    for (i, entry) in copy.into_iter().enumerate() {
        p.feature(i, entry, colors[i]);
        let x = 36. + (i % 2) as f32 * 290.;
        let y = 157. + (i / 2) as f32 * 119.;
        if hover.style == Some(i) {
            p.tile(
                [x, y, 278., 108.],
                16.,
                [0.6, 0.9, 1., 0.1 * a],
                [0.3, 0.7, 1., 0.08 * a],
                0.72,
            );
        }
        p.text(
            "↗",
            [x + 241., y + 14., 26., 27.],
            17.,
            false,
            Align::Center,
            0.85,
        );
    }
    p.text(
        if ru {
            "Обновления теперь можно проверить в разделе «Система»."
        } else {
            "Check for future updates under System in Settings."
        },
        [24., 395., WIN_W - 48., 27.],
        12.8,
        false,
        Align::Center,
        0.79,
    );
    buttons(&mut p, focus, ru);
    p.cmds
}
fn buttons(p: &mut Paint, focus: f32, ru: bool) {
    let a = p.a;
    let labels = if ru {
        ["Открыть настройки", "Готово"]
    } else {
        ["Open Settings", "Done"]
    };
    for (i, (x, w)) in BUTTONS.into_iter().enumerate() {
        let k = if i == 0 { focus } else { 1. - focus };
        let top = if i == 0 {
            [0.48, 0.79, 1., (0.14 + 0.18 * k) * a]
        } else {
            [0.08, 0.49 + 0.11 * k, 1., a]
        };
        let bottom = if i == 0 {
            [0.28, 0.56, 0.91, (0.08 + 0.15 * k) * a]
        } else {
            [0.04, 0.28, 0.83, a]
        };
        p.tile([x, 440., w, 44.], 14., top, bottom, 0.26 + 0.67 * k);
        p.text(
            labels[i],
            [x, 440., w, 44.],
            14.,
            true,
            Align::Center,
            if i == 0 { 1. } else { 2. },
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn update_actions_never_overlap() {
        assert_eq!(action(37., 444.), Some(true));
        assert_eq!(action(601., 480.), Some(false));
        assert_eq!(action(314., 450.), None);
        assert_eq!(action(200., 200.), None);
    }
    #[test]
    fn localized_release_text_stays_inside_surface() {
        for ru in [true, false] {
            for s in [0.75, 1., 1.25, 2.] {
                let cmds = draw(s, 1., ru, OnboardingHover::default(), 0., ru);
                assert!(cmds.iter().any(
                    |c| matches!(c,Cmd::Text{text,..} if text.contains(env!("CARGO_PKG_VERSION")))
                ));
                for c in cmds {
                    if let Cmd::Text { x, y, w, h, .. } = c {
                        assert!(
                            x >= 0.
                                && y >= 0.
                                && x + w <= WIN_W * s
                                && y + h <= super::super::WIN_H * s
                        );
                    }
                }
            }
        }
    }
}
