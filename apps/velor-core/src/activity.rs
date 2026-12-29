//! A lease exists only while a provider is active. Stop events clear it
//! immediately. A crash, disconnect or sleep cannot leave a permanent badge.
use crate::dynamic_island::Activity;
use ipc::protocol::ActivityEvent;
use std::time::{Duration, Instant};

const TTL: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct Sources {
    recording: Option<Instant>,
    download: Option<(Instant, u8)>,
}

impl Sources {
    pub fn apply(&mut self, event: ActivityEvent, now: Instant) -> bool {
        match event {
            ActivityEvent::Recording(active) => {
                self.recording = active.then_some(now + TTL);
            }
            ActivityEvent::Download(Some(101..)) => return false,
            ActivityEvent::Download(percent) => {
                self.download = percent.map(|p| (now + TTL, p));
            }
        }
        true
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.recording
            .into_iter()
            .chain(self.download.map(|(t, _)| t))
            .min()
    }

    pub fn snapshot(&mut self, enabled: bool, now: Instant, internal: Option<u8>) -> Activity {
        self.recording = self.recording.filter(|t| enabled && now < *t);
        self.download = self.download.filter(|(t, _)| enabled && now < *t);
        Activity {
            recording: self.recording.is_some(),
            download_percent: internal.or(self.download.map(|(_, n)| n)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ActivityEvent::{Download, Recording};

    #[test]
    fn independent_leases_expire_and_disarm_without_polling() {
        let mut s = Sources::default();
        let now = Instant::now();
        assert_eq!(s.deadline(), None);
        assert!(s.apply(Recording(true), now));
        assert!(s.apply(Download(Some(34)), now + Duration::from_secs(2)));
        assert!(!s.apply(Download(Some(101)), now));
        assert_eq!(s.deadline(), Some(now + TTL));
        assert!(s.snapshot(true, now, None).recording);
        assert_eq!(
            s.snapshot(true, now + TTL, None),
            Activity {
                download_percent: Some(34),
                recording: false
            }
        );
        assert_eq!(
            s.snapshot(true, now + TTL + Duration::from_secs(2), None),
            Activity::default()
        );
        assert_eq!(s.deadline(), None);
    }
    #[test]
    fn stop_and_revocation_forget_the_last_report() {
        let mut s = Sources::default();
        let now = Instant::now();
        for event in [
            Recording(true),
            Download(Some(0)),
            Recording(false),
            Download(None),
        ] {
            assert!(s.apply(event, now));
        }
        assert_eq!(s.deadline(), None);
        s.apply(Recording(true), now);
        s.apply(Download(Some(90)), now);
        assert_eq!(s.snapshot(false, now, Some(2)).download_percent, Some(2));
        assert_eq!(s.snapshot(true, now, None), Activity::default());
        assert_eq!(s.deadline(), None);
    }
}
