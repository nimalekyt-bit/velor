use std::time::{Duration, Instant};
pub(super) fn wait(next_wallpaper: Option<Instant>, fallback_ms: u64) {
    let fallback = Duration::from_millis(fallback_ms);
    let delay = next_wallpaper.map_or(fallback, |deadline| {
        deadline
            .saturating_duration_since(Instant::now())
            .min(Duration::from_millis(17))
    });
    if !delay.is_zero() {
        std::thread::sleep(delay);
    }
}
