//! Only the process page contains termination targets. Search text never becomes an OS command.
use super::{EntryTarget, SpotEntry, VelorAppState, home::Page};
use core_types::WindowId;
use i18n::I18nService;
use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use win_platform::system_commands::{self, Request};
use win_platform::window_tracker::TrackedWindow;

#[derive(Clone, PartialEq, Eq)]
pub enum Command {
    Outputs,
    Confirm {
        request: Request,
        question: String,
        error: String,
    },
}

pub(super) fn append(items: &mut Vec<SpotEntry>, guard: &VelorAppState, i: &I18nService) {
    let tag = i.text("spotlight-cmd");
    let mut add = |title: &str, hint: &str, target: EntryTarget, badge_color| {
        items.push(SpotEntry {
            title: i.text(title),
            subtitle: i.text(hint),
            kind_tag: tag.clone(),
            badge_color,
            icon_path: None,
            target,
        });
    };
    add(
        "spot-output",
        "spot-output-hint",
        EntryTarget::Command(Command::Outputs),
        [0.13, 0.48, 0.97],
    );
    if guard.safe_mode {
        return;
    }
    let error = i.text("spot-system-error");
    add(
        "spot-sleep",
        "spot-confirm",
        EntryTarget::Command(Command::Confirm {
            request: Request::Sleep,
            question: i.text("spot-sleep-question"),
            error: error.clone(),
        }),
        [0.36, 0.29, 0.91],
    );
    add(
        "spot-bin",
        "spot-confirm",
        EntryTarget::Command(Command::Confirm {
            request: Request::EmptyBin,
            question: String::new(), // Shell owns the confirmation and identifies the volume(s).
            error,
        }),
        [0.33, 0.48, 0.56],
    );
    add(
        "spot-end",
        "spot-end-hint",
        EntryTarget::Page(Page::Processes),
        [0.88, 0.30, 0.21],
    );
}

fn distinct_apps(windows: &[TrackedWindow]) -> impl Iterator<Item = &TrackedWindow> {
    let mut seen = HashSet::new();
    windows.iter().filter(move |window| {
        system_commands::candidate(window.id, window.pid, &window.exe_path)
            && seen.insert(window.pid)
    })
}

pub(super) fn append_processes(items: &mut Vec<SpotEntry>, guard: &VelorAppState, i: &I18nService) {
    if guard.safe_mode {
        return;
    }
    let label = i.text("spot-end");
    let question = i.text("spot-end-question");
    let error = i.text("spot-system-error");
    for w in distinct_apps(&guard.windows) {
        let Some(name) = Path::new(&w.exe_path).file_name().and_then(|f| f.to_str()) else {
            continue;
        };
        items.push(SpotEntry {
            title: format!("{name}  ·  PID {}", w.pid),
            subtitle: w.title.clone(),
            kind_tag: label.clone(),
            badge_color: [0.92, 0.28, 0.21],
            icon_path: Some(w.exe_path.clone()),
            target: EntryTarget::Command(Command::Confirm {
                request: Request::End {
                    id: w.id,
                    pid: w.pid,
                    path: w.exe_path.clone(),
                },
                question: question.clone(),
                error: error.clone(),
            }),
        });
    }
}

fn still_listed(windows: &[TrackedWindow], id: WindowId, pid: u32, path: &str) -> bool {
    windows
        .iter()
        .any(|w| w.id == id && w.pid == pid && w.exe_path == path)
}

// One pending system dialog for all monitors. No waiting for the user under the app lock.
static DIALOG: AtomicBool = AtomicBool::new(false);

pub(super) fn run(cmd: &Command, guard: &mut VelorAppState) -> bool {
    if guard.session_locked || guard.shutdown_requested || guard.game_guard_paused {
        return false;
    }
    let Command::Confirm {
        request,
        question,
        error,
    } = cmd
    else {
        guard.show_outputs_requested = true;
        return true;
    };
    if guard.safe_mode {
        return false;
    }
    if let Request::End { id, pid, path } = request
        && !still_listed(&guard.windows, *id, *pid, path)
    {
        return false;
    }
    if DIALOG.swap(true, Ordering::AcqRel) {
        return false;
    }
    let request = request.clone();
    let question = question.clone();
    let error = error.clone();
    let started = std::thread::Builder::new()
        .name("velor-system-dialog".into())
        .spawn(move || {
            system_commands::prompt(request, &question, &error);
            DIALOG.store(false, Ordering::Release);
        })
        .is_ok();
    if !started {
        DIALOG.store(false, Ordering::Release);
    }
    started
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(n: isize, pid: u32, name: &str) -> TrackedWindow {
        TrackedWindow {
            id: WindowId(n),
            pid,
            title: "Notes".into(),
            exe_path: format!(r"C:\Apps\{name}.exe"),
            state: core_types::WindowState::Normal,
        }
    }

    #[test]
    fn process_rows_are_unique_by_process_not_window_or_executable() {
        let apps = [
            app(1, 12345, "example"),
            app(2, 12345, "example"),
            app(3, 23457, "example"),
            app(4, 23459, "velor-watchdog"),
            app(5, 23461, "explorer"),
        ];
        assert_eq!(
            distinct_apps(&apps).map(|w| w.id.0).collect::<Vec<_>>(),
            [1, 3]
        );
    }

    #[test]
    fn stale_window_or_executable_cannot_select_another_target() {
        let apps = [app(1, 113, "writer")];
        let path = &apps[0].exe_path;
        assert!(still_listed(&apps, WindowId(1), 113, path));
        assert!(!still_listed(&apps, WindowId(2), 113, path));
        assert!(!still_listed(&apps, WindowId(1), 114, path));
        assert!(!still_listed(&apps, WindowId(1), 113, r"C:\Apps\other.exe"));
    }
}
