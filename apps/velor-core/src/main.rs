#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

mod actions;
mod auto_profiles;
mod autostart;
mod calendar_popover;
mod cli;
mod context_menus;
mod control_center;
mod control_center_anim;
mod control_center_media;
mod control_center_ui;
mod device_recovery;
mod dock_drop_ui;
mod dock_fx;
mod dock_indicators;
mod dock_model;
mod dock_springs;
mod event_dispatch;
mod frame_render;
mod glass_panel;
mod glass_popup;
mod glow_picker;
mod glow_style;
mod intellihide;
mod ipc_handler;
mod live_wallpaper;
mod macos_icon_glyphs;
mod macos_icons;
mod multi_monitor;
mod onboarding;
mod onboarding_cards;
mod onboarding_ui;
mod onboarding_window;
mod osd_popup;
mod popup_dismiss;
mod preview_manager;
mod preview_popup;
mod runtime;
mod settings_animations;
mod settings_controls;
mod settings_dock;
mod settings_pages;
mod settings_previews;
mod settings_theme_cards;
mod settings_wallpapers;
mod settings_window;
mod single_instance;
mod spotlight;
mod spotlight_catalog;
mod spotlight_rows;
mod stack_popover;
mod state;
mod theme_morph;
mod top_bar;
mod tray_chrome;
mod tray_popover;
mod ui_surfaces;
mod update_checker;
mod vibes;
mod wireframe_ui;

use clap::Parser;
use config::VelorPaths;
use config::atomic_io::load_config_with_recovery;
use diagnostics::{SafeModeTracker, init_logging};
use i18n::I18nService;

use crate::cli::CliArgs;

fn main() {
    win_platform::dpi::enable_per_monitor_dpi_v2();
    let args = CliArgs::parse();
    let paths = VelorPaths::discover();
    let _ = paths.ensure_dirs();

    let default_filter = args.log_filter.as_deref().unwrap_or("info");
    let _log_guard = init_logging(&paths.logs_dir, default_filter);
    if !args.smoke_test {
        diagnostics::crash_dump::install_crash_handlers(paths.data_dir.join("crashes"), || {
            let _ = win_platform::taskbar_hider::restore_explorer_taskbar();
            win_platform::appbar::restore_default_work_area();
        });
    }
    let safe_mode = SafeModeTracker::evaluate_on_startup(&paths.data_dir, args.safe_mode);

    let cfg = load_config_with_recovery(&paths.config_file()).unwrap_or_default();
    let locale_arg = args.locale.as_deref().unwrap_or(&cfg.locale);
    let i18n = I18nService::new(locale_arg, Some(&paths.locales_dir));

    if !args.smoke_test && single_instance::try_forward_or_claim(&paths.data_dir, &args) {
        safe_mode.mark_clean_shutdown();
        return;
    }

    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        locale = %i18n.active_locale(),
        safe_mode = safe_mode.is_safe_mode,
        "Velor core starting"
    );

    let exit_code = runtime::run(args, cfg, paths, i18n, safe_mode);
    if exit_code != 0 {
        std::process::exit(exit_code);
    }
}
