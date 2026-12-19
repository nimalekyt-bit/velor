use config::UpdateChannel;
use i18n::I18nService;
use render_engine::OverlayDrawCmd;
use std::sync::{Arc, Mutex};

use crate::settings_controls::{
    CONTENT_X, ControlAction, ControlRegion, ThemePalette, push_half_action_button,
};

const RELEASES_API_URL: &str = "https://api.github.com/repos/nimalekyt-bit/velor/releases/latest";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckState {
    Idle,
    Checking,
    UpToDate,
    Available { version: String, url: String },
    Failed(String),
}

#[derive(Clone)]
pub struct UpdateChecker {
    state: Arc<Mutex<UpdateCheckState>>,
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
        }
    }

    #[must_use]
    pub fn state(&self) -> UpdateCheckState {
        self.state
            .lock()
            .map(|g| g.clone())
            .unwrap_or(UpdateCheckState::Idle)
    }

    pub fn trigger_check(&self, channel: UpdateChannel) {
        {
            let Ok(mut guard) = self.state.lock() else {
                return;
            };
            if matches!(*guard, UpdateCheckState::Checking) {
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
            version, html_url, ..
        }) => UpdateCheckState::Available {
            version,
            url: html_url,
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
        UpdateCheckState::Available { version, url } => (
            format!("{} v{version}", i18n.text("update-open-release")),
            ControlAction::OpenUpdateRelease(url.clone()),
        ),
        UpdateCheckState::Failed(_) => (i18n.text("update-error"), ControlAction::CheckForUpdates),
    };
    push_half_action_button(label, CONTENT_X, y, 528.0, action, p, cmds, hits);
}
