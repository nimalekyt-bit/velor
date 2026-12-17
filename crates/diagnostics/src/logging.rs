use std::path::Path;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, reload};

use crate::dynamic_filter::{LogReloadHandle, register_filter_handle};

pub struct LogGuard {
    _file_guard: WorkerGuard,
}

pub fn init_logging(logs_dir: &Path, default_filter: &str) -> Result<LogGuard, String> {
    std::fs::create_dir_all(logs_dir).map_err(|e| e.to_string())?;
    prune_old_logs(logs_dir, 20 * 1024 * 1024);

    let file_appender = tracing_appender::rolling::daily(logs_dir, "velor.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let env_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_filter));
    let (filter_layer, reload_handle): (_, LogReloadHandle) = reload::Layer::new(env_filter);
    register_filter_handle(reload_handle);

    let file_layer = tracing_subscriber::fmt::layer()
        .with_writer(non_blocking)
        .with_ansi(false)
        .with_target(true);

    let _ = tracing_subscriber::registry()
        .with(filter_layer)
        .with(file_layer)
        .try_init();

    Ok(LogGuard { _file_guard: guard })
}

fn prune_old_logs(logs_dir: &Path, max_total_bytes: u64) {
    let Ok(entries) = std::fs::read_dir(logs_dir) else {
        return;
    };
    let mut files: Vec<_> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let meta = e.metadata().ok()?;
            if p.is_file() {
                Some((p, meta.modified().ok()?, meta.len()))
            } else {
                None
            }
        })
        .collect();

    files.sort_by_key(|(_, time, _)| *time);
    let mut total: u64 = files.iter().map(|(_, _, len)| *len).sum();
    for (path, _, len) in files {
        if total <= max_total_bytes {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
        }
    }
}
