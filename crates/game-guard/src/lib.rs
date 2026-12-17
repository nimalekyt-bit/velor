pub mod detector;
pub mod per_monitor;
pub mod rules;

pub use detector::{FullscreenSignal, detect_fullscreen_signal};
pub use per_monitor::GameGuardMonitorState;
pub use rules::{GameRuleDecision, ProcessRules};
