use i18n::I18nService;
use render_engine::{OverlayDrawCmd, OverlayTextAlign};

use crate::onboarding_ui::{STYLE_IDS, WIN_W};
use crate::state::VelorAppState;

#[allow(clippy::too_many_arguments)]
pub fn push_style_section(
    s: f32,
    alpha: f32,
    dark: bool,
    fg: [f32; 4],
    sub: [f32; 4],
    hovered: Option<usize>,
    i18n: &I18nService,
    guard: &VelorAppState,
    cmds: &mut Vec<OverlayDrawCmd>,
) {
    cmds.push(OverlayDrawCmd::Text {
        text: i18n.text("onboarding-style-label"),
        x: 36.0 * s,
        y: 218.0 * s,
        w: (WIN_W - 72.0) * s,
        h: 18.0 * s,
        color: sub,
        size_px: 11.4 * s,
        bold: true,
        align: OverlayTextAlign::Left,
    });
    let names = ["Glass Dark", "Glass Light", "Frosted", "OLED Stealth"];
    for (i, &id) in STYLE_IDS.iter().enumerate() {
        let active = guard.config.active_theme == id;
        let x = 36. + 144. * i as f32;
        let a = if active {
            1.
        } else if hovered == Some(i) {
            0.8
        } else if dark {
            0.3
        } else {
            0.45
        };
        cmds.push(OverlayDrawCmd::RoundedPill {
            x: x * s,
            y: 238. * s,
            w: 135. * s,
            h: 72. * s,
            radius: 12. * s,
            fill: [0.; 4],
            border: [0.52, 0.84, 1., a * alpha],
        });
        cmds.push(OverlayDrawCmd::Text {
            text: names[i].to_owned(),
            x: x * s,
            y: 314. * s,
            w: 135. * s,
            h: 20. * s,
            color: fg,
            size_px: 11.7 * s,
            bold: active,
            align: OverlayTextAlign::Center,
        });
        if active {
            push_check_badge(x + 122., 251., s, alpha, cmds);
        }
    }
}

fn push_check_badge(bx: f32, by: f32, s: f32, alpha: f32, cmds: &mut Vec<OverlayDrawCmd>) {
    cmds.extend([
        OverlayDrawCmd::Circle {
            cx: bx * s,
            cy: by * s,
            r: 8.0 * s,
            fill: [0.04, 0.48, 1.0, alpha],
        },
        OverlayDrawCmd::Line {
            x1: (bx - 3.6) * s,
            y1: (by + 0.2) * s,
            x2: (bx - 1.0) * s,
            y2: (by + 3.0) * s,
            width: 1.9 * s,
            color: [1.0, 1.0, 1.0, alpha],
        },
        OverlayDrawCmd::Line {
            x1: (bx - 1.0) * s,
            y1: (by + 3.0) * s,
            x2: (bx + 4.0) * s,
            y2: (by - 2.6) * s,
            width: 1.9 * s,
            color: [1.0, 1.0, 1.0, alpha],
        },
    ]);
}

use render_engine::{icon_atlas::IconGpuCache, materials::IconDrawItem};
const SAMPLES: [(&str, &[u8]); 5] = [
    (
        "logo",
        include_bytes!("../../../assets/branding/velor-icon.png"),
    ),
    (
        "dark",
        include_bytes!("../../../assets/previews/welcome-dark.png"),
    ),
    (
        "light",
        include_bytes!("../../../assets/previews/welcome-light.png"),
    ),
    (
        "frost",
        include_bytes!("../../../assets/previews/welcome-frost.png"),
    ),
    (
        "oled",
        include_bytes!("../../../assets/previews/welcome-oled.png"),
    ),
];
pub fn art(r: &crate::frame_render::RenderContext, update: bool) -> IconGpuCache {
    let mut cache = IconGpuCache::new(5);
    for (i, (key, bytes)) in SAMPLES.iter().enumerate().take(if update { 1 } else { 5 }) {
        let (w, h) = if i == 0 { (192, 192) } else { (405, 216) };
        if let Some(data) = win_platform::image_decode::decode_bytes_scaled_rgba(bytes, w, h) {
            cache.get_or_upload(&r.gpu.device, key, w, h, &data);
        }
    }
    cache
}
pub fn images(
    cache: &IconGpuCache,
    s: f32,
    alpha: f32,
    hover: Option<usize>,
) -> Vec<IconDrawItem<'_>> {
    let pad = crate::glass_panel::FLOATING_SHADOW_PAD;
    SAMPLES
        .iter()
        .enumerate()
        .filter_map(|(i, (key, _))| {
            let [x, y, w, h] = if i == 0 {
                [290., 20., 60., 60.]
            } else {
                [36. + (i - 1) as f32 * 144., 238., 135., 72.]
            };
            let hi = if i > 0 && hover == Some(i - 1) {
                0.45
            } else {
                0.
            };
            Some(IconDrawItem::plain(
                [(pad + x) * s, (pad + y + 7. * (1. - alpha)) * s],
                [w * s, h * s],
                hi,
                alpha,
                cache.get(key)?,
            ))
        })
        .collect()
}
