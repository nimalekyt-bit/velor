use config::UpdateChannel;
use i18n::I18nService;
use render_engine::OverlayDrawCmd;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU8, Ordering},
};

use crate::settings_controls::{
    CONTENT_X, ControlAction, ControlRegion, ThemePalette, push_half_action_button,
};

const RELEASES_API_URL: &str = "https://api.github.com/repos/nimalekyt-bit/velor/releases/latest";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckState {
    Idle,
    Checking,
    UpToDate,
    Available {
        version: String,
        url: String,
        installer: Option<(String, String)>,
    },
    Downloading,
    Launched,
    Failed(String),
}

#[derive(Clone)]
pub struct UpdateChecker {
    state: Arc<Mutex<UpdateCheckState>>,
    progress: Arc<AtomicU8>,
}

impl Default for UpdateChecker {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdateChecker {
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(UpdateCheckState::Idle)),
            progress: Arc::new(AtomicU8::new(u8::MAX)),
        }
    }

    #[must_use]
    pub fn state(&self) -> UpdateCheckState {
        self.state
            .lock()
            .map(|g| g.clone())
            .unwrap_or(UpdateCheckState::Idle)
    }

    #[must_use]
    pub fn is_launched(&self) -> bool {
        self.state() == UpdateCheckState::Launched
    }

    pub fn progress(&self) -> Option<u8> {
        let n = self.progress.load(Ordering::Acquire);
        (n <= 100).then_some(n)
    }

    pub fn trigger_install(&self, url: String, sha256: String) {
        {
            let Ok(mut guard) = self.state.lock() else {
                return;
            };
            if matches!(*guard, UpdateCheckState::Downloading) {
                return;
            }
            *guard = UpdateCheckState::Downloading;
        }
        let shared = Arc::clone(&self.state);
        let progress = Arc::clone(&self.progress);
        if std::thread::Builder::new()
            .name("velor-update-install".to_owned())
            .spawn(move || {
                let next = run_install(&url, &sha256, |n| {
                    progress.store(n, Ordering::Release);
                    win_platform::wake::signal();
                });
                progress.store(u8::MAX, Ordering::Release);
                if let Ok(mut guard) = shared.lock() {
                    *guard = next;
                }
                win_platform::wake::signal();
            })
            .is_err()
            && let Ok(mut g) = self.state.lock()
        {
            *g = UpdateCheckState::Failed("Cannot start download".into());
        }
    }

    pub fn trigger_check(&self, channel: UpdateChannel) {
        {
            let Ok(mut guard) = self.state.lock() else {
                return;
            };
            if matches!(
                *guard,
                UpdateCheckState::Checking | UpdateCheckState::Downloading
            ) {
                return;
            }
            *guard = UpdateCheckState::Checking;
        }
        let shared = Arc::clone(&self.state);
        let _ = std::thread::Builder::new()
            .name("velor-update-check".to_owned())
            .spawn(move || {
                let next = run_live_check(channel);
                if let Ok(mut guard) = shared.lock() {
                    *guard = next;
                }
            });
    }
}

fn run_install(url: &str, sha256: &str, progress: impl FnMut(u8)) -> UpdateCheckState {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let ua = format!("Velor-Updater/{}", env!("CARGO_PKG_VERSION"));
    let is_zip = url.to_ascii_lowercase().ends_with(".zip");
    let work_dir = std::env::temp_dir().join("velor-update");
    let _ = std::fs::create_dir_all(&work_dir);
    let dest = work_dir.join(if is_zip {
        "velor-update.zip"
    } else {
        "velor-setup.exe"
    });
    let _ = std::fs::remove_file(&dest);
    if let Err(err) = win_platform::http_client::download_with_progress(url, &ua, &dest, progress) {
        return UpdateCheckState::Failed(err);
    }
    match updater::manifest::compute_sha256_hex(&dest) {
        Ok(actual) if actual.eq_ignore_ascii_case(sha256) => {}
        _ => {
            let _ = std::fs::remove_file(&dest);
            return UpdateCheckState::Failed("checksum mismatch".to_owned());
        }
    }
    if is_zip
        && let Ok(exe) = std::env::current_exe()
        && let Some(install_dir) = exe.parent()
    {
        let staged = work_dir.join("staged");
        if let Err(err) = updater::extract_release_zip(&dest, &staged) {
            return UpdateCheckState::Failed(err);
        }
        let _ = std::fs::remove_file(&dest);
        let run_updater = work_dir.join("velor-updater-apply.exe");
        let src_updater = install_dir.join("velor-updater.exe");
        let copy_src = if src_updater.exists() {
            src_updater
        } else {
            staged.join("velor-updater.exe")
        };
        if let Err(err) = std::fs::copy(&copy_src, &run_updater) {
            return UpdateCheckState::Failed(err.to_string());
        }
        return match std::process::Command::new(&run_updater)
            .args(["apply-dir", "--target"])
            .arg(install_dir)
            .arg("--staged")
            .arg(&staged)
            .args(["--wait-ms", "450", "--relaunch", "--cleanup"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
        {
            Ok(_) => UpdateCheckState::Launched,
            Err(err) => UpdateCheckState::Failed(err.to_string()),
        };
    }
    match std::process::Command::new(&dest)
        .args([
            "/VERYSILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/CLOSEAPPLICATIONS",
            "/relaunch=1",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
    {
        Ok(_) => UpdateCheckState::Launched,
        Err(err) => UpdateCheckState::Failed(err.to_string()),
    }
}

fn install_dir_writable(dir: &std::path::Path) -> bool {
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

fn run_live_check(channel: UpdateChannel) -> UpdateCheckState {
    let ua = format!("Velor-Updater/{}", env!("CARGO_PKG_VERSION"));
    let json = match win_platform::http_client::https_get_text(RELEASES_API_URL, &ua) {
        Ok(body) => body,
        Err(err) => return UpdateCheckState::Failed(err),
    };
    match updater::github_release::parse_github_release(&json, env!("CARGO_PKG_VERSION"), channel) {
        Ok(updater::github_release::UpdateCheckResult::UpToDate { .. }) => {
            UpdateCheckState::UpToDate
        }
        Ok(updater::github_release::UpdateCheckResult::Available {
            version,
            html_url,
            zip_url,
            zip_sha256,
            installer_url,
            installer_sha256,
            ..
        }) => UpdateCheckState::Available {
            version,
            url: html_url,
            installer: if std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(install_dir_writable))
                .unwrap_or(false)
            {
                zip_url
                    .zip(zip_sha256)
                    .or_else(|| installer_url.zip(installer_sha256))
            } else {
                installer_url.zip(installer_sha256)
            },
        },
        Err(err) => UpdateCheckState::Failed(err),
    }
}

pub fn push_update_button(
    state: &UpdateCheckState,
    i18n: &I18nService,
    y: f32,
    p: ThemePalette<'_>,
    cmds: &mut Vec<OverlayDrawCmd>,
    hits: &mut Vec<ControlRegion>,
) {
    let (label, action) = match state {
        UpdateCheckState::Idle => (
            i18n.text("settings-check-updates"),
            ControlAction::CheckForUpdates,
        ),
        UpdateCheckState::Checking => {
            (i18n.text("update-checking"), ControlAction::CheckForUpdates)
        }
        UpdateCheckState::UpToDate => (
            i18n.text("update-up-to-date"),
            ControlAction::CheckForUpdates,
        ),
        UpdateCheckState::Available {
            version,
            url,
            installer,
        } => match installer {
            Some((exe, sha)) => (
                format!("{} v{version}", i18n.text("update-install")),
                ControlAction::InstallUpdate(exe.clone(), sha.clone()),
            ),
            None => (
                format!("{} v{version}", i18n.text("update-open-release")),
                ControlAction::OpenUpdateRelease(url.clone()),
            ),
        },
        UpdateCheckState::Downloading | UpdateCheckState::Launched => (
            i18n.text("update-downloading"),
            ControlAction::CheckForUpdates,
        ),
        UpdateCheckState::Failed(_) => (i18n.text("update-error"), ControlAction::CheckForUpdates),
    };
    push_half_action_button(label, CONTENT_X, y, 528.0, action, p, cmds, hits);
}
