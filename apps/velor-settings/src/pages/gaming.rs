use config::GameGuardConfig;

#[must_use]
pub fn is_game_guard_enabled(cfg: &GameGuardConfig) -> bool {
    cfg.enabled
}
