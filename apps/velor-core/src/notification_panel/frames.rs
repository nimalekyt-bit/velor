use super::*;
use tray_widgets::notifications::Entry;

#[test]
fn export_notification_polish_frames() {
    let Some(mut studio) = crate::popup_frames::Studio::new() else {
        return;
    };
    for kind in crate::popup_frames::KINDS {
        for (name, access, count) in [
            ("compact", Access::NoIdentity, 0),
            ("empty", Access::Allowed, 0),
            ("cards", Access::Allowed, 3),
        ] {
            let mut panel =
                NotificationPanel::open(&studio.mon, &mut studio.guard, &studio.ctx).unwrap();
            panel.snapshot = Snapshot {
                access,
                dnd: Some(false),
                focus: Some(true),
                entries: (0..count)
                    .map(|i| Entry {
                        id: i,
                        app: ["Календарь", "Загрузки", "Почта"][i as usize].into(),
                        title: [
                            "Встреча через 15 минут",
                            "Файлы готовы",
                            "Обновление проекта",
                        ][i as usize]
                            .into(),
                        body: [
                            "Обсуждение макетов и планов на неделю.",
                            "Design review.pdf сохранён в папке Загрузки.",
                            "Новые комментарии к макету верхней панели.",
                        ][i as usize]
                            .into(),
                        stamp: i as i64,
                    })
                    .collect(),
                ..Default::default()
            };
            panel.sync_layout(&studio.guard, &mut studio.ctx);
            let size = panel.popup.dcomp.size();
            studio.background(
                panel.popup.capture.as_mut().unwrap(),
                size,
                kind,
                "notifications",
            );
            panel.spring = Spring::new(1.);
            panel.render(
                &studio.locale,
                &studio.guard,
                &crate::popup_frames::theme(kind),
                &mut studio.ctx,
            );
            studio.save(size, kind, &format!("notifications-{name}"));
        }
    }
}
