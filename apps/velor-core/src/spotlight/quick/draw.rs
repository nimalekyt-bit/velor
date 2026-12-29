use super::*;
use i18n::I18nService;
use render_engine::{OverlayDrawCmd as Cmd, OverlayTextAlign as Align};

fn size(bytes: u64, ru: bool) -> String {
    let unit = if ru {
        ["Б", "КиБ", "МиБ", "ГиБ"]
    } else {
        ["B", "KiB", "MiB", "GiB"]
    };
    let mut value = bytes as f64;
    let mut i = 0;
    while value >= 1024. && i < 3 {
        i += 1;
        value /= 1024.;
    }
    if i == 0 {
        format!("{} {}", bytes, unit[i])
    } else {
        let mut n = format!("{value:.1}");
        if ru {
            n = n.replace('.', ",");
        }
        format!("{n} {}", unit[i])
    }
}

// The overlay text format is single-line. Preserve paragraphs and wrap long tokens
// without indexing UTF-8 by byte. A nine-line excerpt fits even at 200% scale.
fn excerpt(text: &str) -> Vec<String> {
    const MAX: usize = 9;
    let mut rows = Vec::new();
    let mut line = String::new();
    let mut width = 0;
    let mut hidden = false;
    for c in text.chars().take(2048) {
        if c == '\r' {
            continue;
        }
        let c = if c == '\t' { ' ' } else { c };
        if c != '\n' && c.is_control() {
            continue;
        }
        let advance = match c {
            ' ' | '.' | ',' | 'i' | 'l' | '!' | ':' => 4,
            'W' | 'M' | 'Ж' | 'Ш' | 'Щ' | 'Ю' | 'Ф' => 13,
            '\u{2e80}'.. => 15,
            _ => 8,
        };
        if c == '\n' || width + advance > 475 {
            let mut rest = String::new();
            if c != '\n'
                && !c.is_whitespace()
                && let Some(n) = line.rfind(' ')
                && n > line.len() / 2
            {
                rest = line.split_off(n + 1);
                line.pop();
            }
            rows.push(std::mem::take(&mut line));
            if rows.len() == MAX {
                hidden = true;
                break;
            }
            width = rest.chars().count() * 8;
            line = rest;
            if c.is_whitespace() {
                continue;
            }
        }
        line.push(c);
        width += advance;
    }
    if hidden {
        if let Some(last) = rows.last_mut() {
            last.push('…');
        }
    } else if !line.is_empty() {
        rows.push(line);
    }
    rows
}

struct Canvas<'a> {
    s: f32,
    fg: [f32; 4],
    sub: [f32; 4],
    out: &'a mut Vec<Cmd>,
}
impl Canvas<'_> {
    fn label(
        &mut self,
        text: &str,
        [x, y, w, h]: [f32; 4],
        size: f32,
        bold: bool,
        muted: bool,
        align: Align,
    ) {
        let s = self.s;
        self.out.push(Cmd::Text {
            x: x * s,
            y: y * s,
            w: w * s,
            h: h * s,
            text: text.to_owned(),
            color: if muted { self.sub } else { self.fg },
            size_px: size * s,
            bold,
            align,
        });
    }
    fn panel(&mut self, [x, y, w, h]: [f32; 4], opacity: f32) {
        let s = self.s;
        let rgb = if self.fg[0] > 0.5 {
            [0.035, 0.058, 0.095]
        } else {
            [1., 1., 1.]
        };
        self.out.push(Cmd::RoundedPill {
            x: x * s,
            y: y * s,
            w: w * s,
            h: h * s,
            radius: 12. * s,
            fill: [rgb[0], rgb[1], rgb[2], opacity * self.fg[3]],
            border: [self.fg[0], self.fg[1], self.fg[2], 0.14 * self.fg[3]],
        });
    }
    fn center(&mut self, text: &str) {
        self.label(
            text,
            [30., 186., 500., 36.],
            14.,
            false,
            false,
            Align::Center,
        );
    }
    fn metadata(&mut self, title: &str, ru: bool) {
        let ext = Path::new(title)
            .extension()
            .and_then(|e| e.to_str())
            .filter(|e| e.len() <= 8)
            .unwrap_or("—")
            .to_ascii_uppercase();
        self.label(
            &ext,
            [174., 146., 212., 54.],
            30.,
            true,
            false,
            Align::Center,
        );
        self.label(
            if ru {
                "Доступны только сведения о файле"
            } else {
                "Only file details are available"
            },
            [30., 208., 500., 26.],
            13.,
            false,
            true,
            Align::Center,
        );
    }
}

impl QuickLook {
    pub(in crate::spotlight) fn draw(
        &self,
        i18n: &I18nService,
        s: f32,
        height: f32,
        fg: [f32; 4],
        sub: [f32; 4],
        out: &mut Vec<Cmd>,
    ) {
        let Some(title) = &self.title else { return };
        if height <= 66. {
            return;
        }
        let ru = i18n.active_locale().starts_with("ru");
        out.push(Cmd::PushClipRounded {
            x: 0.,
            y: 66. * s,
            w: 560. * s,
            h: (height - 66.) * s,
            radius: 0.,
        });
        let mut c = Canvas { s, fg, sub, out };
        let body = self.preview.as_ref().map(|p| &p.body);
        let image = matches!(body, Some(Body::Picture(_)));
        if !image {
            c.panel([16., 68., 528., 272.], 0.58);
        } else {
            c.panel([16., 68., 528., 33.], 0.58);
            c.panel([16., 309., 528., 31.], 0.58);
        }
        c.label(title, [30., 71., 328., 26.], 14., true, false, Align::Left);
        c.label(
            if ru {
                "Пробел  ·  Назад"
            } else {
                "Space  ·  Back"
            },
            [362., 71., 166., 26.],
            12.,
            false,
            true,
            Align::Right,
        );
        let mut info = self
            .preview
            .as_ref()
            .map(|p| size(p.bytes, ru))
            .unwrap_or_default();
        let kind = self.content(&mut c, title, ru, &mut info);
        c.label(kind, [30., 311., 160., 26.], 12., false, true, Align::Left);
        c.label(
            &info,
            [190., 311., 338., 26.],
            12.,
            false,
            true,
            Align::Right,
        );
        c.out.push(Cmd::PopClip);
    }

    fn content(
        &self,
        c: &mut Canvas<'_>,
        title: &str,
        ru: bool,
        info: &mut String,
    ) -> &'static str {
        let body = self.preview.as_ref().map(|p| &p.body);
        match body {
            Some(Body::Text(text)) => {
                let lines = excerpt(text);
                if lines.is_empty() {
                    c.center(if ru {
                        "Пустой текст"
                    } else {
                        "Empty text"
                    });
                }
                for (i, line) in lines.iter().enumerate() {
                    c.label(
                        line,
                        [30., 110. + i as f32 * 21., 500., 21.],
                        13.6,
                        false,
                        false,
                        Align::Left,
                    );
                }
                if ru { "Текст" } else { "Text" }
            }
            Some(Body::Picture(pic)) => {
                let [w, h] = pic.original;
                *info = format!("{w} × {h}  ·  {info}");
                if self.atlas.as_ref().is_some_and(IconGpuCache::is_empty) {
                    c.center(if ru {
                        "Не удалось отобразить изображение"
                    } else {
                        "Could not display image"
                    });
                }
                if ru {
                    "Изображение"
                } else {
                    "Image"
                }
            }
            Some(Body::Metadata) => {
                c.metadata(title, ru);
                if ru { "Файл" } else { "File" }
            }
            None => {
                c.center(match (self.pending.is_some(), ru) {
                    (true, true) => "Загрузка…",
                    (true, false) => "Loading…",
                    (false, true) => "Предпросмотр недоступен",
                    (false, false) => "Preview unavailable",
                });
                ""
            }
        }
    }
}
