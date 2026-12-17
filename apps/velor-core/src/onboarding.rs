use config::VelorConfig;

#[must_use]
pub fn should_show_onboarding(cfg: &VelorConfig) -> bool {
    !cfg.onboarding_completed
}
