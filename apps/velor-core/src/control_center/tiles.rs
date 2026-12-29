use super::*;
use crate::macos_icons::{push_battery_icon, push_cc_icon, push_speaker_icon};
use panel::{LIST_Y, MIX_W, MIX_X, ROW_H, ROWS, SOUND_W, SOUND_X};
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
            r: 5.2 * self.s,
            fill: self.fg,
        });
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
                Some(11) => Some([24., 439., 144., 46.]),
                Some(12) => Some([173., 439., 82., 46.]),
                Some(13) => Some([259., 439., 70., 46.]),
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
        p.text(&output, [32., 344., 226.], 12.3, true, Align::Left);
        p.text("›", [260., 344., 14.], 17., true, Align::Center);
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
            p.text(&pct, [274., 344., 58.], 10.6, false, Align::Center);
        }
        let s = p.s;
        push_speaker_icon(35. * s, 368. * s, 1.15 * s, level, muted, p.fg, p.cmds);
        p.track(SOUND_X, 368., SOUND_W, if muted { 0. } else { level });
        p.text("+", [306., 367., 18.], 14., true, Align::Center);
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
        p.text("Bluetooth   ›", [32., 451., 130.], 12., true, Align::Left);
        let s = p.s;
        if let Some(bt) = self.devices.accessories.first() {
            p.text(&bt.name, [32., 472., 77.], 11.5, false, Align::Left);
            push_battery_icon(109. * s, 472. * s, s, bt.percent, p.fg, p.cmds);
        } else {
            p.text(
                &loc.text(if self.devices.network_ready {
                    "cc-bt-none"
                } else {
                    "cc-loading"
                }),
                [32., 472., 136.],
                11.2,
                false,
                Align::Left,
            );
        }
        for x in [171., 256.] {
            p.pill(
                [x, 445., 1., 34.],
                0.5,
                [p.fg[0], p.fg[1], p.fg[2], 0.15 * p.fg[3]],
            );
        }
        p.text(
            &loc.text("cc-proxy-manual"),
            [174., 451., 80.],
            10.4,
            true,
            Align::Center,
        );
        if let Some(proxy) = self.devices.proxy.filter(|v| v.configured) {
            let color = if proxy.enabled {
                [0.03, 0.71, 0.40, p.fg[3]]
            } else {
                [0.42, 0.46, 0.53, p.fg[3]]
            };
            p.pill([197., 463., 34., 18.], 9., color);
            p.cmds.push(Cmd::Circle {
                cx: if proxy.enabled { 222. * s } else { 206. * s },
                cy: 472. * s,
                r: 7. * s,
                fill: [1., 1., 1., p.fg[3]],
            });
        } else {
            p.text("Windows  ↗", [175., 472., 78.], 11.1, false, Align::Center);
        }
        p.text("VPN", [260., 451., 68.], 12., true, Align::Center);
        p.text("Windows  ↗", [260., 472., 68.], 11., false, Align::Center);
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
                [24., 402., 310.],
                13.,
                false,
                Align::Center,
            );
        }
        self.list_rows(cache, p);
        if self.panel.focus == Some(n + 1) {
            p.mark([53., 536., 252., 24.]);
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
            [30., 547., 298.],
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
            p.text(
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
        p.text(
            &format!("{:.0}%", level * 100.),
            [266., y + 8., 52.],
            11.4,
            false,
            Align::Right,
        );
        p.track(MIX_X, y + 25., MIX_W, level);
    }
}
