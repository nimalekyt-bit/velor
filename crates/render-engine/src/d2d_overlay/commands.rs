#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayTextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone)]
pub enum OverlayDrawCmd {
    RoundedPill {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        fill: [f32; 4],
        border: [f32; 4],
    },
    GradientPill {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        top: [f32; 4],
        bottom: [f32; 4],
        border: [f32; 4],
    },
    Text {
        text: String,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: [f32; 4],
        size_px: f32,
        bold: bool,
        align: OverlayTextAlign,
    },
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
        fill: [f32; 4],
    },
    RadialGlow {
        cx: f32,
        cy: f32,
        r: f32,
        color: [f32; 4],
    },
    StrokeCircle {
        cx: f32,
        cy: f32,
        r: f32,
        width: f32,
        color: [f32; 4],
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        width: f32,
        color: [f32; 4],
    },
    Arc {
        cx: f32,
        cy: f32,
        r: f32,
        start_deg: f32,
        sweep_deg: f32,
        width: f32,
        color: [f32; 4],
    },
    PushClipRounded {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
    },
    PopClip,
}
