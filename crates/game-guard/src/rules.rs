#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameRuleDecision {
    Auto,
    ForcePause,
    ForceIgnore,
}

#[derive(Debug, Clone, Default)]
pub struct ProcessRules {
    pub force_pause: Vec<String>,
    pub force_ignore: Vec<String>,
}

impl ProcessRules {
    #[must_use]
    pub fn evaluate(&self, exe_name: &str) -> GameRuleDecision {
        let lower = exe_name.to_lowercase();
        if self.force_ignore.iter().any(|p| p.to_lowercase() == lower) {
            GameRuleDecision::ForceIgnore
        } else if self.force_pause.iter().any(|p| p.to_lowercase() == lower) {
            GameRuleDecision::ForcePause
        } else {
            GameRuleDecision::Auto
        }
    }
}
