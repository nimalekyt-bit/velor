use config::{AutoProfileConfig, ThemeConfig};
use std::time::Instant;

use crate::ipc_handler::load_active_theme;
use crate::state::VelorAppState;

pub struct AutoProfileController {
    last_poll: Instant,
    last_applied: Option<String>,
}

impl AutoProfileController {
    pub fn new() -> Self {
        Self {
            last_poll: Instant::now(),
            last_applied: None,
        }
    }

    pub fn tick(&mut self, guard: &mut VelorAppState, theme: &mut ThemeConfig) -> bool {
        if self.last_poll.elapsed().as_millis() < 2000 {
            return false;
        }
        self.last_poll = Instant::now();
        let cfg = &guard.config.auto_profiles;
        if !cfg.day_night_enabled && cfg.app_rules.is_empty() {
            self.last_applied = None;
            return false;
        }
        let hour = tray_widgets::clock::read_local_clock().hour as u8;
        let fg = (!cfg.app_rules.is_empty())
            .then(win_platform::window_tracker::foreground_process_name)
            .flatten();
        let Some(target) = evaluate_desired_theme(cfg, hour, fg.as_deref()) else {
            return false;
        };
        if self.last_applied.as_deref() == Some(target.as_str()) {
            return false;
        }
        self.last_applied = Some(target.clone());
        if guard.config.active_theme != target {
            guard.config.active_theme = target;
            guard.config_dirty = true;
            *theme = load_active_theme(&guard.config, guard.safe_mode);
            guard.backdrop_refresh_requested = true;
            return true;
        }
        false
    }
}

#[must_use]
pub fn evaluate_desired_theme(
    cfg: &AutoProfileConfig,
    hour: u8,
    fg_process: Option<&str>,
) -> Option<String> {
    if let Some(proc_name) = fg_process {
        let lower = proc_name.to_lowercase();
        if let Some(rule) = cfg
            .app_rules
            .iter()
            .find(|r| lower.contains(&r.process_name.to_lowercase()))
        {
            return Some(rule.theme_id.clone());
        }
    }
    if cfg.day_night_enabled {
        let is_day = if cfg.day_start_hour <= cfg.night_start_hour {
            hour >= cfg.day_start_hour && hour < cfg.night_start_hour
        } else {
            hour >= cfg.day_start_hour || hour < cfg.night_start_hour
        };
        return Some(if is_day {
            cfg.day_theme.clone()
        } else {
            cfg.night_theme.clone()
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use config::AppThemeRule;

    #[test]
    fn evaluates_day_night_and_app_rule_priority() {
        let cfg = AutoProfileConfig {
            day_night_enabled: true,
            day_start_hour: 7,
            night_start_hour: 20,
            day_theme: "liquid_glass_light".to_owned(),
            night_theme: "liquid_glass_dark".to_owned(),
            app_rules: vec![AppThemeRule {
                process_name: "code.exe".to_owned(),
                theme_id: "oled_stealth".to_owned(),
            }],
        };
        assert_eq!(
            evaluate_desired_theme(&cfg, 12, None).as_deref(),
            Some("liquid_glass_light")
        );
        assert_eq!(
            evaluate_desired_theme(&cfg, 22, None).as_deref(),
            Some("liquid_glass_dark")
        );
        assert_eq!(
            evaluate_desired_theme(&cfg, 12, Some("Code.exe")).as_deref(),
            Some("oled_stealth")
        );
    }
}
