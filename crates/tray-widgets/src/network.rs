use windows::Win32::Networking::NetworkListManager::{
    INetworkListManager, NLM_CONNECTIVITY_IPV4_INTERNET, NLM_CONNECTIVITY_IPV6_INTERNET,
    NetworkListManager,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkSnapshot {
    pub connected: bool,
    pub adapter_name: String,
}

#[must_use]
pub fn read_network_status() -> NetworkSnapshot {
    // SAFETY: Querying Windows INetworkListManager internet connectivity flags via COM.
    let connected = unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        CoCreateInstance::<_, INetworkListManager>(&NetworkListManager, None, CLSCTX_ALL)
            .ok()
            .and_then(|mgr| mgr.GetConnectivity().ok())
            .is_some_and(|flags| {
                let mask = NLM_CONNECTIVITY_IPV4_INTERNET.0 | NLM_CONNECTIVITY_IPV6_INTERNET.0;
                (flags.0 & mask) != 0
            })
    };
    NetworkSnapshot {
        connected,
        adapter_name: if connected {
            "Internet".to_owned()
        } else {
            "Offline".to_owned()
        },
    }
}
