//! A single UI consumer and any number of producers. SetEvent coalesces
//! bursts and stays signalled even if a producer runs just before the wait.
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::OnceLock;
use std::time::Duration;
use windows::Win32::Foundation::{HANDLE, WAIT_FAILED};
use windows::Win32::System::Threading::{CreateEventW, SetEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, QS_ALLINPUT,
};

fn event() -> Option<HANDLE> {
    static EVENT: OnceLock<Option<OwnedHandle>> = OnceLock::new();
    EVENT
        .get_or_init(|| {
            // SAFETY: an unnamed, auto-reset event with one process-lifetime owner.
            let handle = unsafe { CreateEventW(None, false, false, None) }.ok()?;
            Some(unsafe { OwnedHandle::from_raw_handle(handle.0) })
        })
        .as_ref()
        .map(|owned| HANDLE(owned.as_raw_handle()))
}

pub fn signal() {
    if let Some(handle) = event() {
        // SAFETY: the process-wide event outlives every producer.
        let _ = unsafe { SetEvent(handle) };
    }
}

fn timeout_ms(duration: Duration) -> u32 {
    duration
        .as_nanos()
        .div_ceil(1_000_000)
        .min(u128::from(u32::MAX - 1)) as u32
}

/// Leave messages queued for the normal UI pump. Never consume sent messages
/// or keyboard input in the producer's thread.
pub fn wait(timeout: Duration) {
    let handle = event();
    let mut ms = timeout_ms(timeout);
    if handle.is_none() {
        ms = ms.min(16);
    }
    // SAFETY: the optional handle is live and the slice lasts through this call.
    let result = unsafe {
        MsgWaitForMultipleObjectsEx(
            handle.as_ref().map(std::slice::from_ref),
            ms,
            QS_ALLINPUT,
            MWMO_INPUTAVAILABLE,
        )
    };
    if result == WAIT_FAILED {
        std::thread::sleep(timeout.min(Duration::from_millis(16)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fractional_deadlines_never_spin_or_turn_into_infinite_waits() {
        assert_eq!(timeout_ms(Duration::ZERO), 0);
        assert_eq!(timeout_ms(Duration::from_nanos(1)), 1);
        assert_eq!(timeout_ms(Duration::from_micros(2001)), 3);
        assert_eq!(timeout_ms(Duration::MAX), u32::MAX - 1);
    }
    #[test]
    fn early_signal_survives_until_consumer_waits() {
        use windows::Win32::{Foundation::WAIT_OBJECT_0, System::Threading::WaitForSingleObject};
        signal();
        // SAFETY: the static event cannot close between these calls.
        assert_eq!(
            unsafe { WaitForSingleObject(event().unwrap(), 0) },
            WAIT_OBJECT_0
        );
    }
}
