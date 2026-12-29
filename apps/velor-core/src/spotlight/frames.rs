use super::*;
use crate::clip_history::Content;
use crate::popup_frames::{KINDS, Studio, theme};
use crate::spotlight_catalog::{EntryTarget, home::Page};
use std::time::{Duration, Instant};

fn populate(g: &mut VelorAppState) {
    g.config.clipboard_history = true;
    g.history
        .seed(Content::Text("https://example.org/design".into()));
    g.history.seed(Content::Text(
        "Проверить контраст панели на светлом фоне".into(),
    ));
    let pixels = win_platform::image_decode::decode_bytes_scaled_rgba(
        include_bytes!("../../../../assets/wallpapers/sonoma_horizon.jpg"),
        720,
        450,
    )
    .unwrap();
    g.history.seed(Content::Image {
        width: 720,
        height: 450,
        rgba: pixels,
    });
}

fn file_preview(p: &mut SpotlightPopup, s: &mut Studio, theme: &mut ThemeConfig, name: &str) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let file = root.join(name);
    let title = file.file_name().unwrap().to_str().unwrap().to_owned();
    p.navigate(Page::Home, &s.guard, &s.locale);
    p.catalog = vec![SpotEntry {
        title: title.clone(),
        subtitle: String::new(),
        kind_tag: String::new(),
        badge_color: [0.; 3],
        icon_path: None,
        target: EntryTarget::Path(file.to_str().unwrap().into()),
    }];
    p.query = title;
    p.recompute_matches(&s.locale);
    p.handle_event(
        HostWindowEvent::KeyChar(' '),
        &s.locale,
        &mut s.guard,
        theme,
    );
    assert!(p.quick.active());
    let deadline = Instant::now() + Duration::from_secs(10);
    while !p.quick.collect() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(p.quick.loaded());
}

#[test]
fn export_native_search_frames_when_requested() {
    let Some(mut s) = Studio::new() else {
        return;
    };
    populate(&mut s.guard);
    let mut p = SpotlightPopup::open(&s.mon, &mut s.guard, &s.ctx, &s.locale).unwrap();
    let size = p.dcomp.size();
    p.open_spring = Spring::new(1.);
    p.height_spring = Spring::new(354.);
    for kind in KINDS {
        let mut t = theme(kind);
        s.background(p.capture.as_mut().unwrap(), size, kind, "spot");
        p.show_history(&s.guard, &s.locale);
        assert_eq!(p.visible_count(), 6);
        p.render(2.75, &s.locale, &s.guard, &t, &mut s.ctx);
        s.save(size, kind, "clipboard");
        for (name, path) in [
            ("quick-clip", None),
            ("quick-image", Some("assets/wallpapers/sonoma_horizon.jpg")),
            ("quick-text", Some("tools/activity.md")),
        ] {
            if let Some(path) = path {
                file_preview(&mut p, &mut s, &mut t, path);
            } else {
                p.handle_event(
                    HostWindowEvent::KeyChar(' '),
                    &s.locale,
                    &mut s.guard,
                    &mut t,
                );
            }
            assert!(p.quick.active() && p.quick.loaded());
            p.render(2.75, &s.locale, &s.guard, &t, &mut s.ctx);
            s.save(size, kind, name);
            p.handle_event(
                HostWindowEvent::KeyChar(' '),
                &s.locale,
                &mut s.guard,
                &mut t,
            );
            assert!(!p.quick.active() && !p.closing);
        }
    }
}

#[test]
fn history_updates_preserve_identity_and_cancel_stale_clicks() {
    let Some(mut s) = Studio::new() else {
        return;
    };
    let mut t = theme("dark");
    let mut p = SpotlightPopup::open(&s.mon, &mut s.guard, &s.ctx, &s.locale).unwrap();
    for n in 0..9 {
        s.guard.history.seed(Content::Text(format!("item {n}")));
    }
    p.show_history(&s.guard, &s.locale);
    p.selected = 6;
    p.offset = 4;
    let old = p.entry(p.selected).unwrap().target.clone();
    p.handle_event(
        HostWindowEvent::LeftDown(210, 370),
        &s.locale,
        &mut s.guard,
        &mut t,
    );
    assert!(p.clips.pressed.is_some());
    s.guard.history.seed(Content::Text("another".into()));
    assert!(p.sync_history(&s.guard, &s.locale));
    assert!(p.entry(p.selected).unwrap().target == old);
    assert_eq!((p.selected, p.offset), (7, 5));
    assert!(p.clips.pressed.is_none());
    p.handle_event(
        HostWindowEvent::KeyChar(' '),
        &s.locale,
        &mut s.guard,
        &mut t,
    );
    assert!(p.quick.active());
    s.guard.history.clear();
    assert!(p.sync_history(&s.guard, &s.locale));
    assert!(!p.quick.active() && p.clips.atlas.is_empty());
    assert!(
        p.home
            .iter()
            .all(|e| !matches!(e.target, EntryTarget::History(_)))
    );
}
