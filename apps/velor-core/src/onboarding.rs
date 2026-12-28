use config::VelorConfig;

#[must_use]
pub fn should_show_onboarding(cfg: &VelorConfig) -> bool {
    !cfg.onboarding_completed
}

use crate::frame_render::RenderContext;
use crate::onboarding_window::OnboardingWindow;
use crate::state::VelorAppState;

#[derive(Debug, PartialEq, Eq)]
enum Page {
    Setup,
    Updated,
    None,
}
fn page(done: bool, seen: Option<&str>, version: &str) -> Page {
    if !done {
        Page::Setup
    } else if seen.map(str::trim) == Some(version) {
        Page::None
    } else {
        Page::Updated
    }
}
pub fn welcome(
    mon: &core_types::MonitorInfo,
    guard: &mut VelorAppState,
    rctx: &RenderContext,
) -> Option<OnboardingWindow> {
    let marker = config::VelorPaths::discover()
        .config_dir
        .join("welcome-version.txt");
    let version = env!("CARGO_PKG_VERSION");
    let seen = std::fs::read_to_string(&marker).ok();
    let window = match page(guard.config.onboarding_completed, seen.as_deref(), version) {
        Page::None => return None,
        Page::Setup => OnboardingWindow::open(mon, guard, rctx),
        Page::Updated => OnboardingWindow::open_update(mon, guard, rctx),
    };
    match window {
        Ok(w) => {
            if let Err(e) = std::fs::write(marker, version) {
                tracing::warn!(%e,"could not save welcome version");
            }
            Some(w)
        }
        Err(e) => {
            tracing::warn!(%e,"welcome unavailable");
            None
        }
    }
}
#[test]
fn returning_users_see_changes_once_and_keep_their_profile() {
    assert_eq!(page(false, None, "0.11.0"), Page::Setup);
    assert_eq!(page(true, None, "0.11.0"), Page::Updated);
    assert_eq!(page(true, Some("0.1.2"), "0.11.0"), Page::Updated);
    assert_eq!(page(true, Some("0.11.0\n"), "0.11.0"), Page::None);
}
