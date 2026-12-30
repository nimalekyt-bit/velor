use super::*;
use crate::popup_frames::{KINDS, Studio, theme};
use tray_widgets::audio_mixer::{AudioEndpointSnapshot, Endpoint};
use tray_widgets::network::{Accessory, ManualProxy};

fn populate(p: &mut ControlCenterPopup, ctx: &mut RenderContext) {
    p.open_spring = Spring::new(1.);
    p.brightness = Some(0.72);
    p.audio = Some(AudioEndpointSnapshot {
        volume_scalar: 0.62,
        muted: false,
    });
    let device = |name: &str, selected: bool| Endpoint {
        name: name.into(),
        id: name.into(),
        selected,
    };
    p.devices = Devices {
        audio_ready: true,
        network_ready: true,
        mixer_ready: true,
        wifi: Some(true),
        net_kind: Some(tray_widgets::network::ConnectionKind::Wifi),
        proxy: Some(ManualProxy {
            configured: true,
            enabled: true,
        }),
        outputs: vec![
            device("Studio Pro", true),
            device("USB Audio", false),
            device("HDMI · Monitor", false),
        ],
        inputs: vec![device("Voice USB", true), device("Studio Pro", false)],
        accessories: vec![
            Accessory {
                name: "Studio Pro".into(),
                percent: 82,
            },
            Accessory {
                name: "Arc Mouse".into(),
                percent: 54,
            },
        ],
        sessions: vec![],
    };
    let art = include_bytes!("../../../../assets/branding/velor-icon.png");
    let icons = [
        ("Velor", art.as_slice(), 0.44),
        (
            "Studio",
            include_bytes!("../../../../assets/wallpapers/ventura_wave.jpg").as_slice(),
            0.76,
        ),
        (
            "Horizon",
            include_bytes!("../../../../assets/wallpapers/sonoma_horizon.jpg").as_slice(),
            0.25,
        ),
    ];
    for (n, (name, bytes, level)) in icons.into_iter().enumerate() {
        let mut image =
            win_platform::image_decode::decode_bytes_scaled_rgba(bytes, 64, 64).unwrap();
        win_platform::image_decode::apply_rounded_rect_mask(&mut image, 64, 64, 15.);
        ctx.icon_cache
            .get_or_upload(&ctx.gpu.device, name, 64, 64, &image)
            .unwrap();
        p.devices.sessions.push(AppAudioSession {
            pid: 42 + n as u32,
            name: name.into(),
            path: Some(name.into()),
            instances: vec![],
            volume: level,
            muted: false,
        });
    }
}

#[test]
fn export_native_control_center_frames_when_requested() {
    let Some(mut s) = Studio::new() else {
        return;
    };
    let mut p = ControlCenterPopup::open(&s.mon, &theme("dark"), &mut s.guard, &s.ctx).unwrap();
    populate(&mut p, &mut s.ctx);
    let size = p.dcomp.size();
    for kind in KINDS {
        let mut t = theme(kind);
        s.background(p.capture.as_mut().unwrap(), size, kind, "cc");
        for (name, page, x, y) in [
            ("cc", Page::Main, 0., 0.),
            ("outputs", Page::Outputs, 125., 344.),
            ("inputs", Page::Inputs, 130., 398.),
            ("mixer", Page::Mixer, 295., 398.),
            ("bluetooth", Page::Bluetooth, 80., 462.),
        ] {
            p.show(Page::Main);
            if page != Page::Main {
                let px = |v: f32| ((v + FLOATING_SHADOW_PAD) * p.scale).round() as i32;
                let (x, y) = (px(x), px(y));
                for ev in [
                    HostWindowEvent::LeftDown(x, y),
                    HostWindowEvent::LeftClick(x, y),
                ] {
                    p.handle_event(ev, &mut s.guard, &mut t);
                }
            }
            assert_eq!(p.panel.page, page);
            assert!(!p.failed);
            p.anim.step(0.016, None, None, p.panel.expanded(), true);
            p.render(2., &s.locale, &s.guard, &t, &mut s.ctx);
            let visible = p.dismiss_rect().1;
            assert_eq!(visible.width(), size.0 as i32);
            assert_eq!(
                visible.height(),
                ((p.card_bottom().unwrap_or(CC_H_DIP) + 2. * FLOATING_SHADOW_PAD) * p.scale).round()
                    as i32
            );
            s.save_crop(size, visible.height() as u32, kind, name);
        }
    }
}
