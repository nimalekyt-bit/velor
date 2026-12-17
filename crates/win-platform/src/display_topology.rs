use core_types::{MonitorId, MonitorInfo, PhysicalRect};
use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW,
    HDC, HMONITOR, MONITORINFOEXW,
};
use windows::core::PCWSTR;

#[must_use]
pub fn enumerate_monitors() -> Vec<MonitorInfo> {
    let mut list: Vec<MonitorInfo> = Vec::new();
    let ptr = (&raw mut list).cast::<std::ffi::c_void>();
    // SAFETY: EnumDisplayMonitors invokes callback synchronously with valid LPARAM pointer to `list`.
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(monitor_enum_proc), LPARAM(ptr as isize));
    }
    list
}

unsafe extern "system" fn monitor_enum_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = unsafe { &mut *(lparam.0 as *mut Vec<MonitorInfo>) };
    let mut mi = MONITORINFOEXW::default();
    mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    let ok = unsafe { GetMonitorInfoW(hmon, (&raw mut mi).cast()).as_bool() };
    if !ok {
        return BOOL(1);
    }

    let device_len = mi
        .szDevice
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(mi.szDevice.len());
    let device_name = String::from_utf16_lossy(&mi.szDevice[..device_len]);

    let mut devmode = DEVMODEW {
        dmSize: std::mem::size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    let refresh_hz = unsafe {
        if EnumDisplaySettingsW(
            PCWSTR(mi.szDevice.as_ptr()),
            ENUM_CURRENT_SETTINGS,
            &mut devmode,
        )
        .as_bool()
            && devmode.dmDisplayFrequency > 1
        {
            devmode.dmDisplayFrequency
        } else {
            60
        }
    };

    let dpi = query_monitor_dpi(hmon);
    list.push(MonitorInfo {
        id: MonitorId(hmon.0 as usize as u64),
        device_name,
        bounds: PhysicalRect {
            left: mi.monitorInfo.rcMonitor.left,
            top: mi.monitorInfo.rcMonitor.top,
            right: mi.monitorInfo.rcMonitor.right,
            bottom: mi.monitorInfo.rcMonitor.bottom,
        },
        work_area: PhysicalRect {
            left: mi.monitorInfo.rcWork.left,
            top: mi.monitorInfo.rcWork.top,
            right: mi.monitorInfo.rcWork.right,
            bottom: mi.monitorInfo.rcWork.bottom,
        },
        dpi,
        refresh_hz,
        is_primary: (mi.monitorInfo.dwFlags & 1) != 0,
        is_hdr: false,
        is_oled_hint: false,
    });
    BOOL(1)
}

fn query_monitor_dpi(hmon: HMONITOR) -> u32 {
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    let mut dpi_x = 96_u32;
    let mut dpi_y = 96_u32;
    // SAFETY: Standard per-monitor DPI query for an enumerated HMONITOR.
    unsafe {
        if GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y).is_ok() && dpi_x > 0 {
            return dpi_x;
        }
    }
    96
}
