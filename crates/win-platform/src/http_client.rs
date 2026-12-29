use std::ffi::c_void;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts,
};
use windows::core::{HSTRING, PCWSTR};

struct WinHttpHandle(*mut c_void);

impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: Valid WinHTTP handle owned by this wrapper.
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

pub fn parse_https_url(url: &str) -> Result<(String, u16, String), String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "only https:// URLs are supported".to_owned())?;
    let (authority, path_part) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match authority.rfind(':') {
        Some(idx) => {
            let p = authority[idx + 1..]
                .parse::<u16>()
                .map_err(|_| "invalid HTTPS port".to_owned())?;
            (&authority[..idx], p)
        }
        None => (authority, 443_u16),
    };
    if host.is_empty() {
        return Err("empty host in HTTPS URL".to_owned());
    }
    Ok((host.to_owned(), port, path_part.to_owned()))
}

fn open_https_request(
    url: &str,
    user_agent: &str,
) -> Result<(WinHttpHandle, WinHttpHandle, WinHttpHandle), String> {
    let (host, port, path) = parse_https_url(url)?;
    let ua_w = HSTRING::from(user_agent);
    let host_w = HSTRING::from(host);
    let path_w = HSTRING::from(path);
    let verb_w = HSTRING::from("GET");

    // SAFETY: Standard WinHTTP synchronous HTTPS GET setup with RAII handle cleanup.
    unsafe {
        let session = WinHttpOpen(
            PCWSTR(ua_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".to_owned());
        }
        let session = WinHttpHandle(session);
        let _ = WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 10_000);

        let connect = WinHttpConnect(session.0, PCWSTR(host_w.as_ptr()), port, 0);
        if connect.is_null() {
            return Err("WinHttpConnect failed".to_owned());
        }
        let connect = WinHttpHandle(connect);

        let request = WinHttpOpenRequest(
            connect.0,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            return Err("WinHttpOpenRequest failed".to_owned());
        }
        let request = WinHttpHandle(request);

        WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(|e| e.to_string())?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(|e| e.to_string())?;

        let mut status = 0_u32;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut status_len,
            std::ptr::null_mut(),
        )
        .map_err(|e| e.to_string())?;

        if !(200..=299).contains(&status) {
            return Err(format!("HTTP {status}"));
        }
        Ok((session, connect, request))
    }
}

pub fn https_get_text(url: &str, user_agent: &str) -> Result<String, String> {
    let (_session, _connect, request) = open_https_request(url, user_agent)?;
    let mut out = Vec::new();
    let mut buf = [0_u8; 8192];
    loop {
        let mut read = 0_u32;
        // SAFETY: Reading response bytes into stack buffer for valid WinHTTP request handle.
        unsafe {
            WinHttpReadData(
                request.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut read,
            )
            .map_err(|e| e.to_string())?;
        }
        if read == 0 {
            break;
        }
        out.extend_from_slice(&buf[..read as usize]);
        if out.len() > 2 * 1024 * 1024 {
            return Err("HTTPS response exceeded 2 MB safety limit".to_owned());
        }
    }
    String::from_utf8(out).map_err(|e| e.to_string())
}

pub fn https_download_file(url: &str, user_agent: &str, dest: &Path) -> Result<u64, String> {
    download_with_progress(url, user_agent, dest, |_| {})
}

fn percent(received: u64, length: u32) -> Option<u8> {
    (length != 0 && received <= u64::from(length))
        .then(|| (received * 100 / u64::from(length)) as u8)
}

pub fn download_with_progress(
    url: &str,
    user_agent: &str,
    dest: &Path,
    mut report: impl FnMut(u8),
) -> Result<u64, String> {
    let (_session, _connect, request) = open_https_request(url, user_agent)?;
    let mut length = 0_u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: numeric response header copied to a correctly sized DWORD.
    let known = unsafe {
        WinHttpQueryHeaders(
            request.0,
            windows::Win32::Networking::WinHttp::WINHTTP_QUERY_CONTENT_LENGTH
                | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut length).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
    }
    .is_ok();
    let mut last = None;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut file = File::create(dest).map_err(|e| e.to_string())?;
    let mut total = 0_u64;
    let mut buf = [0_u8; 16 * 1024];
    loop {
        let mut read = 0_u32;
        // SAFETY: Reading response bytes into stack buffer for valid WinHTTP request handle.
        unsafe {
            WinHttpReadData(
                request.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut read,
            )
            .map_err(|e| e.to_string())?;
        }
        if read == 0 {
            break;
        }
        file.write_all(&buf[..read as usize])
            .map_err(|e| e.to_string())?;
        total += u64::from(read);
        if known
            && let Some(n) = percent(total, length)
            && last.replace(n) != Some(n)
        {
            report(n);
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_requires_a_plausible_total_and_never_wraps() {
        assert_eq!(percent(0, 0), None);
        assert_eq!(percent(9, 8), None);
        assert_eq!(percent(1, 3), Some(33));
        assert_eq!(percent(u64::from(u32::MAX), u32::MAX), Some(100));
    }

    #[test]
    fn parses_https_urls_and_rejects_http() {
        let (host, port, path) =
            parse_https_url("https://api.github.com/repos/velor-shell/velor/releases/latest")
                .expect("valid https");
        assert_eq!(host, "api.github.com");
        assert_eq!(port, 443);
        assert_eq!(path, "/repos/velor-shell/velor/releases/latest");
        assert!(parse_https_url("http://example.com/a").is_err());
        let (h2, p2, path2) = parse_https_url("https://example.com:8443/x").expect("port");
        assert_eq!(
            (h2.as_str(), p2, path2.as_str()),
            ("example.com", 8443, "/x")
        );
    }
}
