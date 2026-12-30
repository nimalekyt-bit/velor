use super::*;
use crate::macos_icons::{push_battery_icon, push_cc_icon, push_speaker_icon};
use panel::{FOOTER_H, LIST_Y, MIX_W, MIX_X, PROXY_LEFT, ROW_H, ROWS, SOUND_W, SOUND_X, VPN_LEFT};
use render_engine::{OverlayDrawCmd as Cmd, OverlayTextAlign as Align};

struct Paint<'a> {
    cmds: &'a mut Vec<Cmd>,
    s: f32,
    fg: [f32; 4],
    sub: [f32; 4],
    accent: [f32; 4],
}

impl Paint<'_> {
    fn text(&mut self, t: &str, rect: [f32; 3], size: f32, strong: bool, align: Align) {
        let [x, cy, w] = rect;
        let s = self.s;
        self.cmds.push(Cmd::Text {
            text: t.into(),
            x: x * s,
            y: (cy - 10.) * s,
            w: w * s,
            h: 20. * s,
            color: if strong { self.fg } else { self.sub },
            size_px: size * s,
            bold: strong,
            align,
        });
    }
    fn tabular(&mut self, t: &str, rect: [f32; 3], size: f32, strong: bool, align: Align) {
        let [x, cy, w] = rect;
        let s = self.s;
        self.cmds.push(Cmd::TabularText {
            text: t.into(),
            x: x * s,
            y: (cy - 10.) * s,
            w: w * s,
            h: 20. * s,
            color: if strong { self.fg } else { self.sub },
            size_px: size * s,
            bold: strong,
            align,
        });
    }
    fn pill(&mut self, rect: [f32; 4], radius: f32, fill: [f32; 4]) {
        let [x, y, w, h] = rect.map(|v| v * self.s);
        self.cmds.push(Cmd::RoundedPill {
            x,
            y,
            w,
            h,
            radius: radius * self.s,
            fill,
            border: [0.; 4],
        });
    }
    fn mark(&mut self, rect: [f32; 4]) {
        let mut col = self.accent;
        col[3] *= 0.23;
        self.pill(rect, 11., col);
    }
    fn track(&mut self, x: f32, y: f32, width: f32, level: f32) {
        let mut bg = self.fg;
        bg[3] *= 0.22;
        let progress = width * level.clamp(0., 1.);
        self.pill([x, y - 3., width, 6.], 3., bg);
        if progress > 2. {
            self.pill([x, y - 3., progress, 6.], 3., self.accent);
        }
        self.cmds.push(Cmd::Circle {
            cx: (x + progress) * self.s,
            cy: y * self.s,
            r: 5.6 * self.s,
            fill: [1., 1., 1., self.fg[3]],
        });
        if self.fg[0] < 0.5 {
            self.cmds.push(Cmd::StrokeCircle {
                cx: (x + progress) * self.s,
                cy: y * self.s,
                r: 5.6 * self.s,
                width: 0.9 * self.s,
                color: [0.08, 0.12, 0.20, 0.24 * self.fg[3]],
            });
        }
    }
}

fn audio_name(devices: &Devices, page: Page, loc: &I18nService) -> String {
    let label = if page == Page::Inputs {
        "cc-input"
    } else {
        "cc-output"
    };
    let name = devices
        .list(page)
        .iter()
        .find(|d| d.selected)
        .map(|d| d.name.clone())
        .unwrap_or_else(|| {
            loc.text(if devices.audio_ready {
                "cc-unavailable"
            } else {
                "cc-loading"
            })
        });
    format!("{}  ·  {name}", loc.text(label))
}

impl ControlCenterPopup {
    pub(super) fn draw_tiles(
        &self,
        ctx: &CcDrawCtx<'_>,
        cache: &IconGpuCache,
        cmds: &mut Vec<Cmd>,
    ) {
        let mut p = Paint {
            cmds,
            s: ctx.s,
            fg: ctx.fg,
            sub: ctx.sub,
            accent: if ctx.fg[0] > 0.5 {
                [0.34, 0.76, 1., ctx.alpha]
            } else {
                [0.01, 0.36, 0.84, ctx.alpha]
            },
        };
        if self.panel.expanded() {
            self.list_tiles(ctx.i18n, cache, &mut p);
        } else {
            if let Some(rect) = match self.panel.focus {
                Some(8) => Some([26., 332., 304., 24.]),
                Some(9) => Some([26., 382., 218., 30.]),
                Some(10) => Some([249., 382., 83., 30.]),
                Some(11) => Some([22., 440., PROXY_LEFT - 26., 52.]),
                Some(12) => Some([PROXY_LEFT + 4., 440., VPN_LEFT - PROXY_LEFT - 8., 52.]),
                Some(13) => Some([VPN_LEFT + 4., 440., 72., 52.]),
                _ => None,
            } {
                p.mark(rect);
            }
            self.sound_tile(ctx.i18n, &mut p);
            self.connection_tile(ctx.i18n, &mut p);
        }
    }

    fn sound_tile(&self, loc: &I18nService, p: &mut Paint<'_>) {
        let output = if self.failed {
            loc.text("cc-action-failed")
        } else {
            audio_name(&self.devices, Page::Outputs, loc)
        };
        let input = audio_name(&self.devices, Page::Inputs, loc);
        p.text(&output, [32., 344., 220.], 12.3, true, Align::Left);
        p.text("›", [254., 344., 14.], 17., true, Align::Center);
        let mut level = 0.;
        let mut muted = false;
        if let Some(snapshot) = self.audio {
            level = snapshot.volume_scalar;
            muted = snapshot.muted;
            let pct = if muted {
                loc.text("cc-muted")
            } else {
                format!("{:.0}%", level * 100.)
            };
            if muted {
                p.text(&pct, [270., 344., 56.], 10.8, true, Align::Right);
            } else {
                p.tabular(&pct, [270., 344., 56.], 10.8, true, Align::Right);
            }
        }
        let s = p.s;
        push_speaker_icon(35. * s, 368. * s, 1.1 * s, level, muted, p.fg, p.cmds);
        p.track(SOUND_X, 368., SOUND_W, if muted { 0. } else { level });
        push_speaker_icon(314. * s, 368. * s, 1.05 * s, 1.0, false, p.fg, p.cmds);
        p.text(&input, [32., 398., 186.], 11.6, true, Align::Left);
        p.text("›", [222., 397., 17.], 17., true, Align::Center);
        p.mark([249., 382., 83., 31.]);
        push_cc_icon(263. * s, 398. * s, 1.05 * s, p.fg, p.cmds);
        p.text(
            &loc.text("cc-mixer-short"),
            [274., 398., 56.],
            11.2,
            true,
            Align::Left,
        );
    }

    fn connection_tile(&self, loc: &I18nService, p: &mut Paint<'_>) {
        p.text("Bluetooth  ›", [30., 453., 110.], 12., true, Align::Left);
        let s = p.s;
        if let Some(bt) = self.devices.accessories.first() {
            p.text(&bt.name, [30., 477., 78.], 11.4, false, Align::Left);
            p.tabular(
                &format!("{}%", bt.percent),
                [108., 477., 34.],
                11.4,
                true,
                Align::Right,
            );
        } else {
            p.text(
                &loc.text(if self.devices.network_ready {
                    "cc-bt-none"
                } else {
                    "cc-loading"
                }),
                [30., 477., 116.],
                11.,
                false,
                Align::Left,
            );
        }
        for x in [PROXY_LEFT, VPN_LEFT] {
            p.pill(
                [x - 0.5, 447., 1., 38.],
                0.5,
                [p.fg[0], p.fg[1], p.fg[2], 0.14 * p.fg[3]],
            );
        }
        let mid = (PROXY_LEFT + VPN_LEFT) * 0.5;
        p.text(
            &loc.text("cc-proxy-manual"),
            [mid - 49., 453., 98.],
            11.4,
            true,
            Align::Center,
        );
        if let Some(proxy) = self.devices.proxy.filter(|v| v.configured) {
            let color = if proxy.enabled {
                [0.08, 0.69, 0.40, p.fg[3]]
            } else {
                [0.42, 0.46, 0.53, p.fg[3]]
            };
            p.pill([mid - 17., 468., 34., 18.], 9., color);
            p.cmds.push(Cmd::Circle {
                cx: (mid + if proxy.enabled { 8. } else { -8. }) * s,
                cy: 477. * s,
                r: 7. * s,
                fill: [1., 1., 1., p.fg[3]],
            });
        } else {
            p.text(
                "Windows  ↗",
                [mid - 43., 477., 86.],
                11.,
                false,
                Align::Center,
            );
        }
        p.text("VPN", [VPN_LEFT + 5., 453., 66.], 12., true, Align::Center);
        p.text(
            "Windows ↗",
            [VPN_LEFT + 5., 477., 66.],
            11.,
            false,
            Align::Center,
        );
    }

    fn list_tiles(&self, loc: &I18nService, cache: &IconGpuCache, p: &mut Paint<'_>) {
        let page = self.panel.page;
        let n = self.devices.rows(page);
        let (title, ready, empty) = match page {
            Page::Mixer => (
                loc.text("cc-mixer-title"),
                self.devices.mixer_ready,
                "cc-mixer-empty",
            ),
            Page::Outputs => (
                loc.text("cc-output"),
                self.devices.audio_ready,
                "cc-unavailable",
            ),
            Page::Inputs => (
                loc.text("cc-input"),
                self.devices.audio_ready,
                "cc-unavailable",
            ),
            Page::Bluetooth => ("Bluetooth".into(), self.devices.network_ready, "cc-bt-none"),
            Page::Main => return,
        };
        p.text(&title, [30., 275., 224.], 14., true, Align::Left);
        if self.panel.focus == Some(0) {
            p.mark([305., 261., 28., 28.]);
        }
        p.text("×", [306., 274., 26.], 21., true, Align::Center);
        if n == 0 {
            p.text(
                &loc.text(if ready { empty } else { "cc-loading" }),
                [24., LIST_Y + 17., 310.],
                13.,
                false,
                Align::Center,
            );
        }
        self.list_rows(cache, p);
        let top = self.panel.footer_top(n);
        let cy = top + FOOTER_H * 0.5 - 1.5;
        p.pill(
            [32., top - 1., 294., 0.7],
            0.35,
            [p.fg[0], p.fg[1], p.fg[2], 0.13 * p.fg[3]],
        );
        if self.panel.focus == Some(n + 1) {
            p.mark([53., cy - 12., 252., 24.]);
        }
        let key = if self.failed {
            "cc-action-failed"
        } else if page == Page::Bluetooth {
            "cc-connect-settings"
        } else {
            "cc-audio-settings"
        };
        p.text(
            &format!("{}  ↗", loc.text(key)),
            [30., cy, 298.],
            12.2,
            true,
            Align::Center,
        );
    }

    fn list_rows(&self, cache: &IconGpuCache, p: &mut Paint<'_>) {
        let page = self.panel.page;
        let n = self.devices.rows(page);
        let start = self.panel.offset;
        let end = (start + ROWS).min(n);
        if n > ROWS {
            p.tabular(
                &format!("{}–{} / {}", start + 1, end, n),
                [221., 275., 80.],
                11.,
                false,
                Align::Right,
            );
            let length = (ROWS as f32 * ROW_H - 10.) * (ROWS as f32 / n as f32);
            let y =
                LIST_Y + start as f32 * (ROWS as f32 * ROW_H - 10. - length) / (n - ROWS) as f32;
            p.pill([333., y, 3., length.max(6.)], 1.5, p.sub);
        }
        for index in start..end {
            let y = LIST_Y + (index - start) as f32 * ROW_H;
            if self.panel.focus == Some(index + 1) {
                p.mark([22., y - 1., 308., 37.]);
            }
            if let Some(d) = self.devices.list(page).get(index) {
                if d.selected && self.panel.focus != Some(index + 1) {
                    p.pill(
                        [22., y - 1., 308., 37.],
                        11.,
                        [p.fg[0], p.fg[1], p.fg[2], 0.095 * p.fg[3]],
                    );
                }
                if d.selected {
                    p.text("✓", [29., y + 17., 22.], 15., true, Align::Center);
                }
                p.text(&d.name, [54., y + 17., 269.], 12.6, d.selected, Align::Left);
            } else if page == Page::Mixer {
                self.mix_row(index, y, cache, p);
            } else if let Some(item) = self.devices.accessories.get(index) {
                p.text(&item.name, [31., y + 17., 219.], 12.5, true, Align::Left);
                push_battery_icon(
                    260. * p.s,
                    (y + 17.) * p.s,
                    p.s * 1.1,
                    item.percent,
                    p.fg,
                    p.cmds,
                );
            }
        }
    }

    fn mix_row(&self, index: usize, y: f32, cache: &IconGpuCache, p: &mut Paint<'_>) {
        let app = &self.devices.sessions[index];
        if app
            .path
            .as_deref()
            .and_then(|path| cache.get(path))
            .is_none()
        {
            p.mark([28., y + 4., 28., 28.]);
            let initial = app.name.chars().next().unwrap_or('♪').to_string();
            p.text(&initial, [28., y + 18., 28.], 13., true, Align::Center);
        }
        let level = if app.muted { 0. } else { app.volume };
        p.text(&app.name, [MIX_X, y + 8., 190.], 12., true, Align::Left);
        p.tabular(
            &format!("{:.0}%", level * 100.),
            [266., y + 8., 52.],
            11.4,
            false,
            Align::Right,
        );
        p.track(MIX_X, y + 25., MIX_W, level);
    }
}
