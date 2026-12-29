use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WiFi::{
    WlanCloseHandle, WlanEnumInterfaces, WlanFreeMemory, WlanOpenHandle,
    wlan_interface_state_connected,
};

/// Adapter link state only. No SSID, location consent request, scan or internet probe.
#[must_use]
pub fn wifi_connected() -> Option<bool> {
    let mut handle = HANDLE::default();
    let mut version = 0;
    let mut list = std::ptr::null_mut();
    // SAFETY: WlanEnumInterfaces returns a counted flexible array. Release it
    // before closing the handle. Access denial and missing hardware stay unknown.
    unsafe {
        if WlanOpenHandle(2, None, &mut version, &mut handle) != 0 {
            return None;
        }
        let result = if WlanEnumInterfaces(handle, None, &mut list) == 0 && !list.is_null() {
            let count = (*list).dwNumberOfItems as usize;
            let items = std::slice::from_raw_parts(
                (&raw const (*list).InterfaceInfo)
                    .cast::<windows::Win32::NetworkManagement::WiFi::WLAN_INTERFACE_INFO>(),
                count,
            );
            let connected = items
                .iter()
                .any(|a| a.isState == wlan_interface_state_connected);
            WlanFreeMemory(list.cast());
            (count != 0).then_some(connected)
        } else {
            None
        };
        let _ = WlanCloseHandle(handle, None);
        result
    }
}
