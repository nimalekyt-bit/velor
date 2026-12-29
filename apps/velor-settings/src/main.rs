#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backend;
mod pages;
mod preview;
mod theme_io;
mod updates;
mod webview;

use clap::Parser;
use config::VelorPaths;
use config::atomic_io::load_config_with_recovery;
use i18n::I18nService;
use ipc::IpcCommand;
use ipc::client::send_command_via_file;
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(name = "velor-settings")]
struct Args {
    #[arg(long)]
    stats: bool,
    #[arg(long)]
    theme: Option<String>,
    #[arg(long)]
    inspect_theme: Option<PathBuf>,
    #[arg(long)]
    cli: bool,
    #[arg(long)]
    tab: Option<String>,
}

fn main() {
    let args = Args::parse();
    if !args.cli && !args.stats && args.theme.is_none() && args.inspect_theme.is_none() {
        let initial_tab = match args.tab.as_deref() {
            Some("wallpapers") => "wallpapers",
            Some("dock") => "dock",
            Some("animations") | Some("glow") => "animations",
            Some("display") | Some("gaming") => "display",
            Some("system") => "system",
            _ => "appearance",
        };
        if let Err(err) = webview::run_webview(initial_tab) {
            eprintln!("velor-settings UI error: {err}");
            std::process::exit(1);
        }
        return;
    }
    let paths = VelorPaths::discover();
    let cfg = load_config_with_recovery(&paths.config_file()).unwrap_or_default();
    let i18n = I18nService::new(&cfg.locale, Some(&paths.locales_dir));
    let endpoint = paths.data_dir.join("ipc.endpoint");

    if let Some(ref pkg) = args.inspect_theme {
        match theme_io::inspect_theme_file(pkg) {
            Ok(m) => println!("Theme package: {} v{} by {}", m.name, m.version, m.author),
            Err(err) => {
                eprintln!("{err}");
                std::process::exit(1);
            }
        }
        return;
    }

    if args.stats {
        match send_command_via_file(&endpoint, &IpcCommand::GetStats) {
            Ok(resp) => println!("{resp:?}"),
            Err(err) => {
                eprintln!("{}: {err}", i18n.text("error-ipc-connect"));
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(theme) = args.theme {
        let _ = send_command_via_file(&endpoint, &IpcCommand::SetTheme(theme));
        return;
    }

    if args.cli {
        let layout_model = pages::layout::LayoutChoiceModel {
            layout: cfg.layout,
            taskbar_mode: cfg.taskbar_mode,
            win_key_action: cfg.win_key_action,
        };
        let tray_toggle = pages::widgets::WidgetToggle {
            id: "clock",
            enabled: true,
        };
        println!(
            "{} | theme={} | themes={} | presets={} | channels={} | layout={:?} | taskbar={:?} | win_key={:?} | oled={} | game_guard={} | widget={} ({})",
            i18n.text("app-name"),
            cfg.active_theme,
            pages::appearance::available_themes().len(),
            pages::animations::presets().len(),
            pages::updates_diag::channels().len(),
            layout_model.layout,
            layout_model.taskbar_mode,
            layout_model.win_key_action,
            pages::displays::is_oled_protection_enabled(&cfg.display),
            pages::gaming::is_game_guard_enabled(&cfg.game_guard),
            tray_toggle.id,
            tray_toggle.enabled,
        );
    }
}
