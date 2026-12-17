#[must_use]
pub fn reinhard_tonemap(linear: f32, hdr_white_nits: f32) -> f32 {
    let scale = (hdr_white_nits / 80.0).max(1.0);
    let x = (linear / scale).max(0.0);
    x / (1.0 + x)
}
