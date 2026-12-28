//! Per-launch events. Only the UI loop can renew the heartbeat.
//! A revoked lease cannot become ready again after the UI unfreezes.
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, OpenEventW, OpenProcess, PROCESS_SYNCHRONIZE,
    SYNCHRONIZATION_SYNCHRONIZE, SetEvent, WaitForMultipleObjects, WaitForSingleObject,
};
use windows::core::{HSTRING, Result};

const STARTUP: Duration = Duration::from_secs(8);
const TIMEOUT_MS: u32 = 15_000;
static SERIAL: AtomicU64 = AtomicU64::new(1);

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: each successful Create/Open gives us one owned handle.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
impl Owned {
    fn signal(&self) -> Result<()> {
        // SAFETY: handle remains open throughout the call.
        unsafe { SetEvent(self.0) }
    }
    fn signaled(&self) -> bool {
        // SAFETY: zero-timeout check on a live manual-reset event.
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

struct Events {
    ready: Owned,
    beat: Owned,
    stop: Owned,
    revoked: Owned,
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
            revoked: event("revoked")?,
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
        Ok(Self {
            events: Events::connect(&id, true)?,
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

/// Returns true only when the shell should be restored.
pub fn supervise(pid: u32, id: &str) -> Result<bool> {
    wait_for_parent(pid, id, TIMEOUT_MS)
}

fn wait_for_parent(pid: u32, id: &str, timeout: u32) -> Result<bool> {
    let events = Events::connect(id, false)?;
    // SAFETY: only waiting for termination, no memory or modification access.
    let parent = Owned(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid)? });
    let handles = [events.stop.0, parent.0, events.beat.0];
    events.ready.signal()?;
    loop {
        // SAFETY: owners outlive the wait. Relative waits exclude sleep on Windows 10/11.
        let outcome = unsafe { WaitForMultipleObjects(&handles, false, timeout) };
        if outcome == WAIT_OBJECT_0 {
            return Ok(false);
        }
        if outcome.0 == WAIT_OBJECT_0.0 + 2 {
            continue;
        }
        // Revoke before recovery so a returning UI cannot reclaim the taskbar.
        let _ = events.revoked.signal();
        if outcome == WAIT_TIMEOUT && events.stop.signaled() {
            return Ok(false);
        }
        return Ok(true);
    }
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
    fn orderly_stop_does_not_restore_over_next_session() {
        let lease = Lease::create().unwrap();
        let worker = monitor(&lease, 3000);
        ready(&lease);
        lease.disarm();
        assert!(!worker.join().unwrap());
    }
}
