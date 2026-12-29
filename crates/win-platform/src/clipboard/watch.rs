//! All reads, including delayed rendering by a clipboard owner, run off
//! the UI thread. In between changes the worker waits indefinitely.
use super::{Content, Open, Owner, Policy, Raw};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, GetClipboardSequenceNumber, RemoveClipboardFormatListener,
};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE,
    PeekMessageW, QS_ALLINPUT, WM_CLIPBOARDUPDATE, WM_QUIT,
};

pub struct Watch {
    shared: Arc<Shared>,
    rx: Receiver<Content>,
}

struct Shared {
    stop: OwnedHandle,
    available: AtomicBool,
}

impl Shared {
    fn event(&self) -> HANDLE {
        HANDLE(self.stop.as_raw_handle())
    }
    fn stopped(&self, timeout: u32) -> bool {
        // SAFETY: the stop event lives as long as either side of the subscription.
        unsafe { WaitForSingleObject(self.event(), timeout) != WAIT_TIMEOUT }
    }
    fn status(&self, on: bool) {
        self.available.store(on, Ordering::Release);
        crate::wake::signal();
    }
}

impl Watch {
    pub fn start() -> Option<Self> {
        // SAFETY: a private manual-reset event managed by OwnedHandle.
        let stop =
            unsafe { OwnedHandle::from_raw_handle(CreateEventW(None, true, false, None).ok()?.0) };
        let shared = Arc::new(Shared {
            stop,
            available: AtomicBool::new(false),
        });
        let worker = Arc::clone(&shared);
        let (tx, rx) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("velor-clipboard".into())
            .spawn(move || {
                let _ = listen(&worker, &tx);
                worker.status(false);
            })
            .ok()?;
        Some(Self { shared, rx })
    }

    pub fn available(&self) -> bool {
        self.shared.available.load(Ordering::Acquire)
    }

    pub fn take(&self) -> Option<Content> {
        self.rx.try_recv().ok()
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: wake the worker even if it has no window yet. Dropping the
        // receiver also releases a worker blocked on its one-slot channel.
        let _ = unsafe { SetEvent(self.shared.event()) };
    }
}

fn listen(shared: &Shared, tx: &SyncSender<Content>) -> Option<()> {
    let owner = Owner::new()?;
    let policy = Policy::register()?;
    // SAFETY: owner lives until after the matching remove on this thread.
    unsafe { AddClipboardFormatListener(owner.0) }.ok()?;
    // Skip preexisting clipboard content, including notifications queued
    // during registration or externally posted with no sequence change.
    let mut last = unsafe { GetClipboardSequenceNumber() };
    shared.status(true);
    while wait_for_change(&owner, shared) {
        if let Some(raw) = capture(&owner, shared, &policy, &mut last)
            && !shared.stopped(0)
            && let Some(content) = raw.decode()
        {
            if shared.stopped(0) || tx.send(content).is_err() {
                break;
            }
            crate::wake::signal();
        }
    }
    // SAFETY: this thread created and registered owner.
    let _ = unsafe { RemoveClipboardFormatListener(owner.0) };
    Some(())
}

fn wait_for_change(owner: &Owner, shared: &Shared) -> bool {
    // SAFETY: only this worker services the private window and its queue.
    unsafe {
        loop {
            let result = MsgWaitForMultipleObjectsEx(
                Some(&[shared.event()]),
                INFINITE,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
            if result.0 != WAIT_OBJECT_0.0 + 1 {
                return false;
            }
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT || shared.stopped(0) {
                    return false;
                }
                if msg.hwnd == owner.0 && msg.message == WM_CLIPBOARDUPDATE {
                    return true;
                }
                DispatchMessageW(&msg);
            }
        }
    }
}

fn capture(owner: &Owner, shared: &Shared, policy: &Policy, last: &mut u32) -> Option<Raw> {
    // Another listener may be inspecting this change. Retry only in response
    // to this notification and only for a bounded, cancellable interval.
    for delay in [0, 5, 15, 40] {
        if shared.stopped(delay) {
            break;
        }
        if let Some(open) = Open::new(owner.0) {
            // SAFETY: read-only counter while the clipboard is open.
            let current = unsafe { GetClipboardSequenceNumber() };
            if current == 0 || current == *last || shared.stopped(0) {
                break;
            }
            *last = current;
            return Raw::read(&open, policy);
        }
    }
    None
}
