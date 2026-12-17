use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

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
