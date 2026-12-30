use std::path::{Path, PathBuf};
use updater::github_release::{GitHubRelease, UpdateCheckResult, parse_github_release};
use win_platform::http_client::{download_with_progress, https_get_text};

const AGENT: &str = concat!("Velor/", env!("CARGO_PKG_VERSION"));
const API: &str = "https://api.github.com/repos/nimalekyt-bit/velor/releases/latest";

pub struct Offer {
    pub version: String,
    pub in_app: bool,
    url: String,
    hash: String,
    name: String,
    install_dir: PathBuf,
}

pub enum ResultState {
    Current,
    Available(Offer),
    Applying(String),
    Opened,
}

fn install_dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".velor_write_probe_{}", std::process::id()));
    match std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn current_install_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
}

pub fn check() -> Result<ResultState, String> {
    let data = https_get_text(API, AGENT)?;
    let install_dir = current_install_dir().unwrap_or_else(|| PathBuf::from("."));
    let writable = install_dir_writable(&install_dir);
    offer(&data, env!("CARGO_PKG_VERSION"), writable, install_dir)
}

fn offer(
    data: &str,
    current: &str,
    writable: bool,
    install_dir: PathBuf,
) -> Result<ResultState, String> {
    let UpdateCheckResult::Available { version, .. } =
        parse_github_release(data, current, config::UpdateChannel::Stable)?
    else {
        return Ok(ResultState::Current);
    };
    let release: GitHubRelease = serde_json::from_str(data).map_err(|e| e.to_string())?;
    let zip_name = format!("velor-v{version}-windows-x64.zip");
    let setup_name = format!("velor-setup-v{version}-x64.exe");
    let find_verified = |name: &str| {
        let url =
            format!("https://github.com/nimalekyt-bit/velor/releases/download/v{version}/{name}");
        release
            .assets
            .iter()
            .find(|a| a.name == name && a.browser_download_url == url)
            .and_then(|a| a.digest.as_deref())
            .and_then(|d| d.strip_prefix("sha256:"))
            .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(|h| (name.to_owned(), url, h.to_owned()))
    };
    let (in_app, name, url, hash) = if writable {
        if let Some((n, u, h)) = find_verified(&zip_name) {
            (true, n, u, h)
        } else {
            return Err("missing digest".into());
        }
    } else if let Some((n, u, h)) = find_verified(&setup_name) {
        (false, n, u, h)
    } else {
        return Err("missing digest".into());
    };
    Ok(ResultState::Available(Offer {
        version,
        in_app,
        url,
        hash,
        name,
        install_dir,
    }))
}

pub fn fetch(info: Offer, mut on_progress: impl FnMut(u8)) -> Result<ResultState, String> {
    let dir = config::VelorPaths::discover().data_dir.join("updates");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join(&info.name);
    let tmp = dest.with_extension(format!("{}.part", std::process::id()));
    let endpoint = dir.parent().unwrap_or(&dir).join("ipc.endpoint");
    let bus = progress_sink(endpoint.clone());
    let mut last = u8::MAX;
    let transfer = download_with_progress(&info.url, AGENT, &tmp, |n| {
        if n != last {
            last = n;
            on_progress(n);
            if let Some(tx) = &bus {
                let _ = tx.try_send(n);
            }
        }
    });
    drop(bus);
    transfer?;
    let actual = updater::manifest::compute_sha256_hex(&tmp).map_err(|e| e.to_string())?;
    if !actual.eq_ignore_ascii_case(&info.hash) {
        let _ = std::fs::remove_file(&tmp);
        return Err("checksum mismatch".into());
    }
    std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    if info.in_app {
        launch_in_app_apply(&info.version, &dest, &dir, &info.install_dir, &endpoint)?;
        Ok(ResultState::Applying(info.version))
    } else {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new(&dest)
            .args([
                "/VERYSILENT",
                "/SUPPRESSMSGBOXES",
                "/NORESTART",
                "/CLOSEAPPLICATIONS",
                "/relaunch=1",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(ResultState::Opened)
    }
}

fn launch_in_app_apply(
    version: &str,
    zip_path: &Path,
    updates_dir: &Path,
    install_dir: &Path,
    endpoint: &Path,
) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let staged = updates_dir.join(format!("staged-{version}"));
    updater::extract_release_zip(zip_path, &staged)?;
    let _ = std::fs::remove_file(zip_path);
    let src_updater = install_dir.join("velor-updater.exe");
    let run_updater = updates_dir.join("velor-updater-apply.exe");
    if src_updater.exists() {
        std::fs::copy(&src_updater, &run_updater).map_err(|e| e.to_string())?;
    } else {
        let staged_updater = staged.join("velor-updater.exe");
        std::fs::copy(&staged_updater, &run_updater).map_err(|e| e.to_string())?;
    }
    let _ = ipc::client::send_command_via_file(endpoint, &ipc::IpcCommand::Shutdown);
    std::process::Command::new(&run_updater)
        .args(["apply-dir", "--target"])
        .arg(install_dir)
        .arg("--staged")
        .arg(&staged)
        .args(["--wait-ms", "450", "--relaunch", "--cleanup"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn progress_sink(endpoint: PathBuf) -> Option<std::sync::mpsc::SyncSender<u8>> {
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
        for writable in [true, false] {
            let name = if writable {
                "velor-v0.11.0-windows-x64.zip"
            } else {
                "velor-setup-v0.11.0-x64.exe"
            };
            let json = serde_json::json!({"tag_name":"v0.11.0","html_url":"https://github.com/nimalekyt-bit/velor/releases/tag/v0.11.0","assets":[{"name":name,"size":123,"browser_download_url":format!("https://github.com/nimalekyt-bit/velor/releases/download/v0.11.0/{name}"),"digest":format!("sha256:{}","a".repeat(64))}]}).to_string();
            assert!(matches!(
                offer(&json, "0.1.2", writable, PathBuf::from(".")),
                Ok(ResultState::Available(_))
            ));
            assert!(matches!(
                offer(&json, "0.11.0", writable, PathBuf::from(".")),
                Ok(ResultState::Current)
            ));
            assert!(offer(&json, "0.1.2", !writable, PathBuf::from(".")).is_err());
            assert!(
                offer(
                    &json.replace("sha256:", "bad:"),
                    "0.1.2",
                    writable,
                    PathBuf::from(".")
                )
                .is_err()
            );
        }
    }
}
