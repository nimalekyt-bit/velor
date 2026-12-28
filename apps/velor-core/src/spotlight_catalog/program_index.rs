use std::collections::HashSet;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Program {
    pub title: String,
    pub path: String,
    pub packaged: bool,
}

struct Snapshot {
    programs: Vec<Program>,
    recent: Vec<super::SpotEntry>,
    documents: Vec<super::documents::Document>,
}
pub struct ProgramIndex {
    pub(super) documents: Vec<super::documents::Document>,
    pub(super) programs: Vec<Program>,
    pub(super) recent: Vec<super::SpotEntry>,
    ready: Receiver<Snapshot>,
    refresh: SyncSender<()>,
    requested: Instant,
}

impl ProgramIndex {
    pub fn start() -> Self {
        let (sender, ready) = mpsc::channel();
        let (refresh, requests) = mpsc::sync_channel(1);
        let worker = std::thread::Builder::new()
            .name("velor-app-index".into())
            .spawn(move || {
                let mut first = true;
                loop {
                    let next = scan(
                        start_menu_dirs(),
                        win_platform::window_tracker::packaged_apps(),
                    );
                    let recent = super::home::recent();
                    if first
                        && sender
                            .send(Snapshot {
                                programs: next.clone(),
                                recent: recent.clone(),
                                documents: vec![],
                            })
                            .is_err()
                    {
                        break;
                    }
                    first = false;
                    let documents = super::documents::scan();
                    if sender
                        .send(Snapshot {
                            programs: next,
                            recent,
                            documents,
                        })
                        .is_err()
                        || requests.recv().is_err()
                    {
                        break;
                    }
                }
            });
        if let Err(error) = worker {
            tracing::warn!(%error, "could not start application index");
        }
        Self {
            programs: vec![],
            documents: vec![],
            recent: vec![],
            ready,
            refresh,
            requested: Instant::now(),
        }
    }

    /// Drive refresh only while search is open, no periodic wakeups otherwise.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok(Snapshot {
            programs,
            recent,
            documents,
        }) = self.ready.try_recv()
        {
            if self.documents != documents {
                self.documents = documents;
                changed = true;
            }
            if !self
                .recent
                .iter()
                .map(|e| &e.target)
                .eq(recent.iter().map(|e| &e.target))
            {
                self.recent = recent;
                changed = true;
            }
            if self.programs != programs {
                self.programs = programs;
                changed = true;
            }
        }
        if self.requested.elapsed() >= Duration::from_secs(30) {
            self.requested = Instant::now();
            let _ = self.refresh.try_send(());
        }
        changed
    }
}

fn start_menu_dirs() -> Vec<PathBuf> {
    ["ProgramData", "APPDATA"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|base| Path::new(&base).join(r"Microsoft\Windows\Start Menu\Programs"))
        .collect()
}

fn scan(mut folders: Vec<PathBuf>, packaged: Vec<(String, String)>) -> Vec<Program> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    while let Some(folder) = folders.pop() {
        let Ok(items) = std::fs::read_dir(folder) else {
            continue;
        };
        for item in items.flatten() {
            let Ok(meta) = item.metadata() else { continue };
            // Avoid junction cycles and network targets in redirected Start menus.
            const REPARSE_POINT: u32 = 0x400;
            if meta.file_attributes() & REPARSE_POINT != 0 {
                continue;
            }
            let path = item.path();
            if meta.is_dir() {
                folders.push(path);
                continue;
            }
            if !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
            {
                continue;
            }
            let Some(title) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let lower = title.to_lowercase();
            if lower.contains("uninstall") || lower.starts_with("удалить ") {
                continue;
            }
            let path = path.to_string_lossy().into_owned();
            // A shortcut may include a profile or command arguments. Keep separate paths even
            // when their display titles are identical.
            if seen.insert(path.to_lowercase()) {
                entries.push(Program {
                    title: title.to_owned(),
                    path,
                    packaged: false,
                });
            }
        }
    }
    for (title, path) in packaged {
        if seen.insert(path.to_lowercase()) {
            entries.push(Program {
                title,
                path,
                packaged: true,
            });
        }
    }
    entries.sort_by_cached_key(|entry| (entry.title.to_lowercase(), entry.path.to_lowercase()));
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deep_shortcuts_beyond_160_and_duplicate_titles_survive() {
        let dir = std::env::temp_dir().join(format!(
            "velor-index-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let deep = dir.join(r"a\b\c\d");
        std::fs::create_dir_all(&deep).unwrap();
        for i in 0..175 {
            std::fs::write(dir.join(format!("App{i}.lnk")), []).unwrap();
        }
        std::fs::write(deep.join("App0.LNK"), []).unwrap();
        std::fs::write(deep.join("uninstall.lnk"), []).unwrap();
        let entries = scan(
            vec![dir.clone(), dir.clone()],
            vec![("Store".into(), "shell:AppsFolder\\Foo!App".into())],
        );
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(entries.len(), 177);
        assert_eq!(entries.iter().filter(|e| e.title == "App0").count(), 2);
        assert!(entries.iter().any(|e| e.packaged));
    }
    #[test]
    #[ignore = "reads current user's installed apps"]
    fn count_local_entries() {
        let entries = scan(
            start_menu_dirs(),
            win_platform::window_tracker::packaged_apps(),
        );
        println!(
            "{} launch targets, {} packaged",
            entries.len(),
            entries.iter().filter(|e| e.packaged).count()
        );
    }
}
