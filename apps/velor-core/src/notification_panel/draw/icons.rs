use render_engine::OverlayDrawCmd as Cmd;
pub(super) fn tile(out: &mut Vec<Cmd>, index: usize, [cx, cy]: [f32; 2], s: f32, color: [f32; 4]) {
    if index == 0 {
        out.push(Cmd::Arc {
            cx,
            cy,
            r: 6. * s,
            start_deg: 65.,
            sweep_deg: 230.,
            width: 1.4 * s,
            color,
        });
        out.push(Cmd::Arc {
            cx: cx + 3.3 * s,
            cy,
            r: 5.5 * s,
            start_deg: 98.1,
            sweep_deg: 163.8,
            width: 1.4 * s,
            color,
        });
    } else {
        out.push(Cmd::StrokeCircle {
            cx,
            cy,
            r: 6. * s,
            width: 1.4 * s,
            color,
        });
        for (dx, dy) in [(0., -3.), (2.5, 1.5)] {
            out.push(Cmd::Line {
                x1: cx,
                y1: cy,
                x2: cx + dx * s,
                y2: cy + dy * s,
                width: 1.3 * s,
                color,
            });
        }
    }
}
pub(super) fn chevron(out: &mut Vec<Cmd>, [cx, cy]: [f32; 2], s: f32, color: [f32; 4]) {
    for dy in [-3., 3.] {
        out.push(Cmd::Line {
            x1: cx - 1.5 * s,
            y1: cy + dy * s,
            x2: cx + 1.5 * s,
            y2: cy,
            width: 1.3 * s,
            color,
        });
    }
}
