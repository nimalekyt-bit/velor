use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR, SetMonitorBrightness,
};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};

fn with_primary_monitor<T>(f: impl FnOnce(&PHYSICAL_MONITOR) -> Option<T>) -> Option<T> {
    // SAFETY: Standard DDC/CI physical monitor enumeration and cleanup.
    unsafe {
        let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut count = 0_u32;
        if GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count).is_err() || count == 0 {
            return None;
        }
        let mut monitors = vec![PHYSICAL_MONITOR::default(); count as usize];
        if GetPhysicalMonitorsFromHMONITOR(hmon, &mut monitors).is_err() {
            return None;
        }
        let res = monitors.first().and_then(f);
        let _ = DestroyPhysicalMonitors(&monitors);
        res
    }
}

#[must_use]
pub fn read_primary_brightness() -> Option<f32> {
    with_primary_monitor(|pm| {
        let (mut min_b, mut cur_b, mut max_b) = (0_u32, 0_u32, 0_u32);
        // SAFETY: Valid physical monitor handle scoped by with_primary_monitor.
        let ok = unsafe {
            GetMonitorBrightness(pm.hPhysicalMonitor, &mut min_b, &mut cur_b, &mut max_b) != 0
        };
        if !ok || max_b <= min_b {
            return None;
        }
        Some(((cur_b.saturating_sub(min_b)) as f32 / (max_b - min_b) as f32).clamp(0.0, 1.0))
    })
}

pub fn set_primary_brightness(ratio: f32) -> Option<f32> {
    let clamped = ratio.clamp(0.0, 1.0);
    with_primary_monitor(|pm| {
        let (mut min_b, mut cur_b, mut max_b) = (0_u32, 0_u32, 0_u32);
        // SAFETY: Valid physical monitor handle scoped by with_primary_monitor.
        unsafe {
            if GetMonitorBrightness(pm.hPhysicalMonitor, &mut min_b, &mut cur_b, &mut max_b) == 0
                || max_b <= min_b
            {
                return None;
            }
            let target = min_b + ((max_b - min_b) as f32 * clamped).round() as u32;
            if SetMonitorBrightness(pm.hPhysicalMonitor, target) == 0 {
                return None;
            }
        }
        Some(clamped)
    })
}
