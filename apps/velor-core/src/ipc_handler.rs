use config::ThemeConfig;
use core_types::MaterialKind;
use ipc::{IpcCommand, IpcResponse};
use std::sync::{Arc, Mutex};

use crate::state::VelorAppState;

pub fn handle_ipc_command(state: &Arc<Mutex<VelorAppState>>, cmd: IpcCommand) -> IpcResponse {
    let Ok(mut guard) = state.lock() else {
        return IpcResponse::Error("state lock poisoned".to_owned());
    };
    match cmd {
        IpcCommand::Ping => IpcResponse::Pong {
            version: env!("CARGO_PKG_VERSION").to_owned(),
        },
        IpcCommand::Activity(event) => {
            if !guard.config.island_sources || guard.safe_mode || guard.session_locked {
                return IpcResponse::Error("Activity adapters disabled".into());
            }
            if guard.activity.apply(event, std::time::Instant::now()) {
                IpcResponse::Ok
            } else {
                IpcResponse::Error("Invalid progress".into())
            }
        }
        IpcCommand::OpenSettings => {
            guard.open_settings_requested = true;
            IpcResponse::Ok
        }
        IpcCommand::Shutdown => {
            guard.shutdown_requested = true;
            IpcResponse::Ok
        }
        IpcCommand::ReloadConfig => {
            guard.reload_config_requested = true;
            IpcResponse::Ok
        }
        IpcCommand::SetTheme(_) | IpcCommand::SetLocale(_) => {
            let path = config::VelorPaths::discover().config_file();
            let result = config::atomic_io::update_config_atomic(&path, |mut latest| {
                match cmd {
                    IpcCommand::SetTheme(id) => latest.active_theme = id,
                    IpcCommand::SetLocale(locale) => latest.locale = locale,
                    _ => return None,
                }
                Some(latest)
            });
            if let Err(err) = result {
                return IpcResponse::Error(err.to_string());
            }
            guard.reload_config_requested = true;
            IpcResponse::Ok
        }
        IpcCommand::SetLayout(l) => {
            guard.set_layout(l);
            IpcResponse::Ok
        }
        IpcCommand::ToggleHide => {
            guard.hidden_by_user = !guard.hidden_by_user;
            IpcResponse::Ok
        }
        IpcCommand::ToggleWireframe => {
            guard.wireframe.enabled = !guard.wireframe.enabled;
            IpcResponse::Ok
        }
        IpcCommand::TogglePerfHud => {
            guard.perf_hud_visible = !guard.perf_hud_visible;
            IpcResponse::Ok
        }
        IpcCommand::SetLogFilter(spec) => {
            match diagnostics::dynamic_filter::set_dynamic_log_filter(&spec) {
                Ok(()) => IpcResponse::Ok,
                Err(e) => IpcResponse::Error(e),
            }
        }
        IpcCommand::GetStats => IpcResponse::Stats(guard.snapshot(MaterialKind::LiquidGlass)),
        IpcCommand::SetMaterial(_) | IpcCommand::ExportDiagnosticBundle(_) => {
            IpcResponse::Error("Unsupported command".into())
        }
    }
}

pub fn load_active_theme(cfg: &config::VelorConfig, safe_mode: bool) -> ThemeConfig {
    let mut theme = if safe_mode {
        ThemeConfig::builtin("hypr_minimal").unwrap_or_default()
    } else {
        let paths = config::VelorPaths::discover();
        config::theme_package::load_theme_by_id(&cfg.active_theme, &paths.themes_dir)
            .unwrap_or_default()
    };
    if !safe_mode {
        apply_glass_customization(&mut theme, cfg);
    }
    theme
}

/// Applies user glass/dock customization sliders on top of the resolved theme so every optical
/// surface (dock, top bar, tray, popups) reacts consistently.
pub fn apply_glass_customization(theme: &mut ThemeConfig, cfg: &config::VelorConfig) {
    use config::schema::Finish;
    match cfg.finish {
        Finish::Theme => (),
        Finish::Liquid | Finish::Opal => {
            let opal = cfg.finish == Finish::Opal;
            theme.material = if opal {
                MaterialKind::AuraGlow
            } else {
                MaterialKind::LiquidGlass
            };
            theme.refraction_ior = if opal { 1.38 } else { 1.52 };
            theme.chromatic_aberration = if opal { 0.055 } else { 0.014 };
            theme.specular_strength = if opal { 1.24 } else { 1.08 };
            theme.blur_radius = if opal { 22. } else { 10. };
            theme.tint_color[3] = if opal { 0.39 } else { 0.23 };
            theme.rim_color[3] = 0.86;
        }
        Finish::Frost | Finish::Matte => {
            let matte = cfg.finish == Finish::Matte;
            theme.material = if matte {
                MaterialKind::FlatMinimal
            } else {
                MaterialKind::FrostedGlass
            };
            theme.refraction_ior = 1.;
            theme.chromatic_aberration = 0.;
            theme.blur_radius = if matte { 0. } else { 36. };
            theme.specular_strength = if matte { 0. } else { 0.28 };
            theme.tint_color[3] = if matte { 0.96 } else { 0.58 };
            theme.rim_color[3] = if matte { 0.12 } else { 0.42 };
        }
    }
    theme.opacity_scale = cfg.dock_opacity.clamp(0.15, 1.0);
    if cfg.dock_tint_enabled {
        theme.tint_color[0] = cfg.dock_tint_color[0].clamp(0.0, 1.0);
        theme.tint_color[1] = cfg.dock_tint_color[1].clamp(0.0, 1.0);
        theme.tint_color[2] = cfg.dock_tint_color[2].clamp(0.0, 1.0);
    }
    theme.blur_radius = (theme.blur_radius * cfg.dock_blur.clamp(0.0, 2.0)).max(0.0);
    if cfg.dock_corner_radius > 0.5 {
        theme.corner_radius = cfg.dock_corner_radius.clamp(2.0, 40.0);
    }
    theme.refraction_ior =
        1.0 + (theme.refraction_ior - 1.0) * cfg.glass_refraction.clamp(0.0, 2.5);
    theme.chromatic_aberration =
        (theme.chromatic_aberration * cfg.glass_chromatic.clamp(0.0, 2.5)).max(0.0);
    theme.specular_strength =
        (theme.specular_strength * cfg.glass_specular.clamp(0.0, 2.5)).max(0.0);
}
