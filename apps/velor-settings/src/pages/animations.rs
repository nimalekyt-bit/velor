use config::AnimationPreset;

#[must_use]
pub const fn presets() -> [AnimationPreset; 4] {
    [
        AnimationPreset::Airy,
        AnimationPreset::MacOs,
        AnimationPreset::Snappy,
        AnimationPreset::ReduceMotion,
    ]
}
