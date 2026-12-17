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
}
