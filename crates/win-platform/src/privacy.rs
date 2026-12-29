//! Windows records device use separately from permission to use it. Observe
//! only the two capability branches. Nothing here opens a camera or microphone.
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::thread::{Builder, JoinHandle};
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME, RegNotifyChangeKeyValue,
};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects};
use windows::core::w;

mod owners;
mod store;
use store::Key;

#[derive(Default, Copy, Clone, Debug, PartialEq, Eq)]
pub struct Usage {
    pub microphone: bool,
    pub camera: bool,
}

#[derive(Default)]
struct Snapshot(AtomicU8);
impl Snapshot {
    fn changed(&self, usage: Usage) -> bool {
        let bits = u8::from(usage.microphone) | (u8::from(usage.camera) << 1);
        self.0.swap(bits, Ordering::AcqRel) != bits
    }
    fn publish(&self, usage: Usage) {
        if self.changed(usage) {
            crate::wake::signal();
        }
    }
    fn usage(&self) -> Usage {
        let bits = self.0.load(Ordering::Acquire);
        Usage {
            microphone: bits & 1 != 0,
            camera: bits & 2 != 0,
        }
    }
}

pub struct PrivacyWatch {
    stop: Arc<OwnedHandle>,
    snapshot: Arc<Snapshot>,
    worker: Option<JoinHandle<()>>,
}
impl PrivacyWatch {
    /// Keep one watch for all monitors. Registration, registry reads and
    /// owner checks stay on the worker thread, including the first snapshot.
    pub fn subscribe() -> Option<Self> {
        let stop = Arc::new(event()?);
        let snapshot = Arc::new(Snapshot::default());
        let worker_stop = stop.clone();
        let state = snapshot.clone();
        let worker = Builder::new()
            .name("velor-privacy".into())
            .spawn(move || {
                let _ = watch(&worker_stop, &state);
                state.publish(Usage::default());
            })
            .ok()?;
        Some(Self {
            stop,
            snapshot,
            worker: Some(worker),
        })
    }

    #[must_use]
    pub fn usage(&self) -> Usage {
        self.snapshot.usage()
    }
}
impl Drop for PrivacyWatch {
    fn drop(&mut self) {
        // SAFETY: both threads keep the stop event alive until the wait ends.
        let _ = unsafe { SetEvent(handle(&self.stop)) };
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
fn event() -> Option<OwnedHandle> {
    // SAFETY: unnamed auto-reset event with one owner and a single waiter.
    let h = unsafe { CreateEventW(None, false, false, None) }.ok()?;
    Some(unsafe { OwnedHandle::from_raw_handle(h.0) })
}
fn handle(owner: &OwnedHandle) -> HANDLE {
    HANDLE(owner.as_raw_handle())
}

struct Subscription {
    // Closing the key cancels registration before we release its event.
    key: Key,
    event: OwnedHandle,
    subtree: bool,
}
impl Subscription {
    fn new(key: Key, subtree: bool) -> Option<Self> {
        let this = Self {
            key,
            event: event()?,
            subtree,
        };
        this.arm().then_some(this)
    }

    fn arm(&self) -> bool {
        let filter = if self.subtree {
            REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET
        } else {
            REG_NOTIFY_CHANGE_NAME
        };
        // SAFETY: both handles belong to this subscription on its worker.
        unsafe {
            RegNotifyChangeKeyValue(self.key.0, self.subtree, filter, handle(&self.event), true)
                .is_ok()
        }
    }
}

// A new capability key may appear on first use. Watch direct child names
// on ConsentStore, plus changes under each existing capability separately.
fn watch(stop: &OwnedHandle, snapshot: &Snapshot) -> Option<()> {
    let root = Key::open(
        HKEY_CURRENT_USER,
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore"),
    )?;
    let parent = Subscription::new(root, false)?;
    loop {
        let sensors = [w!("microphone"), w!("webcam")]
            .map(|name| Subscription::new(Key::open(parent.key.0, name)?, true));
        loop {
            let records = sensors
                .each_ref()
                .map(|sub| sub.as_ref().map(|sub| sub.key.active()).unwrap_or_default());
            let (usage, owners) = owners::live(&records);
            drop(records);
            snapshot.publish(usage);
            let mut waits = vec![handle(stop), handle(&parent.event)];
            waits.extend(sensors.iter().flatten().map(|s| handle(&s.event)));
            waits.extend(owners.iter().map(handle));
            // SAFETY: 2..=6 live handles. No timer, periodic retry or sampling.
            let signalled = unsafe { WaitForMultipleObjects(&waits, false, INFINITE) };
            let index = signalled.0.checked_sub(WAIT_OBJECT_0.0)? as usize;
            match index {
                0 => return Some(()),
                1 if parent.arm() => break,
                1 => return None,
                i if i >= waits.len() => return None,
                i => {
                    // Re-arm before scanning so a write during the scan is observed.
                    // Reopen a deleted capability rather than retaining stale state.
                    if let Some(sensor) = sensors.iter().flatten().nth(i - 2)
                        && !sensor.arm()
                    {
                        break;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn idle_and_repeated_notifications_never_request_a_redraw() {
        let state = Snapshot::default();
        assert!(!state.changed(Usage::default()));
        for (microphone, camera) in [(true, false), (true, true), (false, true), (false, false)] {
            let next = Usage { microphone, camera };
            assert!(state.changed(next));
            assert_eq!(state.usage(), next);
            assert!(!state.changed(next));
        }
    }
}
