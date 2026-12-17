use config::UpdateChannel;

#[must_use]
pub const fn channels() -> [UpdateChannel; 3] {
    [
        UpdateChannel::Stable,
        UpdateChannel::Beta,
        UpdateChannel::Nightly,
    ]
}
