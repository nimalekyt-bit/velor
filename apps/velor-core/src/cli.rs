use clap::Parser;

#[derive(Debug, Clone, Parser)]
#[command(name = "velor", about = "Velor native taskbar & dock for Windows")]
pub struct CliArgs {
    #[arg(long)]
    pub theme: Option<String>,
    #[arg(long)]
    pub locale: Option<String>,
    #[arg(long)]
    pub log_filter: Option<String>,
    #[arg(long)]
    pub toggle_hide: bool,
    #[arg(long)]
    pub reload: bool,
    #[arg(long)]
    pub safe_mode: bool,
    #[arg(long)]
    pub gpu_debug: bool,
    #[arg(long)]
    pub live_backdrop: bool,
    #[arg(long)]
    pub smoke_test: bool,
    /// Exercise normal frame scheduling on hidden smoke surfaces for a bounded idle sample.
    #[arg(long, requires="smoke_test", value_parser=clap::value_parser!(u64).range(1..=120))]
    pub smoke_idle_seconds: Option<u64>,
    #[arg(long)]
    pub macos: bool,
    #[arg(long)]
    pub settings: bool,
    /// Ask the running instance for this profile to exit without starting a new one.
    #[arg(long, exclusive = true)]
    pub shutdown: bool,
}

impl CliArgs {
    pub fn apply_to_config(&self, cfg: &mut config::VelorConfig) {
        if let Some(ref theme) = self.theme {
            cfg.active_theme = theme.clone();
        }
        if self.macos {
            cfg.layout = core_types::LayoutMode::DualBar;
            cfg.position = core_types::DockPosition::Bottom;
            cfg.taskbar_mode = core_types::TaskbarMode::ReplaceWindows;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn idle_measurement_requires_a_bounded_smoke_session() {
        assert!(CliArgs::try_parse_from(["velor", "--smoke-idle-seconds", "5"]).is_err());
        for duration in ["0", "121"] {
            assert!(
                CliArgs::try_parse_from([
                    "velor",
                    "--smoke-test",
                    "--smoke-idle-seconds",
                    duration
                ])
                .is_err()
            );
        }
        assert!(
            CliArgs::try_parse_from(["velor", "--smoke-test", "--smoke-idle-seconds", "15"])
                .is_ok()
        );
    }
}
