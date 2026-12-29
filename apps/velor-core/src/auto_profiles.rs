use config::{AutoProfileConfig, ThemeConfig};
use std::time::Instant;

use crate::ipc_handler::load_active_theme;
use crate::state::VelorAppState;

pub struct AutoProfileController {
    configuration: Option<AutoProfileConfig>,
    foreground: u64,
    next: Option<Instant>,
    last_rendered: Option<String>,
    preferred: String,
}
impl AutoProfileController {
    pub fn new() -> Self {
        Self {
            configuration: None,
            foreground: 0,
            next: None,
            last_rendered: None,
            preferred: String::new(),
        }
    }
    pub fn deadline(&self) -> Option<Instant> {
        self.next
    }
    pub fn tick(&mut self, guard: &mut VelorAppState, theme: &mut ThemeConfig) -> bool {
        let now = Instant::now();
        let cfg = &guard.config.auto_profiles;
        let revision = win_platform::win_event_hook::foreground_revision();
        let changed = self.configuration.as_ref() != Some(cfg);
        let enabled = cfg.day_night_enabled || !cfg.app_rules.is_empty();
        if !changed
            && self.preferred == guard.config.active_theme
            && self
                .last_rendered
                .as_deref()
                .is_none_or(|id| id == theme.id)
            && (!enabled
                || (self.next.is_none_or(|d| now < d)
                    && (cfg.app_rules.is_empty() || revision == self.foreground)))
        {
            return false;
        }
        self.configuration = Some(cfg.clone());
        self.preferred = guard.config.active_theme.clone();
        self.foreground = revision;
        let clock = tray_widgets::clock::read_local_clock();
        self.next = cfg
            .day_night_enabled
            .then(|| now + std::time::Duration::from_secs(60 - u64::from(clock.second)));
        let fg = (!cfg.app_rules.is_empty())
            .then(win_platform::window_tracker::foreground_process_name)
            .flatten();
        let desired = evaluate_desired_theme(cfg, clock.hour as u8, fg.as_deref())
            .unwrap_or_else(|| guard.config.active_theme.clone());
        let current = theme.id.as_str();
        if current == desired {
            guard.runtime_theme = (desired != guard.config.active_theme).then_some(desired.clone());
            self.last_rendered = Some(theme.id.clone());
            return false;
        }
        let mut runtime = guard.config.clone();
        runtime.active_theme = desired.clone();
        *theme = load_active_theme(&runtime, guard.safe_mode);
        guard.runtime_theme = (theme.id != guard.config.active_theme).then(|| theme.id.clone());
        self.last_rendered = Some(theme.id.clone());
        guard.backdrop_refresh_requested = true;
        true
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
        if let Some(rule) = cfg.app_rules.iter().find(|r| {
            !r.process_name.trim().is_empty() && lower.contains(&r.process_name.to_lowercase())
        }) {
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
    fn runtime_profiles_never_mutate_saved_user_theme_or_schedule_a_write() {
        let locale = i18n::I18nService::new("en", None);
        let mut cfg = config::VelorConfig {
            active_theme: "liquid_glass_light".into(),
            pins_imported: true,
            ..Default::default()
        };
        cfg.auto_profiles = AutoProfileConfig {
            day_night_enabled: true,
            day_start_hour: 0,
            night_start_hour: 0,
            night_theme: "liquid_glass_dark".into(),
            ..Default::default()
        };
        let mut g = VelorAppState::new(cfg, false, &locale);
        g.config_dirty = false;
        let saved = g.config.clone();
        let mut theme = load_active_theme(&g.config, false);
        let mut auto = AutoProfileController::new();
        assert!(auto.tick(&mut g, &mut theme));
        assert_eq!(theme.id, "liquid_glass_dark");
        assert_eq!(g.config, saved);
        assert!(!g.config_dirty);
        assert!(auto.deadline().is_some());
        assert!(!auto.tick(&mut g, &mut theme));
        g.config.auto_profiles.day_night_enabled = false;
        assert!(auto.tick(&mut g, &mut theme));
        assert_eq!(theme.id, "liquid_glass_light");
        assert_eq!(g.runtime_theme, None);
        assert!(!g.config_dirty);
        assert_eq!(auto.deadline(), None);
    }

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
