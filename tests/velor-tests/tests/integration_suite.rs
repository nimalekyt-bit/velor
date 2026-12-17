use config::VelorConfig;
use config::atomic_io::{load_config_with_recovery, save_config_atomic};
use diagnostics::SafeModeTracker;
use game_guard::rules::{GameRuleDecision, ProcessRules};
use ipc::server::LocalIpcServer;
use ipc::{IpcCommand, IpcResponse};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(label: &str) -> std::path::PathBuf {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let p = std::env::temp_dir().join(format!("velor_test_{label}_{ts}"));
    let _ = std::fs::create_dir_all(&p);
    p
}

#[test]
fn ipc_roundtrip_ping_works() {
    let dir = temp_dir("ipc");
    let endpoint = dir.join("ipc.endpoint");
    let mut srv = LocalIpcServer::bind_and_spawn(&endpoint, |cmd| match cmd {
        IpcCommand::Ping => IpcResponse::Pong {
            version: "0.1.0".to_owned(),
        },
        _ => IpcResponse::Ok,
    })
    .expect("ipc server");

    let resp =
        ipc::client::send_command_via_file(&endpoint, &IpcCommand::Ping).expect("ipc client");
    assert_eq!(
        resp,
        IpcResponse::Pong {
            version: "0.1.0".to_owned()
        }
    );
    srv.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn atomic_config_recovers_from_backup_when_corrupted() {
    let dir = temp_dir("cfg");
    let cfg_path = dir.join("config.toml");
    let mut cfg = VelorConfig {
        active_theme: "macos_frosted".to_owned(),
        ..Default::default()
    };
    save_config_atomic(&cfg_path, &cfg).expect("initial save");

    cfg.active_theme = "hypr_minimal".to_owned();
    save_config_atomic(&cfg_path, &cfg).expect("second save creates .bak.1");

    std::fs::write(&cfg_path, "corrupted = [[[").expect("corrupt main file");
    let recovered = load_config_with_recovery(&cfg_path).expect("recover");
    assert_eq!(recovered.active_theme, "macos_frosted");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn safe_mode_triggers_after_two_rapid_unclean_runs() {
    let dir = temp_dir("safemode");
    let r1 = SafeModeTracker::evaluate_on_startup(&dir, false);
    assert!(!r1.is_safe_mode);
    let r2 = SafeModeTracker::evaluate_on_startup(&dir, false);
    assert!(!r2.is_safe_mode);
    let r3 = SafeModeTracker::evaluate_on_startup(&dir, false);
    assert!(r3.is_safe_mode);
    r3.mark_clean_shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn game_guard_process_rules_and_i18n_fallback() {
    let rules = ProcessRules {
        force_pause: vec!["cs2.exe".to_owned()],
        force_ignore: vec!["obs64.exe".to_owned()],
    };
    assert_eq!(rules.evaluate("CS2.EXE"), GameRuleDecision::ForcePause);
    assert_eq!(rules.evaluate("obs64.exe"), GameRuleDecision::ForceIgnore);
    assert_eq!(rules.evaluate("notepad.exe"), GameRuleDecision::Auto);

    let i18n = i18n::I18nService::new("fr-FR", None);
    assert_eq!(i18n.text("app-name"), "Velor");
    let pseudo = i18n::I18nService::new("pseudo", None);
    assert!(pseudo.text("app-name").starts_with('['));
}
