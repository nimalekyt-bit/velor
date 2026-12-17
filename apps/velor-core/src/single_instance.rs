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
    if args.reload {
        let _ = send_command_via_file(&endpoint, &IpcCommand::ReloadConfig);
    }
    true
}
