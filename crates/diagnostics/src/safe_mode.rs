use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct CrashCounterState {
    rapid_crashes: u32,
    last_start_epoch_sec: u64,
    active_run: bool,
}

#[derive(Debug, Clone)]
pub struct SafeModeTracker {
    state_file: PathBuf,
    pub is_safe_mode: bool,
}

impl SafeModeTracker {
    #[must_use]
    pub fn evaluate_on_startup(data_dir: &Path, force_safe: bool) -> Self {
        let state_file = data_dir.join("crash_state.json");
        let now = now_epoch_sec();
        let mut state = read_state(&state_file);

        if state.active_run && now.saturating_sub(state.last_start_epoch_sec) <= 10 {
            state.rapid_crashes = state.rapid_crashes.saturating_add(1);
        } else if !state.active_run {
            state.rapid_crashes = 0;
        }

        let is_safe_mode = force_safe || state.rapid_crashes >= 2;
        state.last_start_epoch_sec = now;
        state.active_run = true;
        write_state(&state_file, &state);

        Self {
            state_file,
            is_safe_mode,
        }
    }

    pub fn mark_clean_shutdown(&self) {
        let state = CrashCounterState {
            rapid_crashes: 0,
            last_start_epoch_sec: now_epoch_sec(),
            active_run: false,
        };
        write_state(&self.state_file, &state);
    }

    pub fn confirm_stable_run(&self) {
        let mut state = read_state(&self.state_file);
        state.rapid_crashes = 0;
        write_state(&self.state_file, &state);
    }
}

fn read_state(path: &Path) -> CrashCounterState {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_state(path: &Path, state: &CrashCounterState) {
    if let Some(p) = path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    if let Ok(json) = serde_json::to_string_pretty(state) {
        let _ = std::fs::write(path, json);
    }
}

fn now_epoch_sec() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
