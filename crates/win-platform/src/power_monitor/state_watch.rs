use super::*;
use std::sync::atomic::{AtomicU64, Ordering};
use windows::Win32::System::SystemServices::{
    GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING,
};
static REVISION: AtomicU64 = AtomicU64::new(0);
pub fn revision() -> u64 {
    REVISION.load(Ordering::Acquire)
}
pub fn changed() {
    REVISION.fetch_add(1, Ordering::Release);
    crate::wake::signal();
}
unsafe extern "system" fn callback(
    _: *const std::ffi::c_void,
    event: u32,
    _: *const std::ffi::c_void,
) -> u32 {
    if event == PBT_POWERSETTINGCHANGE {
        changed();
    }
    0
}
struct Registration {
    handle: HPOWERNOTIFY,
    _recipient: Box<DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS>,
}
impl Drop for Registration {
    fn drop(&mut self) {
        unsafe {
            let _ = PowerSettingUnregisterNotification(self.handle);
        }
    }
}
pub struct Watch {
    registrations: Vec<Registration>,
}
impl Watch {
    pub fn subscribe() -> Option<Self> {
        let mut registrations = vec![];
        for guid in [GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING] {
            let mut recipient = Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
                Callback: Some(callback),
                Context: std::ptr::null_mut(),
            });
            let mut raw = std::ptr::null_mut();
            if unsafe {
                PowerSettingRegisterNotification(
                    &guid,
                    DEVICE_NOTIFY_CALLBACK,
                    HANDLE((&mut *recipient as *mut DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS).cast()),
                    &mut raw,
                )
            }
            .is_ok()
            {
                registrations.push(Registration {
                    handle: HPOWERNOTIFY(raw as isize),
                    _recipient: recipient,
                });
            }
        }
        (!registrations.is_empty()).then_some(Self { registrations })
    }
    pub fn complete(&self) -> bool {
        self.registrations.len() == 2
    }
}
