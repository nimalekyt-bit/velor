use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
pub mod state_watch;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerState {
    pub on_battery: bool,
    pub battery_percent: Option<u8>,
}

#[must_use]
pub fn query_power_state() -> PowerState {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: Standard Win32 query filling SYSTEM_POWER_STATUS.
    let ok = unsafe { GetSystemPowerStatus(&mut status).is_ok() };
    if !ok {
        return PowerState {
            on_battery: false,
            battery_percent: None,
        };
    }

    let on_battery = status.ACLineStatus == 0;
    let battery_percent = if status.BatteryLifePercent <= 100 {
        Some(status.BatteryLifePercent)
    } else {
        None
    };

    PowerState {
        on_battery,
        battery_percent,
    }
}

use std::sync::atomic::{AtomicU8, Ordering};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Power::{
    DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, HPOWERNOTIFY, POWERBROADCAST_SETTING,
    PowerSettingRegisterNotification, PowerSettingUnregisterNotification,
};
use windows::Win32::System::SystemServices::GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS;
use windows::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, PBT_POWERSETTINGCHANGE};

static LEVEL: AtomicU8 = AtomicU8::new(u8::MAX);

/// The system publishes a DWORD on supported built-in displays. Never issue
/// periodic DDC/CI queries to external monitors. UI changes use this same feed.
pub fn publish_brightness(percent: u8) {
    // A user action can be the first report on DDC displays.
    EXPLICIT.store(true, Ordering::Release);
    publish_level(percent)
}
static EXPLICIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn brightness_was_adjusted() -> bool {
    EXPLICIT.load(Ordering::Acquire)
}
fn publish_level(percent: u8) {
    if percent <= 100 && LEVEL.swap(percent, Ordering::AcqRel) != percent {
        crate::wake::signal();
    }
}
pub fn brightness_percent() -> Option<u8> {
    let value = LEVEL.load(Ordering::Acquire);
    (value <= 100).then_some(value)
}
unsafe extern "system" fn brightness_changed(
    _: *const std::ffi::c_void,
    event: u32,
    raw: *const std::ffi::c_void,
) -> u32 {
    if event == PBT_POWERSETTINGCHANGE && !raw.is_null() {
        // SAFETY: PowrProf supplies POWERBROADCAST_SETTING for the lifetime of
        // this callback. Validate GUID and byte count before reading the DWORD.
        let setting = unsafe { &*raw.cast::<POWERBROADCAST_SETTING>() };
        if setting.PowerSetting == GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS && setting.DataLength == 4
        {
            let ptr = raw
                .cast::<u8>()
                .wrapping_add(std::mem::offset_of!(POWERBROADCAST_SETTING, Data));
            let value = unsafe { ptr.cast::<u32>().read_unaligned() };
            if value <= 100 {
                publish_level(value as u8);
            }
        }
    }
    0
}

pub struct BrightnessWatch {
    registration: HPOWERNOTIFY,
    _recipient: Box<DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS>,
}
impl BrightnessWatch {
    pub fn subscribe() -> Option<Self> {
        let mut recipient = Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
            Callback: Some(brightness_changed),
            ..Default::default()
        });
        let mut handle = std::ptr::null_mut();
        // SAFETY: the boxed descriptor remains stable until unregistering.
        // Callback uses static atomics only, never a pointer to the caller.
        unsafe {
            PowerSettingRegisterNotification(
                &GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS,
                DEVICE_NOTIFY_CALLBACK,
                HANDLE((&raw mut *recipient).cast()),
                &mut handle,
            )
            .ok()
            .ok()?;
        }
        Some(Self {
            registration: HPOWERNOTIFY(handle as isize),
            _recipient: recipient,
        })
    }
}
impl Drop for BrightnessWatch {
    fn drop(&mut self) {
        // SAFETY: unique registration from subscribe.
        unsafe {
            let _ = PowerSettingUnregisterNotification(self.registration);
        }
    }
}
