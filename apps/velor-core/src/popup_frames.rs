//! WARP export before Present. All fixtures are hidden and use known local assets.
use crate::frame_render::RenderContext;
use crate::state::VelorAppState;
use config::{ThemeConfig, VelorConfig, schema::AnimationPreset};
use core_types::{MonitorId, MonitorInfo, PhysicalRect};
use i18n::I18nService;
use render_engine::{DCompSurface, GpuDevice, capture_dxgi::DesktopCaptureRoi};
use std::path::PathBuf;
use win_platform::window_host::HostWindow;

thread_local! {
    static FRAME:std::cell::RefCell<Option<Vec<u8>>>=const{std::cell::RefCell::new(None)};
    static ENABLED:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
}

pub fn enabled() -> bool {
    ENABLED.get()
}
pub fn capture(surface: &DCompSurface, ctx: &RenderContext) {
    if enabled() {
        FRAME.with(|v| *v.borrow_mut() = Some(surface.debug_bgra(&ctx.gpu).unwrap()));
    }
}
pub struct Studio {
    pub path: PathBuf,
    pub locale: I18nService,
    pub guard: VelorAppState,
    pub mon: MonitorInfo,
    pub ctx: RenderContext,
    _host: HostWindow,
}
impl Drop for Studio {
    fn drop(&mut self) {
        ENABLED.set(false);
    }
}
pub fn theme(kind: &str) -> ThemeConfig {
    ThemeConfig::builtin(if kind == "light" {
        "liquid_glass_light"
    } else {
        "liquid_glass_dark"
    })
    .unwrap()
}
pub const KINDS: [&str; 3] = ["light", "dark", "mixed"];

impl Studio {
    pub fn new() -> Option<Self> {
        let path = PathBuf::from(std::env::var_os("VELOR_POPUP_FRAMES")?);
        assert!(path.is_dir());
        let locale = I18nService::new("ru", None);
        // Stale dependencies from a shared target can still produce valid pixels.
        for (key, text) in [
            ("cc-output", "Выход"),
            ("cc-mixer-short", "Микшер"),
            ("clip-search", "Поиск в буфере"),
            ("spot-preview", "Быстрый просмотр"),
        ] {
            assert_eq!(locale.text(key), text, "untranslated fixture caption {key}");
        }
        let cfg = VelorConfig {
            animation_preset: AnimationPreset::ReduceMotion,
            pins_imported: true,
            auto_check_updates: false,
            ..Default::default()
        };
        let guard = VelorAppState::new(cfg, false, &locale);
        let bounds = PhysicalRect {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1600,
        };
        let mon = MonitorInfo {
            id: MonitorId(1),
            device_name: "WARP".into(),
            bounds,
            work_area: bounds,
            dpi: 192,
            refresh_hz: 60,
            is_primary: true,
            is_hdr: false,
            is_oled_hint: false,
        };
        let stub = PhysicalRect {
            right: 64,
            bottom: 64,
            ..bounds
        };
        let host =
            HostWindow::create_no_activate(stub, false, std::sync::mpsc::channel().0).unwrap();
        let ctx = crate::ui_surfaces::init_render_context(
            GpuDevice::create_warp(false).unwrap(),
            &host,
            &mon,
            stub,
            false,
        )
        .unwrap();
        assert!(ctx.overlay.is_some());
        ENABLED.set(true);
        Some(Self {
            path,
            locale,
            guard,
            mon,
            ctx,
            _host: host,
        })
    }

    pub fn background(
        &self,
        cap: &mut DesktopCaptureRoi,
        (w, h): (u32, u32),
        kind: &str,
        group: &str,
    ) {
        let mut bytes = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let wave = (12. + 12. * (x as f32 * 0.008 + y as f32 * 0.01).sin()) as u8;
                let [r, g, b] = match kind {
                    "light" => [230 + wave, 231 + wave, 255],
                    "dark" => [7 + wave, 12 + wave, 29 + wave],
                    _ => [
                        [10, 23, 61],
                        [245, 206, 63],
                        [232, 65, 95],
                        [255, 250, 220],
                        [24, 54, 143],
                        [11, 187, 181],
                        [231, 243, 250],
                        [73, 32, 125],
                    ][(((x + y * 2) / 19 + x / 85) % 8) as usize],
                };
                bytes.extend([b, g, r, 255]);
            }
        }
        assert!(cap.upload_bgra_fallback(&self.ctx.gpu.context, w, h, &bytes));
        std::fs::write(
            self.path.join(format!("{kind}-{group}-input-{w}x{h}.bgra")),
            bytes,
        )
        .unwrap();
    }
    pub fn save_crop(&self, size: (u32, u32), visible_height: u32, kind: &str, name: &str) {
        assert!(visible_height > 0 && visible_height <= size.1);
        FRAME.with(|frame| {
            let mut borrowed = frame.borrow_mut();
            let pixels = borrowed.as_mut().unwrap();
            assert_eq!(pixels.len(), (size.0 * size.1 * 4) as usize);
            pixels.truncate((size.0 * visible_height * 4) as usize);
        });
        self.save((size.0, visible_height), kind, name);
    }

    pub fn save(&self, (w, h): (u32, u32), kind: &str, name: &str) {
        let bytes = FRAME.with(|v| v.borrow_mut().take().unwrap());
        assert_eq!(bytes.len(), (w * h * 4) as usize);
        assert!(
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 233)
                .count()
                > (w * h / 20) as usize
        );
        std::fs::write(self.path.join(format!("{kind}-{name}-{w}x{h}.bgra")), bytes).unwrap();
    }
    pub fn save_translucent(&self, (w, h): (u32, u32), kind: &str, name: &str) {
        let bytes = FRAME.with(|v| v.borrow_mut().take().unwrap());
        assert_eq!(bytes.len(), (w * h * 4) as usize);
        assert!(bytes.as_chunks::<4>().0.iter().any(|p| p[3] > 16));
        std::fs::write(self.path.join(format!("{kind}-{name}-{w}x{h}.bgra")), bytes).unwrap();
    }
}
