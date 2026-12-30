//! A single renderer, one pending request, and a static fallback on failure.
use render_engine::{
    GpuDevice, materials::live_wallpaper::LiveWallpaperUniforms, preview::Preview,
};
use std::sync::mpsc::{self, SyncSender};
use wry::{RequestAsyncResponder, http::Response};
const W: u32 = 640;
const H: u32 = 256;
pub struct Request(LiveWallpaperUniforms, RequestAsyncResponder);
fn uniforms(query: &str) -> Option<LiveWallpaperUniforms> {
    if query.len() > 1024 {
        return None;
    }
    let (custom, query) = query
        .strip_prefix("custom,")
        .map_or((false, query), |q| (true, q));
    let mut fields = query.split(',');
    let mut value = || fields.next()?.parse::<f32>().ok().filter(|v| v.is_finite());
    let mode = value()?;
    if !matches!(mode, 0. | 1. | 2. | 3. | 4. | 5.) {
        return None;
    }
    let time_sec = value()?.clamp(0., 86400.);
    let speed = value()?.clamp(0., 4.);
    let intensity = value()?.clamp(0.3, 2.2);
    let bloom = value()?.clamp(0., 1.6);
    let detail = value()?.clamp(0., 1.6);
    let interactive = value()?.clamp(0., 1.6);
    let audio_level = value()?.clamp(0., 1.);
    let mut channel = || value().map(|v| v.clamp(0., 1.));
    let cursor_uv = [channel()?, channel()?];
    let c = [
        channel()?,
        channel()?,
        channel()?,
        if custom && mode == 0. { 0. } else { 1. },
    ];
    let b = [channel()?, channel()?, channel()?];
    let mut motion = [0.; 5];
    for v in &mut motion {
        if let Some(raw) = fields.next() {
            *v = raw.parse::<f32>().ok().filter(|n| n.is_finite())?;
        }
    }
    let mut sound = [0.; 4];
    let mut finger = [[0.; 4]; 12];
    for v in sound.iter_mut().chain(finger.iter_mut().flatten()) {
        if let Some(raw) = fields.next() {
            *v = raw
                .parse::<f32>()
                .ok()
                .filter(|n| n.is_finite())?
                .clamp(0., 1.4);
        }
    }
    let ripples = click_ripples(motion);
    let dark = b[0] * 0.2126 + b[1] * 0.7152 + b[2] * 0.0722 < 0.45;
    Some(LiveWallpaperUniforms {
        surface_size: [W as f32, H as f32],
        cursor_uv,
        cursor_vel: [motion[0].clamp(-3., 3.), motion[1].clamp(-3., 3.)],
        drag_active: 0.,
        virtual_aspect: W as f32 / H as f32,
        monitor_rect: [0., 0., 1., 1.],
        drag_rect: [0.; 4],
        ripples,
        primary_color: [
            c[0] * 0.75 + 0.08,
            c[1] * 0.62 + 0.12,
            c[2] * 0.85 + 0.12,
            1.,
        ],
        accent_color: c,
        base_color: if dark {
            [b[0] * 0.6 + 0.02, b[1] * 0.6 + 0.03, b[2] * 0.65 + 0.06, 1.]
        } else {
            [0.14, 0.20, 0.34, 1.]
        },
        time_sec,
        audio_level,
        sound,
        finger,
        mode,
        speed,
        intensity,
        interactive,
        bloom,
        detail,
    })
}
fn click_ripples(motion: [f32; 5]) -> [[f32; 4]; 4] {
    let mut ripples = [[0.; 4]; 4];
    if motion[4] > 0. && motion[4] < 2.4 {
        ripples[0] = [
            motion[2].clamp(0., 1.),
            motion[3].clamp(0., 1.),
            motion[4],
            1.,
        ];
    }
    ripples
}
fn reply(to: RequestAsyncResponder, data: Option<Vec<u8>>) {
    let result = Response::builder()
        .status(if data.is_some() { 200 } else { 503 })
        .header("Content-Type", "application/octet-stream")
        .header("Cache-Control", "no-store")
        .body(data.unwrap_or_default())
        .expect("constant headers");
    to.respond(result);
}
fn scene() -> Option<Preview> {
    let gpu = GpuDevice::create_hardware_preferred(
        false,
        win_platform::power_monitor::query_power_state().on_battery,
    )
    .ok()?;
    let rain = win_platform::image_decode::decode_bytes_scaled_rgba(
        include_bytes!("../../../assets/previews/rain_city_bg.jpg"),
        1280,
        720,
    )?;
    let mut preview = Preview::new(gpu, W, H, Some(&rain))?;
    if let Some(sakura) = win_platform::image_decode::decode_bytes_scaled_rgba(
        include_bytes!("../../../assets/previews/sakura_bg.jpg"),
        1280,
        720,
    ) {
        preview.set_sakura_backdrop(1280, 720, &sakura);
    }
    if let Some(winter) = win_platform::image_decode::decode_bytes_scaled_rgba(
        include_bytes!("../../../assets/previews/winter_bg.jpg"),
        1280,
        720,
    ) {
        preview.set_winter_backdrop(1280, 720, &winter);
    }
    if let Some(petals) = win_platform::image_decode::decode_bytes_scaled_rgba(
        include_bytes!("../../../assets/previews/sakura_petals.png"),
        1024,
        1024,
    ) {
        preview.set_sakura_petals(1024, 1024, &petals);
    }
    Some(preview)
}
pub fn worker() -> SyncSender<Request> {
    let (tx, rx) = mpsc::sync_channel::<Request>(1);
    let _ = std::thread::Builder::new()
        .name("velor-preview".into())
        .spawn(move || {
            while let Ok(Request(mut spec, mut to)) = rx.recv() {
                let mut renderer = scene();
                loop {
                    let pixels = renderer.as_mut().and_then(|r| r.rgba(spec));
                    let lost = pixels.is_none();
                    reply(to, pixels);
                    if lost {
                        break;
                    }
                    match rx.recv_timeout(std::time::Duration::from_secs(3)) {
                        Ok(Request(next, response)) => {
                            spec = next;
                            to = response;
                        }
                        Err(_) => break,
                    }
                }
            }
        });
    tx
}
pub fn request(tx: &SyncSender<Request>, query: &str, to: RequestAsyncResponder) {
    let Some(u) = uniforms(query) else {
        reply(to, None);
        return;
    };
    if let Err(
        mpsc::TrySendError::Full(Request(_, to)) | mpsc::TrySendError::Disconnected(Request(_, to)),
    ) = tx.try_send(Request(u, to))
    {
        reply(to, None);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_rejects_malformed_requests() {
        assert!(uniforms("0,1").is_none());
        assert!(uniforms("0,NaN,1,1,1,1,1,0,0,0,0,0,0,0,0,0").is_none());
        assert!(uniforms("6,0,1,1,1,1,1,0,0,0,0,0,0,0,0,0").is_none());
    }
    #[test]
    fn waves_colour_is_opt_in() {
        let tail = "1,1,1,1,1,1,0,0.5,0.5,0.2,0.6,0.9,0.1,0.2,0.3";
        assert_eq!(
            uniforms(&format!("custom,0,{tail}")).unwrap().accent_color,
            [0.2, 0.6, 0.9, 0.]
        );
        assert_eq!(
            uniforms(&format!("custom,1,{tail}")).unwrap().accent_color[3],
            1.
        );
        assert_eq!(uniforms(&format!("0,{tail}")).unwrap().accent_color[3], 1.);
    }
    #[test]
    fn preview_motion_is_bounded_and_expires() {
        let base = "2,1,1,1,1,1,1,0,0.5,0.5,0.2,0.6,0.9,0.1,0.2,0.3";
        let u = uniforms(&format!("{base},-8,4,0.1,0.8,0.3")).unwrap();
        assert_eq!(u.cursor_vel, [-3., 3.]);
        assert_eq!(u.ripples[0], [0.1, 0.8, 0.3, 1.]);
        assert_eq!(
            uniforms(&format!("{base},0,0,1,1,3")).unwrap().ripples[0],
            [0.; 4]
        );
        assert!(uniforms(&format!("{base},NaN")).is_none());
    }
    #[test]
    fn render_actual_settings_frames() {
        let gpu = GpuDevice::create_warp(false).unwrap();
        let rain = win_platform::image_decode::decode_bytes_scaled_rgba(
            include_bytes!("../../../assets/previews/rain_city_bg.jpg"),
            1280,
            720,
        )
        .unwrap();
        let mut preview = Preview::new(gpu, 257, 120, Some(&rain)).unwrap();
        let sakura = win_platform::image_decode::decode_bytes_scaled_rgba(
            include_bytes!("../../../assets/previews/sakura_bg.jpg"),
            1280,
            720,
        )
        .unwrap();
        let winter = win_platform::image_decode::decode_bytes_scaled_rgba(
            include_bytes!("../../../assets/previews/winter_bg.jpg"),
            1280,
            720,
        )
        .unwrap();
        let petals = win_platform::image_decode::decode_bytes_scaled_rgba(
            include_bytes!("../../../assets/previews/sakura_petals.png"),
            1024,
            1024,
        )
        .unwrap();
        preview.set_sakura_backdrop(1280, 720, &sakura);
        preview.set_winter_backdrop(1280, 720, &winter);
        preview.set_sakura_petals(1024, 1024, &petals);
        for i in 0..6 {
            let mut u = uniforms(&format!(
                "{i},1,1,1,1,1,1,0,0.5,0.5,0.2,0.6,0.9,0.1,0.2,0.3"
            ))
            .unwrap();
            let before = preview.rgba(u).unwrap();
            u.sound = [0.85, 0.12, 0.35, 0.6];
            let bass = preview.rgba(u).unwrap();
            u.sound = [0.12, 0.35, 0.85, 0.1];
            let treble = preview.rgba(u).unwrap();
            assert_ne!(bass, before, "mode {i} ignores bass");
            assert_ne!(bass, treble, "mode {i} ignores spectral balance");
            u.sound = [0.; 4];
            if i == 2 {
                u.finger[0] = [0.5, 0.5, 0.03, 1.];
                u.finger[1] = [0.54, 0.53, 0.09, 1.];
                assert_ne!(preview.rgba(u).unwrap(), before);
                u.finger = [[0.; 4]; 12];
            }
            u.time_sec += 2.;
            let after = preview.rgba(u).unwrap();
            assert_eq!(after.len(), 257 * 120 * 4);
            assert_ne!(before, after);
            assert!(after.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
        }
    }
}
