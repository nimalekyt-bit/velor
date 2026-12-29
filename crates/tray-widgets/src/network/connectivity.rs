//! One event subscription for all top bars. WLAN association in Control Center
//! is separate from general Internet connectivity (which includes Ethernet).
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Foundation::EventRegistrationToken;
use windows::Networking::Connectivity::{NetworkInformation, NetworkStatusChangedEventHandler};

#[derive(Default)]
struct Dirty(AtomicBool);
impl Dirty {
    fn notify(&self) -> bool {
        !self.0.swap(true, Ordering::AcqRel)
    }
    fn take(&self) -> bool {
        self.0.swap(false, Ordering::AcqRel)
    }
}

pub struct Connectivity {
    token: Option<EventRegistrationToken>,
    dirty: Arc<Dirty>,
    sample: Option<Sample>,
}

impl Connectivity {
    #[must_use]
    pub fn subscribe() -> Self {
        let dirty = Arc::new(Dirty::default());
        let pending = dirty.clone();
        // Registration precedes the first read, so an event during that
        // read can queue a new observation. Never query COM in the callback.
        let callback = NetworkStatusChangedEventHandler::new(move |_| {
            if pending.notify() {
                win_platform::wake::signal();
            }
            Ok(())
        });
        Self {
            token: NetworkInformation::NetworkStatusChanged(&callback).ok(),
            dirty,
            sample: None,
        }
    }
    #[must_use]
    pub fn connected(&mut self) -> bool {
        let change = self.dirty.take();
        snapshot(
            &mut self.sample,
            Instant::now(),
            self.token.is_some(),
            change,
            super::query_connected,
        )
    }
}
impl Drop for Connectivity {
    fn drop(&mut self) {
        if let Some(token) = self.token.take() {
            let _ = NetworkInformation::RemoveNetworkStatusChanged(token);
        }
    }
}

#[derive(Clone, Copy)]
struct Sample {
    connected: bool,
    retry: Option<Instant>,
}

fn snapshot(
    sample: &mut Option<Sample>,
    now: Instant,
    subscribed: bool,
    change: bool,
    fetch: impl FnOnce() -> Option<bool>,
) -> bool {
    if !change
        && let Some(last) = sample
        && last.retry.is_none_or(|at| now < at)
    {
        return last.connected;
    }
    // On a transient COM error, keep the previous state and try again on
    // an existing UI tick. A healthy subscription has no retry deadline.
    let result = fetch();
    let connected = result.unwrap_or_else(|| sample.is_some_and(|s| s.connected));
    let retry = (!subscribed || result.is_none()).then(|| now + Duration::from_secs(2));
    *sample = Some(Sample { connected, retry });
    connected
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn subscribed_bars_share_a_single_query_until_an_event() {
        let mut sample = None;
        let t = Instant::now();
        let dirty = Dirty::default();
        assert!(snapshot(&mut sample, t, true, dirty.take(), || Some(true)));
        let later = t + Duration::from_secs(3600);
        assert!(snapshot(
            &mut sample,
            later,
            true,
            dirty.take(),
            || panic!()
        ));
        assert!(dirty.notify());
        assert!(!dirty.notify());
        assert!(!snapshot(&mut sample, later, true, dirty.take(), || Some(
            false
        )));
        assert!(!snapshot(
            &mut sample,
            later,
            true,
            dirty.take(),
            || panic!()
        ));
    }

    #[test]
    fn registration_failure_falls_back_on_existing_ticks() {
        let mut sample = None;
        let t = Instant::now();
        assert!(snapshot(&mut sample, t, false, false, || Some(true)));
        assert!(snapshot(
            &mut sample,
            t + Duration::from_millis(1999),
            false,
            false,
            || panic!()
        ));
        assert!(!snapshot(
            &mut sample,
            t + Duration::from_secs(2),
            false,
            false,
            || Some(false)
        ));
    }

    #[test]
    fn failed_read_preserves_previous_state_and_retries_once() {
        let mut sample = None;
        let t = Instant::now();
        assert!(snapshot(&mut sample, t, true, false, || Some(true)));
        assert!(snapshot(&mut sample, t, true, true, || None));
        assert!(snapshot(
            &mut sample,
            t + Duration::from_secs(1),
            true,
            false,
            || panic!()
        ));
        assert!(!snapshot(
            &mut sample,
            t + Duration::from_secs(2),
            true,
            false,
            || Some(false)
        ));
        assert!(!snapshot(
            &mut sample,
            t + Duration::from_secs(60),
            true,
            false,
            || panic!()
        ));
    }
}
