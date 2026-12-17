use std::sync::{Mutex, OnceLock};
use tracing_subscriber::reload;
use tracing_subscriber::{EnvFilter, Registry};

pub type LogReloadHandle = reload::Handle<EnvFilter, Registry>;

static FILTER_HANDLE: OnceLock<Mutex<Option<LogReloadHandle>>> = OnceLock::new();

pub(crate) fn register_filter_handle(handle: LogReloadHandle) {
    let lock = FILTER_HANDLE.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        *guard = Some(handle);
    }
}

pub fn set_dynamic_log_filter(spec: &str) -> Result<(), String> {
    let parsed = EnvFilter::try_new(spec).map_err(|e| e.to_string())?;
    let lock = FILTER_HANDLE.get_or_init(|| Mutex::new(None));
    let guard = lock.lock().map_err(|_| "filter lock poisoned".to_owned())?;
    let handle = guard
        .as_ref()
        .ok_or_else(|| "logging filter is not initialized".to_owned())?;
    handle.reload(parsed).map_err(|e| e.to_string())
}
