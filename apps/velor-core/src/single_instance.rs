use ipc::IpcCommand;
use ipc::client::send_command_via_file;
use std::path::Path;

use crate::cli::CliArgs;

pub fn try_forward_or_claim(data_dir: &Path, args: &CliArgs) -> bool {
    let endpoint = data_dir.join("ipc.endpoint");
    if !endpoint.exists() {
        return false;
    }
    if send_command_via_file(&endpoint, &IpcCommand::Ping).is_err() {
        return false;
    }

    if let Some(ref theme) = args.theme {
        let _ = send_command_via_file(&endpoint, &IpcCommand::SetTheme(theme.clone()));
    }
    if let Some(ref locale) = args.locale {
        let _ = send_command_via_file(&endpoint, &IpcCommand::SetLocale(locale.clone()));
    }
    if let Some(ref filter) = args.log_filter {
        let _ = send_command_via_file(&endpoint, &IpcCommand::SetLogFilter(filter.clone()));
    }
    if args.toggle_hide {
        let _ = send_command_via_file(&endpoint, &IpcCommand::ToggleHide);
    }
    if args.settings {
        let _ = send_command_via_file(&endpoint, &IpcCommand::OpenSettings);
    }
    if args.reload {
        let _ = send_command_via_file(&endpoint, &IpcCommand::ReloadConfig);
    }
    true
}

pub fn shutdown(data_dir: &Path) -> i32 {
    let endpoint = data_dir.join("ipc.endpoint");
    if !endpoint.exists() {
        return 0;
    }
    if !matches!(
        send_command_via_file(&endpoint, &IpcCommand::Shutdown),
        Ok(ipc::IpcResponse::Ok)
    ) {
        return 1;
    }
    for _ in 0..100 {
        if !endpoint.exists() {
            return 0;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    1
}

pub fn endpoint(dir: &Path, smoke_test: bool) -> std::path::PathBuf {
    if smoke_test {
        dir.join(format!("smoke-{}.endpoint", std::process::id()))
    } else {
        dir.join("ipc.endpoint")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use ipc::{IpcResponse, server::LocalIpcServer};
    #[test]
    fn forwards_settings_and_waits_for_shutdown() {
        let dir = std::env::temp_dir().join(format!("velor-commands-{}", std::process::id()));
        let endpoint = dir.join("ipc.endpoint");
        let (tx, rx) = std::sync::mpsc::channel();
        let file = endpoint.clone();
        let server = LocalIpcServer::bind_and_spawn(&endpoint, move |cmd| {
            if cmd == IpcCommand::Shutdown {
                std::fs::remove_file(&file).unwrap();
            }
            tx.send(cmd).unwrap();
            IpcResponse::Ok
        })
        .unwrap();
        assert!(try_forward_or_claim(
            &dir,
            &CliArgs::parse_from(["velor", "--settings"])
        ));
        assert_eq!(shutdown(&dir), 0);
        assert_eq!(shutdown(&dir), 0);
        drop(server);
        assert_eq!(
            rx.try_iter().collect::<Vec<_>>(),
            [
                IpcCommand::Ping,
                IpcCommand::OpenSettings,
                IpcCommand::Shutdown
            ]
        );
        std::fs::remove_dir(dir).unwrap();
    }
}
