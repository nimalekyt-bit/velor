use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Media::Control::GlobalSystemMediaTransportControlsSession as Session;
#[derive(Debug, Clone, PartialEq)]
pub struct Timeline {
    pub position: Duration,
    pub duration: Duration,
    pub sampled_at: Instant,
}
impl Timeline {
    pub fn position_at(&self, now: Instant, playing: bool) -> Duration {
        (self.position
            + if playing {
                now.saturating_duration_since(self.sampled_at)
            } else {
                Duration::ZERO
            })
        .min(self.duration)
    }
}
pub(super) fn read(session: &Session, playing: bool) -> Option<Timeline> {
    let properties = session.GetTimelineProperties().ok()?;
    let start = properties.StartTime().ok()?.Duration;
    let end = properties.EndTime().ok()?.Duration;
    if end <= start {
        return None;
    }
    let duration = Duration::from_nanos(((end - start) as u64).saturating_mul(100));
    let position = Duration::from_nanos(
        (properties
            .Position()
            .ok()?
            .Duration
            .saturating_sub(start)
            .max(0) as u64)
            .saturating_mul(100),
    )
    .min(duration);
    let now = Instant::now();
    let age = if playing {
        let ticks = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_nanos()
            / 100
            + 116444736000000000;
        properties
            .LastUpdatedTime()
            .ok()
            .and_then(|t| u128::try_from(t.UniversalTime).ok())
            .filter(|t| *t <= ticks && ticks - *t < 864000000000)
            .map(|t| Duration::from_nanos(((ticks - t) as u64).saturating_mul(100)))
            .unwrap_or_default()
    } else {
        Duration::ZERO
    };
    Some(Timeline {
        position,
        duration,
        sampled_at: now.checked_sub(age).unwrap_or(now),
    })
}
pub(super) fn seek(session: &Session, position: Duration, title: &str, artist: &str) -> bool {
    let Ok(properties) = session.TryGetMediaPropertiesAsync().and_then(|op| op.get()) else {
        return false;
    };
    if properties.Title().is_err()
        || properties
            .Title()
            .map(|s| s.to_string())
            .unwrap_or_default()
            != title
        || properties
            .Artist()
            .map(|s| s.to_string())
            .unwrap_or_default()
            != artist
    {
        return false;
    }
    if !session
        .GetPlaybackInfo()
        .and_then(|p| p.Controls())
        .and_then(|c| c.IsPlaybackPositionEnabled())
        .unwrap_or(false)
    {
        return false;
    }
    let Ok(t) = session.GetTimelineProperties() else {
        return false;
    };
    let Ok(start) = t.StartTime() else {
        return false;
    };
    let Ok(end) = t.EndTime() else {
        return false;
    };
    let requested = start
        .Duration
        .saturating_add((position.as_nanos() / 100).min(i64::MAX as u128) as i64)
        .clamp(start.Duration, end.Duration.max(start.Duration));
    session
        .TryChangePlaybackPositionAsync(requested)
        .and_then(|op| op.get())
        .unwrap_or(false)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timeline_advances_locally_only_for_playback_and_is_bounded() {
        let now = Instant::now();
        let timeline = Timeline {
            position: Duration::from_secs(12),
            duration: Duration::from_secs(100),
            sampled_at: now,
        };
        assert_eq!(
            timeline.position_at(now + Duration::from_secs(4), true),
            Duration::from_secs(16)
        );
        assert_eq!(
            timeline.position_at(now + Duration::from_secs(4), false),
            Duration::from_secs(12)
        );
        assert_eq!(
            timeline.position_at(now + Duration::from_secs(400), true),
            timeline.duration
        );
    }
}
