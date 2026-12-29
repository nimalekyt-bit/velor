//! Notification history comes exclusively from Windows UserNotificationListener.
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc::{self, SyncSender},
};
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{NotificationKinds, ToastNotificationManager};
use windows::UI::Shell::FocusSessionManager;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::HSTRING;
mod worker;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Access {
    #[default]
    Loading,
    Allowed,
    Denied,
    Unspecified,
    NoIdentity,
    Unavailable,
}
impl Access {
    pub fn key(self) -> &'static str {
        match self {
            Self::Loading => "notifications-loading",
            Self::Allowed => "notifications-allowed",
            Self::Denied => "notifications-denied",
            Self::Unspecified => "notifications-request",
            Self::NoIdentity => "notifications-no-identity",
            Self::Unavailable => "notifications-unavailable",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: u32,
    pub app: String,
    pub title: String,
    pub body: String,
    pub stamp: i64,
}
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub access: Access,
    pub entries: Vec<Entry>,
    pub focus: Option<bool>,
    pub dnd: Option<bool>,
    pub action_failed: bool,
}
#[derive(Debug)]
pub enum Command {
    Refresh,
    RequestAccess,
    ToggleFocus,
    Stop,
}
pub struct Listener {
    tx: SyncSender<Command>,
    state: Arc<Mutex<Snapshot>>,
    version: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
}
impl Listener {
    pub fn open() -> Option<Self> {
        let (tx, rx) = mpsc::sync_channel(8);
        let state = Arc::new(Mutex::new(Snapshot::default()));
        let output = state.clone();
        let events = tx.clone();
        let version = Arc::new(AtomicU64::new(1));
        let changed = version.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        std::thread::Builder::new()
            .name("velor-notifications".into())
            .spawn(move || worker::run(rx, events, output, changed, stopped))
            .ok()?;
        Some(Self {
            tx,
            state,
            version,
            stop,
        })
    }
    pub fn snapshot_if_changed(&self, seen: &mut u64) -> Option<Snapshot> {
        if self.version.load(Ordering::Acquire) == *seen {
            return None;
        }
        let state = self.state.lock().ok()?;
        *seen = self.version.load(Ordering::Acquire);
        Some(state.clone())
    }
    pub fn send(&self, cmd: Command) {
        let _ = self.tx.try_send(cmd);
    }
}
impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = self.tx.try_send(Command::Stop);
    }
}
fn access(status: UserNotificationListenerAccessStatus) -> Access {
    match status {
        UserNotificationListenerAccessStatus::Allowed => Access::Allowed,
        UserNotificationListenerAccessStatus::Denied => Access::Denied,
        _ => Access::Unspecified,
    }
}
fn bounded(s: impl AsRef<str>, limit: usize) -> String {
    s.as_ref()
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(limit)
        .collect()
}
fn entries(listener: &UserNotificationListener) -> windows::core::Result<Vec<Entry>> {
    let values = listener
        .GetNotificationsAsync(NotificationKinds::Toast)?
        .get()?;
    let mut out = Vec::new();
    for value in values.into_iter().take(256) {
        let notification = value.Notification()?;
        let binding = notification
            .Visual()?
            .GetBinding(&HSTRING::from("ToastGeneric"))?;
        let texts = binding.GetTextElements()?;
        let lines: Vec<_> = texts
            .into_iter()
            .take(8)
            .filter_map(|t| t.Text().ok())
            .map(|t| bounded(t.to_string(), 2048))
            .collect();
        let app = value
            .AppInfo()
            .and_then(|a| a.DisplayInfo())
            .and_then(|d| d.DisplayName())
            .map(|s| bounded(s.to_string(), 120))
            .unwrap_or_default();
        out.push(Entry {
            id: value.Id()?,
            app,
            title: lines.first().cloned().unwrap_or_default(),
            body: lines.iter().skip(1).cloned().collect::<Vec<_>>().join("\n"),
            stamp: value.CreationTime()?.UniversalTime,
        });
    }
    out.sort_by_key(|e| std::cmp::Reverse(e.stamp));
    out.truncate(64);
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closing_a_full_queue_is_nonblocking_and_always_sets_stop() {
        let (tx, _rx) = mpsc::sync_channel(8);
        for _ in 0..8 {
            tx.try_send(Command::Refresh).unwrap();
        }
        let stop = Arc::new(AtomicBool::new(false));
        let listener = Listener {
            tx,
            state: Arc::new(Mutex::new(Snapshot::default())),
            version: Arc::new(AtomicU64::new(1)),
            stop: stop.clone(),
        };
        drop(listener);
        assert!(stop.load(Ordering::Acquire));
    }
    #[test]
    fn unchanged_snapshot_is_never_cloned_again() {
        let (tx, _rx) = mpsc::sync_channel(8);
        let listener = Listener {
            tx,
            state: Arc::new(Mutex::new(Snapshot::default())),
            version: Arc::new(AtomicU64::new(1)),
            stop: Arc::new(AtomicBool::new(false)),
        };
        let mut seen = 0;
        assert!(listener.snapshot_if_changed(&mut seen).is_some());
        assert!(listener.snapshot_if_changed(&mut seen).is_none());
    }
    #[test]
    fn revoked_and_unknown_permissions_never_become_empty_allowed_history() {
        assert_eq!(
            access(UserNotificationListenerAccessStatus::Denied),
            Access::Denied
        );
        assert_eq!(
            access(UserNotificationListenerAccessStatus(99)),
            Access::Unspecified
        );
        assert_ne!(Snapshot::default().access, Access::Allowed);
    }
    #[test]
    fn external_text_is_bounded_without_cutting_unicode() {
        assert_eq!(bounded("аб\0в\nг", 4), "абв\n");
    }
}
