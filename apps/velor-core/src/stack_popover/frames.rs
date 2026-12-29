use super::*;
#[test]
fn stack_fan_grid_frames() {
    let Some(mut studio) = crate::popup_frames::Studio::new() else {
        return;
    };
    for kind in crate::popup_frames::KINDS {
        let theme = crate::popup_frames::theme(kind);
        for view in [StackView::Fan, StackView::Grid] {
            studio.guard.config.stacks.view = view;
            let mut pop = StackPopover::open(
                &studio.mon,
                1280,
                DockPosition::Bottom,
                &mut studio.guard,
                &studio.ctx,
            )
            .unwrap();
            pop.entries = (0..7)
                .map(|i| StackEntry {
                    name: format!("Design {}.pdf", i + 1),
                    path: "C:/Windows/explorer.exe".into(),
                    is_dir: false,
                    size_label: "240 KB".into(),
                    modified_secs: 0,
                })
                .collect();
            let size = pop.dcomp.size();
            studio.background(pop.capture.as_mut().unwrap(), size, kind, "stack");
            pop.open_spring = Spring::new(1.);
            pop.render(0., &studio.locale, &studio.guard, &theme, &mut studio.ctx);
            studio.save(
                size,
                kind,
                if view == StackView::Fan {
                    "stack-fan"
                } else {
                    "stack-grid"
                },
            );
            if view == StackView::Fan {
                pop.open_spring = Spring::new(0.56);
                pop.render(0., &studio.locale, &studio.guard, &theme, &mut studio.ctx);
                studio.save_translucent(size, kind, "stack-bloom-midpoint");
            }
        }
    }
}
