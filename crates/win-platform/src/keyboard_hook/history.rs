//! Use the existing hook after watchdog, heartbeat and injected-input checks.
use super::{VK_LWIN, VK_RWIN, hook_state, mask_start, modifier_is_down, pressed};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

pub const OPEN: u8 = 10;
static ENABLED: AtomicBool = AtomicBool::new(false);
thread_local! { static HELD: Cell<bool> = const { Cell::new(false) }; }

pub fn enable(on: bool) {
    ENABLED.store(on, Ordering::Release);
}
pub(super) fn reset() {
    HELD.set(false);
}

fn candidate(win: bool, extra: bool, repeated: bool) -> bool {
    win && !extra && !repeated
}

pub(super) fn route(down: bool) -> bool {
    if !down {
        return HELD.replace(false);
    }
    if HELD.get() {
        return true;
    }
    if !ENABLED.load(Ordering::Acquire)
        || !candidate(
            pressed(VK_LWIN) || pressed(VK_RWIN),
            modifier_is_down(),
            pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_V),
        )
    {
        return false;
    }
    let Ok(guard) = hook_state().sender.try_lock() else {
        return false;
    };
    let Some(tx) = guard.as_ref() else {
        return false;
    };
    if !mask_start(None) || tx.send(OPEN).is_err() {
        return false;
    }
    HELD.set(true);
    crate::wake::signal();
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn consume_only_a_new_unmodified_win_v() {
        for flags in 0..8 {
            assert_eq!(
                candidate(flags & 1 != 0, flags & 2 != 0, flags & 4 != 0),
                flags == 1
            );
        }
    }
}
