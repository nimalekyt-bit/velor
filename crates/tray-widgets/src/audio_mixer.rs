#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioEndpointSnapshot {
    pub volume_scalar: f32,
    pub muted: bool,
}
