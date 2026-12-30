mod bluetooth;
mod connectivity;
pub use connectivity::Connectivity;
mod proxy;
mod wifi;
pub use bluetooth::{Accessory, bluetooth_batteries};
pub use proxy::{ManualProxy, manual_proxy, set_manual_proxy};
pub use wifi::{ConnectionKind, active_connection_kind, wifi_connected};

use windows::Win32::Networking::NetworkListManager::{
    INetworkListManager, NLM_CONNECTIVITY_IPV4_INTERNET, NLM_CONNECTIVITY_IPV6_INTERNET,
    NetworkListManager,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkSnapshot {
    pub connected: bool,
    pub adapter_name: String,
}

#[must_use]
pub fn read_network_status() -> NetworkSnapshot {
    let connected = query_connected().unwrap_or(false);
    NetworkSnapshot {
        connected,
        adapter_name: if connected {
            "Internet".to_owned()
        } else {
            "Offline".to_owned()
        },
    }
}

fn query_connected() -> Option<bool> {
    // SAFETY: Querying Windows INetworkListManager internet connectivity flags via COM.
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let up = CoCreateInstance::<_, INetworkListManager>(&NetworkListManager, None, CLSCTX_ALL)
            .ok()
            .and_then(|mgr| mgr.GetConnectivity().ok())
            .map(|flags| {
                let mask = NLM_CONNECTIVITY_IPV4_INTERNET.0 | NLM_CONNECTIVITY_IPV6_INTERNET.0;
                (flags.0 & mask) != 0
            });
        if initialized {
            CoUninitialize();
        }
        up
    }
}
