//! Explorer registry notifications provide a version-tolerant, read-only fallback.
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects};
use windows::core::{PCWSTR, w};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub current: Option<usize>,
    pub count: Option<usize>,
}
static STATUS: Mutex<Status> = Mutex::new(Status {
    current: None,
    count: None,
});
pub fn snapshot() -> Status {
    STATUS.lock().map(|s| *s).unwrap_or_default()
}
fn decode(ids: &[u8], current: &[u8]) -> Status {
    if ids.is_empty() || !ids.len().is_multiple_of(16) || ids.len() > 16 * 256 {
        return Status::default();
    }
    Status {
        count: Some(ids.len() / 16),
        current: if current.len() == 16 {
            ids.as_chunks::<16>()
                .0
                .iter()
                .position(|id| id == current)
                .map(|i| i + 1)
        } else {
            None
        },
    }
}
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}
fn binary(key: HKEY, name: PCWSTR) -> Vec<u8> {
    let mut bytes = vec![0u8; 4096];
    let mut size = bytes.len() as u32;
    if unsafe {
        RegGetValueW(
            key,
            None,
            name,
            RRF_RT_REG_BINARY,
            None,
            Some(bytes.as_mut_ptr().cast()),
            Some(&mut size),
        )
    }
    .is_err()
    {
        return vec![];
    }
    bytes.truncate(size as usize);
    bytes
}
fn publish(key: HKEY) {
    let value = decode(
        &binary(key, w!("VirtualDesktopIDs")),
        &binary(key, w!("CurrentVirtualDesktop")),
    );
    if let Ok(mut status) = STATUS.lock()
        && *status != value
    {
        *status = value;
        crate::wake::signal();
    }
}
fn event() -> Option<OwnedHandle> {
    let raw = unsafe { CreateEventW(None, false, false, None) }.ok()?;
    Some(unsafe { OwnedHandle::from_raw_handle(raw.0) })
}
fn handle(e: &OwnedHandle) -> HANDLE {
    HANDLE(e.as_raw_handle())
}
pub struct Watch {
    stop: Arc<OwnedHandle>,
    worker: Option<JoinHandle<()>>,
}
impl Watch {
    pub fn subscribe() -> Option<Self> {
        let stop = Arc::new(event()?);
        let done = stop.clone();
        let worker=std::thread::Builder::new().name("velor-desktops".into()).spawn(move || {
            let mut raw=HKEY::default();
            if unsafe {RegOpenKeyExW(HKEY_CURRENT_USER,w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops"),0,KEY_READ,&mut raw)}.is_err(){return;}
            let key=Key(raw);let Some(changed)=event() else {return;};
            loop {
                if unsafe {RegNotifyChangeKeyValue(key.0,true,REG_NOTIFY_CHANGE_LAST_SET|REG_NOTIFY_CHANGE_NAME,handle(&changed),true)}.is_err(){break;}
                publish(key.0);
                if unsafe {WaitForMultipleObjects(&[handle(&done),handle(&changed)],false,INFINITE)}.0!=WAIT_OBJECT_0.0+1 {break;}
            }
        }).ok()?;
        Some(Self {
            stop,
            worker: Some(worker),
        })
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = SetEvent(handle(&self.stop));
        }
        if let Some(t) = self.worker.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_current_never_becomes_a_fabricated_first_desktop() {
        let ids = [vec![1; 16], vec![2; 16]].concat();
        assert_eq!(
            decode(&ids, &[2; 16]),
            Status {
                count: Some(2),
                current: Some(2)
            }
        );
        assert_eq!(decode(&ids, &[3; 16]).current, None);
        assert_eq!(decode(&[1; 17], &[1; 16]), Status::default());
        assert_eq!(decode(&[], &[]), Status::default());
    }
}
