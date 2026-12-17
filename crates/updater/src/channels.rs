use config::UpdateChannel;
use semver::Version;

#[must_use]
pub fn is_newer_version(current: &str, candidate: &str, channel: UpdateChannel) -> bool {
    let (Ok(cur), Ok(cand)) = (Version::parse(current), Version::parse(candidate)) else {
        return false;
    };
    if !cand.pre.is_empty() && channel == UpdateChannel::Stable {
        return false;
    }
    cand > cur
}
