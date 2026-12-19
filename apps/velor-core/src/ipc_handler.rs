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
        IpcCommand::SetTheme(t) => {
            guard.config.active_theme = t;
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
        _ => IpcResponse::Ok,
    }
}

pub fn load_active_theme(cfg: &config::VelorConfig, safe_mode: bool) -> ThemeConfig {
    if safe_mode {
        return ThemeConfig::builtin("hypr_minimal").unwrap_or_default();
    }
    let paths = config::VelorPaths::discover();
    config::theme_package::load_theme_by_id(&cfg.active_theme, &paths.themes_dir)
        .unwrap_or_default()
}
