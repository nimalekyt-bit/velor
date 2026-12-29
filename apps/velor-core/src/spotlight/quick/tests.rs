use super::*;

#[test]
fn closing_or_replacing_preview_drops_pending_private_content() {
    let mut q = QuickLook::default();
    assert!(!q.active());
    assert!(!q.collect());
    let (tx, rx) = mpsc::channel();
    q.begin("first");
    q.pending = Some(rx);
    assert!(!q.collect());
    q.open_text("second", "текст");
    assert!(tx.send(None).is_err());
    assert!(q.active());
    assert!(matches!(q.preview.as_ref().map(|p| &p.body), Some(Body::Text(v)) if v == "текст"));
    q.open_rgba("third", 2, 2, &[255; 16]);
    assert!(matches!(
        q.preview.as_ref().map(|p| &p.body),
        Some(Body::Picture(_))
    ));
    q.close();
    assert!(!q.active() && !q.collect());
    assert!(q.preview.is_none() && q.atlas.is_none() && q.pending.is_none());
}

#[test]
fn one_reply_causes_one_redraw_and_no_polling_afterwards() {
    let mut q = QuickLook::default();
    let (tx, rx) = mpsc::channel();
    q.begin("test");
    q.pending = Some(rx);
    tx.send(None).unwrap();
    assert!(q.collect());
    assert!(!q.collect());
    assert!(q.active());
    assert!(q.pending.is_none());
}

#[test]
fn aspect_and_bounds_survive_dpi_scaling() {
    for dpi in [1., 1.25, 1.5, 1.75, 2.] {
        for size in [
            [100, 100],
            [301, 255],
            [1920, 1080],
            [1080, 1920],
            [13000, 32],
        ] {
            let [x, y, w, h] = image_rect(size).map(|v| v * dpi);
            assert!(x >= 27.9 * dpi && y >= 106.9 * dpi);
            assert!(x + w <= 532.1 * dpi && y + h <= 303.1 * dpi);
            assert!((w / h / (size[0] as f32 / size[1] as f32) - 1.).abs() < 1e-5);
        }
    }
}

#[test]
fn long_text_is_clipped_and_localized_without_changing_the_source() {
    let mut q = QuickLook::default();
    let text = "Первый абзац\n\n".to_owned() + &"Дальше ".repeat(350);
    q.open_text("Заметки.md", &text);
    for (lang, back) in [("ru", "Пробел"), ("en", "Space")] {
        let i = i18n::I18nService::new(lang, None);
        let mut cmds = Vec::new();
        q.draw(&i, 1.5, 354., [1.; 4], [0.8; 4], &mut cmds);
        let rows = cmds
            .iter()
            .filter_map(|c| match c {
                render_engine::OverlayDrawCmd::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(rows.contains(&"Первый абзац"));
        assert!(rows.iter().any(|s| s.starts_with(back)));
        assert!(rows.iter().any(|s| s.ends_with('…')));
        assert!(rows.len() <= 13);
        assert!(matches!(
            cmds.last(),
            Some(render_engine::OverlayDrawCmd::PopClip)
        ));
    }
}
