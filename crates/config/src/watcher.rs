use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::Path;
use std::sync::mpsc::Sender;

pub struct ConfigWatcher {
    _watcher: RecommendedWatcher,
}

impl ConfigWatcher {
    pub fn watch_dir(dir: &Path, on_change: Sender<()>) -> notify::Result<Self> {
        Self::watch_with_wake(dir, on_change, || {})
    }

    pub fn watch_with_wake(dir: &Path, on_change: Sender<()>, wake: fn()) -> notify::Result<Self> {
        let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
            if let Ok(ev) = res
                && ev.paths.iter().any(|p| {
                    p.file_name()
                        .is_some_and(|s| s.eq_ignore_ascii_case("config.toml"))
                })
                && matches!(
                    ev.kind,
                    EventKind::Modify(_) | EventKind::Create(_) | EventKind::Remove(_)
                )
                && on_change.send(()).is_ok()
            {
                wake();
            }
        })?;
        watcher.watch(dir, RecursiveMode::NonRecursive)?;
        Ok(Self { _watcher: watcher })
    }
}
