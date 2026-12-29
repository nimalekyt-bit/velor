use super::*;
use windows::Win32::Foundation::APPMODEL_ERROR_NO_PACKAGE;
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
use windows::core::PWSTR;

fn packaged() -> bool {
    let mut size = 0;
    (unsafe { GetCurrentPackageFullName(&mut size, PWSTR::null()) }) != APPMODEL_ERROR_NO_PACKAGE
}
fn read(
    listener: Option<&UserNotificationListener>,
    focus: Option<&FocusSessionManager>,
    failed: bool,
) -> Snapshot {
    let mut snapshot = Snapshot {
        focus: focus.and_then(|f| f.IsFocusActive().ok()),
        action_failed: failed,
        ..Default::default()
    };
    snapshot.dnd = ToastNotificationManager::GetDefault()
        .and_then(|m| m.NotificationMode())
        .ok()
        .map(|m| m != windows::UI::Notifications::ToastNotificationMode::Unrestricted);
    snapshot.access = if !packaged() {
        Access::NoIdentity
    } else {
        listener
            .and_then(|l| l.GetAccessStatus().ok())
            .map(access)
            .unwrap_or(Access::Unavailable)
    };
    if snapshot.access == Access::Allowed {
        match entries(listener.unwrap()) {
            Ok(rows) => snapshot.entries = rows,
            Err(_) => snapshot.access = Access::Unavailable,
        }
    }
    snapshot
}
pub(super) fn run(
    rx: mpsc::Receiver<Command>,
    tx: SyncSender<Command>,
    state: Arc<Mutex<Snapshot>>,
    version: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
) {
    let initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let listener = UserNotificationListener::Current().ok();
    let focus = FocusSessionManager::IsSupported()
        .ok()
        .filter(|s| *s)
        .and_then(|_| FocusSessionManager::GetDefault().ok());
    let events = tx.clone();
    let notify = listener.as_ref().and_then(|l| {
        l.NotificationChanged(&TypedEventHandler::new(move |_, _| {
            let _ = events.try_send(Command::Refresh);
            Ok(())
        }))
        .ok()
    });
    let events = tx.clone();
    let focus_token = focus.as_ref().and_then(|f| {
        f.IsFocusActiveChanged(&TypedEventHandler::new(move |_, _| {
            let _ = events.try_send(Command::Refresh);
            Ok(())
        }))
        .ok()
    });
    let mode = ToastNotificationManager::GetDefault().ok();
    let events = tx;
    let mode_token = mode.as_ref().and_then(|m| {
        m.NotificationModeChanged(&TypedEventHandler::new(move |_, _| {
            let _ = events.try_send(Command::Refresh);
            Ok(())
        }))
        .ok()
    });
    let mut command = Command::Refresh;
    loop {
        if stop.load(Ordering::Acquire) {
            break;
        }
        let failed = match command {
            Command::Stop => break,
            Command::RequestAccess => listener
                .as_ref()
                .is_none_or(|l| l.RequestAccessAsync().and_then(|a| a.get()).is_err()),
            Command::ToggleFocus => focus.as_ref().is_none_or(|f| {
                if f.IsFocusActive().unwrap_or(false) {
                    f.DeactivateFocus().is_err()
                } else {
                    f.TryStartFocusSession().is_err()
                }
            }),
            Command::Refresh => false,
        };
        let snapshot = read(listener.as_ref(), focus.as_ref(), failed);
        if let Ok(mut value) = state.lock()
            && *value != snapshot
        {
            *value = snapshot;
            version.fetch_add(1, Ordering::Release);
            win_platform::wake::signal();
        }
        let Ok(next) = rx.recv() else {
            break;
        };
        command = next;
    }
    if let (Some(l), Some(t)) = (&listener, notify) {
        let _ = l.RemoveNotificationChanged(t);
    }
    if let (Some(f), Some(t)) = (&focus, focus_token) {
        let _ = f.RemoveIsFocusActiveChanged(t);
    }
    if let (Some(m), Some(t)) = (&mode, mode_token) {
        let _ = m.RemoveNotificationModeChanged(t);
    }
    drop((listener, focus, mode));
    if initialized {
        unsafe { CoUninitialize() };
    }
}
