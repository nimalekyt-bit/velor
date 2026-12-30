use windows::Networking::Connectivity::NetworkInformation;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WiFi::{
    WlanCloseHandle, WlanEnumInterfaces, WlanFreeMemory, WlanOpenHandle,
    wlan_interface_state_connected,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionKind {
    Ethernet,
    Wifi,
    Other,
    Offline,
}

/// Auto-detects the active internet interface (Ethernet vs Wi-Fi vs other vs offline)
/// using Windows `NetworkInformation::GetInternetConnectionProfile`.
#[must_use]
pub fn active_connection_kind() -> Option<ConnectionKind> {
    if let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() {
        if let Ok(adapter) = profile.NetworkAdapter()
            && let Ok(iana) = adapter.IanaInterfaceType()
        {
            return Some(match iana {
                6 | 26 | 62 | 69 | 117 => ConnectionKind::Ethernet,
                71 => ConnectionKind::Wifi,
                _ => ConnectionKind::Other,
            });
        }
        return Some(ConnectionKind::Other);
    }
    match wifi_connected() {
        Some(true) => Some(ConnectionKind::Wifi),
        Some(false) => Some(ConnectionKind::Offline),
        None => None,
    }
}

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
