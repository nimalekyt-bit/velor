//! WinINet's per-user LAN settings. Leave automatic scripts, server names,
//! bypass lists, VPN-specific settings and machine-wide WinHTTP settings alone.
use windows::Win32::Foundation::{GlobalFree, HGLOBAL};
use windows::Win32::Networking::WinInet::{
    INTERNET_OPTION_PER_CONNECTION_OPTION, INTERNET_OPTION_REFRESH,
    INTERNET_OPTION_SETTINGS_CHANGED, INTERNET_PER_CONN_FLAGS, INTERNET_PER_CONN_OPTION_LISTW,
    INTERNET_PER_CONN_OPTIONW, INTERNET_PER_CONN_PROXY_SERVER, InternetQueryOptionW,
    InternetSetOptionW, PROXY_TYPE_DIRECT, PROXY_TYPE_PROXY,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ManualProxy {
    pub enabled: bool,
    pub configured: bool,
}

fn options(items: &mut [INTERNET_PER_CONN_OPTIONW]) -> INTERNET_PER_CONN_OPTION_LISTW {
    INTERNET_PER_CONN_OPTION_LISTW {
        dwSize: size_of::<INTERNET_PER_CONN_OPTION_LISTW>() as u32,
        dwOptionCount: items.len() as u32,
        pOptions: items.as_mut_ptr(),
        ..Default::default()
    }
}

fn query() -> Option<(ManualProxy, u32)> {
    let mut items = [INTERNET_PER_CONN_OPTIONW::default(); 2];
    items[0].dwOption = INTERNET_PER_CONN_FLAGS;
    items[1].dwOption = INTERNET_PER_CONN_PROXY_SERVER;
    let mut list = options(&mut items);
    let mut size = list.dwSize;
    // SAFETY: the list references live items. Read only the union branches
    // corresponding to their tags. WinINet allocates returned strings with GlobalAlloc.
    unsafe {
        let ok = InternetQueryOptionW(
            None,
            INTERNET_OPTION_PER_CONNECTION_OPTION,
            Some((&raw mut list).cast()),
            &mut size,
        );
        let server = items[1].Value.pszValue;
        let mut configured = false;
        if !server.is_null() {
            configured = ok.is_ok() && server.to_string().is_ok_and(|s| !s.trim().is_empty());
            let _ = GlobalFree(HGLOBAL(server.0.cast()));
        }
        ok.ok()?;
        let flags = items[0].Value.dwValue;
        Some((
            ManualProxy {
                enabled: flags & PROXY_TYPE_PROXY != 0,
                configured,
            },
            flags,
        ))
    }
}

#[must_use]
pub fn manual_proxy() -> Option<ManualProxy> {
    query().map(|(state, _)| state)
}

fn flags_for(flags: u32, configured: bool, enable: bool) -> Option<u32> {
    if !configured {
        return None;
    }
    if enable {
        Some(flags | PROXY_TYPE_PROXY)
    } else {
        let other = flags & !PROXY_TYPE_PROXY;
        Some(if other == 0 { PROXY_TYPE_DIRECT } else { other })
    }
}

#[must_use]
pub fn set_manual_proxy(enabled: bool) -> bool {
    let Some((state, flags)) = query() else {
        return false;
    };
    let Some(next) = flags_for(flags, state.configured, enabled) else {
        return false;
    };
    if next == flags {
        return true;
    }
    let mut flag = INTERNET_PER_CONN_OPTIONW {
        dwOption: INTERNET_PER_CONN_FLAGS,
        ..Default::default()
    };
    flag.Value.dwValue = next;
    let list = options(std::slice::from_mut(&mut flag));
    // SAFETY: the list contains a single flags value and no connection name (LAN).
    unsafe {
        if InternetSetOptionW(
            None,
            INTERNET_OPTION_PER_CONNECTION_OPTION,
            Some((&raw const list).cast()),
            list.dwSize,
        )
        .is_err()
        {
            return false;
        }
        let _ = InternetSetOptionW(None, INTERNET_OPTION_SETTINGS_CHANGED, None, 0);
        let _ = InternetSetOptionW(None, INTERNET_OPTION_REFRESH, None, 0);
    }
    manual_proxy().is_some_and(|v| v.enabled == enabled)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn never_creates_a_server_or_overwrites_automatic_settings() {
        let automatic = 4 | 8;
        assert_eq!(flags_for(1, false, true), None);
        assert_eq!(flags_for(automatic, true, true), Some(automatic | 2));
        assert_eq!(flags_for(automatic | 2, true, false), Some(automatic));
        assert_eq!(flags_for(2, true, false), Some(PROXY_TYPE_DIRECT));
    }
}
