use updater::github_release::{GitHubRelease, UpdateCheckResult, parse_github_release};
use win_platform::http_client::{download_with_progress, https_get_text};
const AGENT: &str = concat!("Velor/", env!("CARGO_PKG_VERSION"));
const API: &str = "https://api.github.com/repos/nimalekyt-bit/velor/releases/latest";
pub struct Offer {
    pub version: String,
    pub portable: bool,
    url: String,
    hash: String,
    name: String,
}
pub enum ResultState {
    Current,
    Available(Offer),
    Opened,
}

pub fn check() -> Result<ResultState, String> {
    let data = https_get_text(API, AGENT)?;
    offer(
        &data,
        env!("CARGO_PKG_VERSION"),
        config::VelorPaths::discover().is_portable,
    )
}
fn offer(data: &str, current: &str, portable: bool) -> Result<ResultState, String> {
    let UpdateCheckResult::Available { version, .. } =
        parse_github_release(data, current, config::UpdateChannel::Stable)?
    else {
        return Ok(ResultState::Current);
    };
    let release: GitHubRelease = serde_json::from_str(data).map_err(|e| e.to_string())?;
    let name = if portable {
        format!("velor-v{version}-windows-x64.zip")
    } else {
        format!("velor-setup-v{version}-x64.exe")
    };
    let url = format!("https://github.com/nimalekyt-bit/velor/releases/download/v{version}/{name}");
    let hash = release
        .assets
        .into_iter()
        .find(|a| a.name == name && a.browser_download_url == url)
        .and_then(|a| a.digest)
        .and_then(|d| d.strip_prefix("sha256:").map(str::to_owned))
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("missing digest")?;
    Ok(ResultState::Available(Offer {
        version,
        portable,
        url,
        hash,
        name,
    }))
}

pub fn fetch(info: Offer) -> Result<ResultState, String> {
    let dir = config::VelorPaths::discover().data_dir.join("updates");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join(info.name);
    let tmp = dest.with_extension(format!("{}.part", std::process::id()));
    // Reporting is display-only. Do not block a transfer on the UI or an absent IPC server.
    let bus = progress_sink(dir.parent().unwrap_or(&dir).join("ipc.endpoint"));
    let transfer = download_with_progress(&info.url, AGENT, &tmp, |n| {
        if let Some(tx) = &bus {
            let _ = tx.try_send(n);
        }
    });
    drop(bus);
    transfer?;
    let actual = updater::manifest::compute_sha256_hex(&tmp).map_err(|e| e.to_string())?;
    if !actual.eq_ignore_ascii_case(&info.hash) {
        let _ = std::fs::remove_file(tmp);
        return Err("checksum mismatch".into());
    }
    std::fs::rename(tmp, &dest).map_err(|e| e.to_string())?;
    if info.portable {
        if !win_platform::window_tracker::launch_path(&dest.to_string_lossy()) {
            return Err("open archive".into());
        }
    } else {
        std::process::Command::new(dest)
            .arg("/relaunch=1")
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(ResultState::Opened)
}

fn progress_sink(endpoint: std::path::PathBuf) -> Option<std::sync::mpsc::SyncSender<u8>> {
    use ipc::{IpcCommand, IpcResponse, protocol::ActivityEvent};
    let addr = std::fs::read_to_string(endpoint)
        .ok()?
        .trim()
        .parse::<std::net::SocketAddr>()
        .ok()?;
    if !addr.ip().is_loopback() {
        return None;
    }
    let (tx, rx) = std::sync::mpsc::sync_channel(2);
    std::thread::Builder::new()
        .name("velor-progress".into())
        .spawn(move || {
            let send = |n| {
                matches!(
                    ipc::client::send_command(
                        addr,
                        &IpcCommand::Activity(ActivityEvent::Download(n))
                    ),
                    Ok(IpcResponse::Ok)
                )
            };
            publish_progress(rx, std::time::Duration::from_secs(10), send);
        })
        .ok()?;
    Some(tx)
}

fn publish_progress(
    rx: std::sync::mpsc::Receiver<u8>,
    interval: std::time::Duration,
    mut send: impl FnMut(Option<u8>) -> bool,
) {
    use std::sync::mpsc::RecvTimeoutError;
    let Ok(mut n) = rx.recv() else {
        return;
    };
    while send(Some(n)) {
        match rx.recv_timeout(interval) {
            Ok(next) => n = next,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                let _ = send(None);
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_published_transfer_can_renew_and_clear_its_progress() {
        let (tx, rx) = std::sync::mpsc::channel::<u8>();
        drop(tx);
        publish_progress(rx, std::time::Duration::ZERO, |_| panic!("unowned stop"));
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(37).unwrap();
        let mut owner = Some(tx);
        let mut sent = vec![];
        publish_progress(rx, std::time::Duration::ZERO, |n| {
            sent.push(n);
            if sent.len() == 2 {
                owner.take();
            }
            true
        });
        assert_eq!(sent, [Some(37), Some(37), None]);
    }
    #[test]
    fn only_expected_package_with_complete_hash() {
        for portable in [true, false] {
            let name = if portable {
                "velor-v0.11.0-windows-x64.zip"
            } else {
                "velor-setup-v0.11.0-x64.exe"
            };
            let json=serde_json::json!({"tag_name":"v0.11.0","html_url":"https://github.com/nimalekyt-bit/velor/releases/tag/v0.11.0","assets":[{"name":name,"size":123,"browser_download_url":format!("https://github.com/nimalekyt-bit/velor/releases/download/v0.11.0/{name}"),"digest":format!("sha256:{}","a".repeat(64))}]}).to_string();
            assert!(matches!(
                offer(&json, "0.1.2", portable),
                Ok(ResultState::Available(_))
            ));
            assert!(matches!(
                offer(&json, "0.11.0", portable),
                Ok(ResultState::Current)
            ));
            assert!(offer(&json, "0.1.2", !portable).is_err());
            assert!(offer(&json.replace("sha256:", "bad:"), "0.1.2", portable).is_err());
        }
    }
}
