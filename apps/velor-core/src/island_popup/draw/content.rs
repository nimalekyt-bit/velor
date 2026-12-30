use super::*;
impl Painter<'_> {
    #[allow(clippy::too_many_lines)]
    pub(super) fn timer(&mut self, t: TimerView) {
        let s = self.s;
        let center = [self.x + 67. * s, self.y + 74. * s];
        self.out.push(Cmd::RadialGlow {
            cx: center[0],
            cy: center[1],
            r: 49. * s,
            color: self.color([0.18, 0.88, 0.72, 0.12]),
        });
        for (sweep, color) in [
            (359.8, [1., 1., 1., 0.10]),
            (
                359.8 * if t.active { t.fraction } else { 1. },
                [0.25, 0.90, 0.76, 0.95],
            ),
        ] {
            self.out.push(Cmd::Arc {
                cx: center[0],
                cy: center[1],
                r: 35. * s,
                start_deg: -90.,
                sweep_deg: sweep,
                width: 3. * s,
                color: self.color(color),
            });
        }
        let angle = -std::f32::consts::FRAC_PI_2 + t.fraction * std::f32::consts::TAU;
        if t.active {
            let cx = center[0] + angle.cos() * 35. * s;
            let cy = center[1] + angle.sin() * 35. * s;
            self.out.push(Cmd::RadialGlow {
                cx,
                cy,
                r: 8. * s,
                color: self.color([0.25, 0.94, 0.77, 0.24]),
            });
            self.out.push(Cmd::Circle {
                cx,
                cy,
                r: 1.7 * s,
                fill: self.color([0.56, 1., 0.87, 1.]),
            });
        }
        self.text(
            self.locale.text(t.label),
            [124., 22., 178., 22.],
            12.,
            true,
            true,
        );
        let seconds = if t.active {
            t.seconds
        } else {
            t.preset_seconds
        };
        let clock_str = if seconds >= 3600 {
            format!(
                "{:02}:{:02}:{:02}",
                seconds / 3600,
                (seconds % 3600) / 60,
                seconds % 60
            )
        } else {
            format!("{:02}:{:02}", seconds / 60, seconds % 60)
        };
        self.text(
            clock_str,
            [122., 46., 184., 44.],
            if seconds >= 3600 { 28. } else { 34. },
            true,
            false,
        );
        let status = if t.running {
            self.locale.text("island-running")
        } else if t.active && t.seconds == 0 {
            self.locale.text("island-finished")
        } else if t.active {
            self.locale.text("island-paused")
        } else {
            if self.locale.active_locale().starts_with("ru") {
                "Колёсико или кнопки ± для времени".to_owned()
            } else {
                "Scroll or use ± buttons to adjust".to_owned()
            }
        };
        self.text(status, [124., 93., 196., 18.], 10.5, false, true);
    }
    pub(super) fn buttons(&mut self, popup: &IslandPopup, island: &Island) {
        for button in layout::buttons(popup.timer_page) {
            let [x, y, w, h] = button.rect;
            let id = button.id;
            let hover = popup.motion.hover[id].value.clamp(0., 1.);
            let press = popup.motion.press[id].value.clamp(0., 1.);
            let color = self.color([0.98, 0.99, 1., 1.]);
            let cx = self.x + (x + w * 0.5) * self.s;
            let cy = self.y + (y + h * 0.5) * self.s;
            let accent = [
                self.accent[0],
                self.accent[1],
                self.accent[2],
                0.8 + hover * 0.2,
            ];
            if !popup.timer_page && id == 1 {
                if hover > 0.001 {
                    self.out.push(Cmd::RadialGlow {
                        cx,
                        cy,
                        r: 24. * self.s,
                        color: self.color([accent[0], accent[1], accent[2], hover * 0.25]),
                    });
                }
                self.pill(
                    [x + press, y + press, w - 2. * press, h - 2. * press],
                    w * 0.5,
                    accent,
                );
                crate::control_center_media::push_play_pause_glyph(
                    cx,
                    cy,
                    self.s * 0.9,
                    island.media().is_some_and(|m| m.is_playing),
                    self.color([0.04, 0.08, 0.12, 1.]),
                    &mut self.out,
                );
            } else if popup.timer_page && (id < 5 || (9..=12).contains(&id)) {
                let is_primary = id == 3;
                let fill = if is_primary {
                    [0.18, 0.86, 0.70, 0.24 + hover * 0.14 - press * 0.04]
                } else {
                    [1., 1., 1., 0.08 + hover * 0.10 - press * 0.03]
                };
                self.pill([x, y, w, h], 9., fill);
                let min_lbl = self.locale.text("island-min");
                let ru = self.locale.active_locale().starts_with("ru");
                let text = match id {
                    9 => format!("−5 {min_lbl}"),
                    10 => format!("−1 {min_lbl}"),
                    11 => format!("+1 {min_lbl}"),
                    12 => format!("+5 {min_lbl}"),
                    0 => format!("5 {min_lbl}"),
                    1 => format!("15 {min_lbl}"),
                    2 => format!("{} 25", self.locale.text("island-focus")),
                    3 => {
                        let tv = island.timer_view();
                        if tv.running {
                            self.locale.text("island-pause")
                        } else if tv.active && tv.seconds > 0 {
                            self.locale.text("island-resume")
                        } else if ru {
                            "Старт".to_owned()
                        } else {
                            "Start".to_owned()
                        }
                    }
                    _ => self.locale.text("island-reset"),
                };
                self.centered(text, [x + 4., y + 2., w - 8., h - 4.], 11., true, false);
            } else {
                self.small_button(popup.timer_page, id, [x, y, w, h], hover, color);
            }
        }
    }
    fn centered(&mut self, text: String, r: [f32; 4], size: f32, bold: bool, dim: bool) {
        self.text(text, r, size, bold, dim);
        if let Some(Cmd::Text { align, .. } | Cmd::TabularText { align, .. }) = self.out.last_mut()
        {
            *align = Align::Center;
        }
    }
    fn small_button(&mut self, timer: bool, id: usize, r: [f32; 4], hover: f32, color: Color) {
        let [x, y, w, h] = r;
        let cx = self.x + (x + w * 0.5) * self.s;
        let cy = self.y + (y + h * 0.5) * self.s;
        self.pill(r, h * 0.5, [1., 1., 1., 0.06 + hover * 0.14]);
        match id {
            8 => {
                for dy in [-3., 3.] {
                    self.line(
                        [x + w * 0.5 - 3., y + h * 0.5 + dy],
                        [x + w * 0.5 + 3., y + h * 0.5 - dy],
                        [1., 1., 1., 0.8],
                        1.4,
                    );
                }
            }
            7 => {
                self.line([x + 14., y + 7.], [x + 9., y + 12.], [1., 1., 1., 0.9], 1.5);
                self.line(
                    [x + 9., y + 12.],
                    [x + 14., y + 17.],
                    [1., 1., 1., 0.9],
                    1.5,
                );
            }
            0 | 2 if !timer => crate::macos_icons::push_media_arrows(
                cx,
                cy,
                self.s * 0.8,
                id == 2,
                color,
                &mut self.out,
            ),
            3 if !timer => {
                self.out.push(Cmd::StrokeCircle {
                    cx,
                    cy,
                    r: 5.6 * self.s,
                    width: 1.4 * self.s,
                    color,
                });
                self.line(
                    [x + w * 0.5, y + 7.],
                    [x + w * 0.5, y + h * 0.5],
                    [1., 1., 1., 0.9],
                    1.2,
                );
                self.line(
                    [x + w * 0.5, y + h * 0.5],
                    [x + w * 0.5 + 3., y + h * 0.5 + 1.],
                    [1., 1., 1., 0.9],
                    1.2,
                );
            }
            4 if !timer => self.out.push(Cmd::Speaker {
                cx,
                cy,
                scale: self.s * 0.85,
                volume: 0.5,
                muted: false,
                color,
            }),
            _ => {}
        }
    }
}
