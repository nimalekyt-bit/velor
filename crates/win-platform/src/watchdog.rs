//! Per-launch events. Only the UI loop can renew the heartbeat.
//! A revoked lease cannot become ready again after the UI unfreezes.
mod emergency;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CreateEventW, CreateWaitableTimerW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, OpenProcess,
    PROCESS_SYNCHRONIZE, SYNCHRONIZATION_SYNCHRONIZE, SetEvent, SetWaitableTimer,
    WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, QS_HOTKEY, QS_POSTMESSAGE,
};
use windows::core::{HSTRING, Result};

const STARTUP: Duration = Duration::from_secs(8);
const TIMEOUT_MS: u32 = 15_000;
static SERIAL: AtomicU64 = AtomicU64::new(1);

pub(crate) struct Owned(pub(crate) HANDLE);
// SAFETY: kernel process and event handles can be waited on and signalled from
// any thread. The last owning reference closes the handle exactly once.
unsafe impl Send for Owned {}
unsafe impl Sync for Owned {}

static CURRENT: Mutex<Option<Arc<Owned>>> = Mutex::new(None);

/// Sticky until an explicit new replacement lease. The low-level keyboard
/// hook must pass through even when the UI that renews the lease is wedged.
#[must_use]
pub fn revoked() -> bool {
    revocation_event().is_some_and(|event| event.signaled())
}

pub(crate) fn revocation_event() -> Option<Arc<Owned>> {
    CURRENT.lock().ok()?.clone()
}
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: each successful Create/Open gives us one owned handle.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
impl Owned {
    pub(crate) fn signal(&self) -> Result<()> {
        // SAFETY: handle remains open throughout the call.
        unsafe { SetEvent(self.0) }
    }
    pub(crate) fn signaled(&self) -> bool {
        // SAFETY: zero-timeout check on a live manual-reset event.
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

struct Events {
    ready: Owned,
    beat: Owned,
    stop: Owned,
    revoked: Arc<Owned>,
}
impl Events {
    fn connect(id: &str, create: bool) -> Result<Self> {
        let event = |kind: &str| {
            let name = HSTRING::from(format!(r"Local\Velor.Watch.{id}.{kind}"));
            // SAFETY: the name is owned for the call. No handle inheritance.
            unsafe {
                if create {
                    CreateEventW(None, kind != "beat", false, &name).map(Owned)
                } else {
                    OpenEventW(
                        EVENT_MODIFY_STATE | SYNCHRONIZATION_SYNCHRONIZE,
                        false,
                        &name,
                    )
                    .map(Owned)
                }
            }
        };
        Ok(Self {
            ready: event("ready")?,
            beat: event("beat")?,
            stop: event("stop")?,
            revoked: Arc::new(event("revoked")?),
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Status {
    Starting,
    Ready,
    Failed,
}

pub struct Lease {
    id: String,
    events: Events,
    started: Instant,
}
impl Lease {
    pub fn create() -> Result<Self> {
        let id = format!(
            "{}.{}.{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        let events = Events::connect(&id, true)?;
        if let Ok(mut guard) = CURRENT.lock() {
            *guard = Some(Arc::clone(&events.revoked));
        }
        crate::window_host::refresh_shortcuts();
        Ok(Self {
            events,
            id,
            started: Instant::now(),
        })
    }
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn pulse(&self) -> Status {
        if self.events.revoked.signaled() || self.events.beat.signal().is_err() {
            Status::Failed
        } else if self.events.ready.signaled() {
            Status::Ready
        } else if self.started.elapsed() >= STARTUP {
            Status::Failed
        } else {
            Status::Starting
        }
    }
    pub fn disarm(&self) {
        let _ = self.events.stop.signal();
    }
}

/// Only publish readiness once the emergency key is registered and a
/// per-monitor snapshot is available, while Explorer still owns the desktop.
pub fn supervise(pid: u32, id: &str) -> Result<()> {
    let events = Events::connect(id, false)?;
    // SAFETY: only waiting for termination, no memory or modification access.
    let parent = Owned(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid)? });
    let _owner = crate::shell_owner::ShellOwner::pin()?;
    if events.stop.signaled() || parent.signaled() {
        return Ok(());
    }
    let _emergency = emergency::Hotkey::register()?;
    let original = crate::display_topology::enumerate_monitors();
    if !original.is_empty() && wait(&events, &parent, TIMEOUT_MS, true)? {
        if !parent.signaled() {
            emergency::lower_dock_hosts(pid);
        }
        crate::taskbar_hider::restore_explorer_async();
        crate::appbar::restore_work_areas(&original);
    }
    Ok(())
}

fn wait(events: &Events, parent: &Owned, timeout: u32, interactive: bool) -> Result<bool> {
    // Only a genuine UI heartbeat can extend the deadline. An unrelated
    // posted message, input notification or desktop switch cannot rearm it.
    // Relative Windows timers exclude time asleep on supported versions.
    let deadline = Owned(unsafe { CreateWaitableTimerW(None, false, None)? });
    let arm = || {
        let due = -i64::from(timeout) * 10_000;
        // SAFETY: relative due time in 100ns units. No APC and no resume from sleep.
        unsafe { SetWaitableTimer(deadline.0, &due, 0, None, None, false) }
    };
    arm()?;
    let handles = [events.stop.0, parent.0, events.beat.0, deadline.0];
    emergency::init_queue();
    events.ready.signal()?;
    loop {
        // SAFETY: owners outlive the wait.
        let outcome = unsafe {
            MsgWaitForMultipleObjectsEx(
                Some(&handles),
                INFINITE,
                QS_HOTKEY | QS_POSTMESSAGE,
                MWMO_INPUTAVAILABLE,
            )
        };
        if outcome == WAIT_OBJECT_0 || events.stop.signaled() {
            return Ok(false);
        }
        // Check the queue even if another heartbeat won the same wait.
        if !emergency::requested() {
            if outcome.0 == WAIT_OBJECT_0.0 + handles.len() as u32 {
                continue;
            }
            let heartbeat = outcome.0 == WAIT_OBJECT_0.0 + 2;
            let paused =
                outcome.0 == WAIT_OBJECT_0.0 + 3 && interactive && emergency::session_inactive();
            if (heartbeat || paused) && arm().is_ok() {
                continue;
            }
        }
        // Never check stop again after revoking: the core may observe the
        // revocation immediately and disarm before we finish the recovery.
        if events.stop.signaled() {
            return Ok(false);
        }
        events.revoked.signal()?;
        return Ok(true);
    }
}

#[cfg(test)]
fn wait_for_parent(pid: u32, id: &str, timeout: u32) -> Result<bool> {
    let events = Events::connect(id, false)?;
    // SAFETY: tests use a synchronization-only handle to this process.
    let parent = Owned(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid)? });
    wait(&events, &parent, timeout, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn monitor(lease: &Lease, timeout: u32) -> std::thread::JoinHandle<bool> {
        let id = lease.id().to_owned();
        std::thread::spawn(move || wait_for_parent(std::process::id(), &id, timeout).unwrap())
    }
    fn ready(lease: &Lease) {
        let until = Instant::now() + Duration::from_secs(3);
        while lease.pulse() != Status::Ready {
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    #[test]
    fn frozen_ui_revokes_and_cannot_rearm() {
        let lease = Lease::create().unwrap();
        assert_eq!(lease.pulse(), Status::Starting);
        let worker = monitor(&lease, 150);
        ready(&lease);
        assert!(worker.join().unwrap());
        assert_eq!(lease.pulse(), Status::Failed);
    }
    #[test]
    fn emergency_message_revokes_without_a_heartbeat_or_desktop_mutation() {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::System::Threading::GetCurrentThreadId;
        use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_HOTKEY};
        let lease = Lease::create().unwrap();
        let id = lease.id().to_owned();
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            // SAFETY: only report the id of the current test thread.
            tx.send(unsafe { GetCurrentThreadId() }).unwrap();
            wait_for_parent(std::process::id(), &id, 5000).unwrap()
        });
        let tid = rx.recv().unwrap();
        ready(&lease);
        let until = Instant::now() + Duration::from_secs(2);
        // SAFETY: target the test queue, never another process or the desktop.
        unsafe {
            PostThreadMessageW(tid, WM_HOTKEY, WPARAM(emergency::ID as usize), LPARAM(0)).unwrap();
        }
        while lease.pulse() != Status::Failed {
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(3));
        }
        assert!(worker.join().unwrap());
        assert_eq!(lease.pulse(), Status::Failed);
    }

    #[test]
    fn orderly_stop_does_not_restore_over_next_session() {
        let lease = Lease::create().unwrap();
        let worker = monitor(&lease, 3000);
        ready(&lease);
        lease.disarm();
        assert!(!worker.join().unwrap());
    }
}
