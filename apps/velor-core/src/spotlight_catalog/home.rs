use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Home,
    Apps,
    Pins,
    Recent,
    Places,
    System,
    Windows,
    Processes,
    Clipboard,
}

fn label(page: Page, ru: bool) -> &'static str {
    let pair = match page {
        Page::Home => ("Назад · Пуск", "Back · Start"),
        Page::Apps => ("Все приложения", "All apps"),
        Page::Pins => ("Закреплённые", "Pinned"),
        Page::Recent => ("Недавние документы", "Recent documents"),
        Page::Places => ("Личные папки", "Personal folders"),
        Page::System => ("Система и питание", "System and power"),
        Page::Clipboard => ("История буфера", "Clipboard history"),
        Page::Processes => ("Завершить процесс", "End process"),
        Page::Windows => ("Открытые окна", "Open windows"),
    };
    if ru { pair.0 } else { pair.1 }
}
impl Page {
    pub fn prompt(self, i: &I18nService) -> String {
        if self == Self::Clipboard {
            return i.text("clip-search");
        }
        if self == Self::Home {
            return i.text("spotlight-placeholder");
        }
        let ru = i.active_locale().starts_with("ru");
        format!(
            "{}  ·  {}",
            label(self, ru),
            if ru { "Поиск" } else { "Search" }
        )
    }
}
fn row(title: &str, detail: &str, target: EntryTarget) -> SpotEntry {
    SpotEntry {
        title: title.into(),
        subtitle: detail.into(),
        kind_tag: "›".into(),
        icon_path: None,
        badge_color: [0.18, 0.49, 0.85],
        target,
    }
}
fn path(title: &str, detail: &str, file: &str) -> SpotEntry {
    let mut entry = row(title, detail, EntryTarget::Path(file.into()));
    if !file.contains(':') || file.contains('\\') {
        entry.icon_path = Some(file.into());
    }
    entry
}
pub(super) fn recent() -> Vec<SpotEntry> {
    let Some(root) = std::env::var_os("APPDATA") else {
        return vec![];
    };
    let dir = std::path::PathBuf::from(root).join(r"Microsoft\Windows\Recent");
    recent_from(&dir)
}
fn recent_from(dir: &std::path::Path) -> Vec<SpotEntry> {
    const REPARSE_POINT: u32 = 0x400;
    use std::os::windows::fs::MetadataExt;
    let mut list: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|item| {
            let p = item.path();
            let meta = item.metadata().ok()?;
            if !meta.is_file()
                || meta.file_attributes() & REPARSE_POINT != 0
                || !p.extension()?.eq_ignore_ascii_case("lnk")
            {
                return None;
            }
            let title = p.file_stem()?.to_str()?;
            if title.trim().is_empty() || title.to_ascii_lowercase().ends_with(".exe") {
                return None;
            }
            Some((std::cmp::Reverse(meta.modified().ok()?), p))
        })
        .collect();
    list.sort_unstable();
    list.into_iter()
        .take(32)
        .filter_map(|(_, p)| Some(path(p.file_stem()?.to_str()?, "Windows", p.to_str()?)))
        .collect()
}
fn append_pins(v: &mut Vec<SpotEntry>, g: &VelorAppState, ru: bool) {
    for file in &g.config.pinned_apps {
        let name = std::path::Path::new(file)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(file);
        let mut item = path(name, label(Page::Pins, ru), file);
        item.kind_tag = if ru {
            "СКМ · убрать"
        } else {
            "Middle · unpin"
        }
        .into();
        if let Some(program) = g
            .program_index
            .programs
            .iter()
            .find(|p| p.path.eq_ignore_ascii_case(file))
        {
            item.title.clone_from(&program.title);
        }
        if let Some(w) = g
            .windows
            .iter()
            .find(|w| w.exe_path.eq_ignore_ascii_case(file))
        {
            item.target = EntryTarget::Window(w.id, w.pid);
        }
        v.push(item);
    }
}
pub fn rows(
    page: Page,
    g: &VelorAppState,
    i: &I18nService,
    catalog: &[SpotEntry],
) -> Vec<SpotEntry> {
    let ru = i.active_locale().starts_with("ru");
    let mut v = Vec::new();
    let link = |p, detail: &str| row(label(p, ru), detail, EntryTarget::Page(p));
    if !matches!(page, Page::Home | Page::Clipboard) {
        v.push(link(Page::Home, "Backspace"));
    }
    match page {
        Page::Home => append_sections(
            &mut v,
            [
                g.config.pinned_apps.len(),
                g.program_index.programs.len(),
                g.windows.len(),
            ],
            ru,
        ),
        Page::Pins => {
            append_pins(&mut v, g, ru);
            if v.len() == 1 {
                v.push(link(
                    Page::Apps,
                    if ru {
                        "Закрепляйте приложения через меню дока"
                    } else {
                        "Pin apps from the dock menu"
                    },
                ));
            }
        }
        Page::Apps => v.extend(
            catalog
                .iter()
                .filter(|e| matches!(e.target, EntryTarget::Program(_)))
                .cloned(),
        ),
        Page::Windows => v.extend(
            catalog
                .iter()
                .filter(|e| matches!(e.target, EntryTarget::Window(..)))
                .cloned(),
        ),
        Page::Recent => {
            v.extend(
                catalog
                    .iter()
                    .filter(|e| matches!(e.target, EntryTarget::Recent(_)))
                    .cloned(),
            );
            v.push(path(
                if ru {
                    "Открыть всю историю"
                } else {
                    "Show history"
                },
                "Windows",
                "shell:Recent",
            ));
        }
        Page::Clipboard => return crate::spotlight::history::rows(g, i),
        Page::Processes => super::commands::append_processes(&mut v, g, i),
        Page::Places | Page::System => places(&mut v, page, ru, catalog),
    }
    pin_hints(page, &mut v, ru);
    v
}
fn pin_hints(page: Page, v: &mut [SpotEntry], ru: bool) {
    if page == Page::Apps {
        for e in v.iter_mut().skip(1) {
            if matches!(e.target, EntryTarget::Program(_)) {
                e.kind_tag = if ru {
                    "СКМ · в док"
                } else {
                    "Middle · pin"
                }
                .into();
            }
        }
    }
}

pub(super) fn append_shortcuts(v: &mut Vec<SpotEntry>, ru: bool) {
    v.push(row(
        if ru {
            "История уведомлений"
        } else {
            "Notification center"
        },
        "Win + N",
        EntryTarget::Notifications,
    ));
    v.push(row(
        if ru {
            "Быстрые параметры Windows"
        } else {
            "Quick settings"
        },
        "Win + A",
        EntryTarget::QuickSettings,
    ));
}
pub(super) fn append_search_links(v: &mut Vec<SpotEntry>, ru: bool) {
    for page in [Page::Places, Page::System] {
        let mut links = vec![];
        places(&mut links, page, ru, &[]);
        v.extend(
            links
                .into_iter()
                .filter(|entry| matches!(entry.target, EntryTarget::Path(_))),
        );
    }
}
#[allow(clippy::too_many_lines)]
fn places(v: &mut Vec<SpotEntry>, page: Page, ru: bool, catalog: &[SpotEntry]) {
    let folders = &[
        ("Личная папка", "Home", "shell:Profile"),
        ("Документы", "Documents", "shell:Personal"),
        ("Загрузки", "Downloads", "shell:Downloads"),
        ("Изображения", "Pictures", "shell:My Pictures"),
        ("Музыка", "Music", "shell:My Music"),
        ("Видео", "Videos", "shell:My Video"),
        ("Рабочий стол", "Desktop", "shell:Desktop"),
        ("Этот компьютер", "This PC", "shell:MyComputerFolder"),
    ][..];
    let system = &[
        (
            "Звук и устройства",
            "Sound and devices",
            "ms-settings:sound",
        ),
        (
            "Микшер громкости",
            "Volume mixer",
            "ms-settings:apps-volume",
        ),
        ("Bluetooth", "Bluetooth", "ms-settings:bluetooth"),
        (
            "Сеть и интернет",
            "Network and internet",
            "ms-settings:network",
        ),
        ("Wi-Fi", "Wi-Fi", "ms-settings:network-wifi"),
        ("VPN", "VPN", "ms-settings:network-vpn"),
        (
            "Настройки экрана",
            "Display settings",
            "ms-settings:display",
        ),
        ("Уведомления", "Notifications", "ms-settings:notifications"),
        (
            "Специальные возможности",
            "Accessibility",
            "ms-settings:easeofaccess",
        ),
        ("Параметры Windows", "Windows settings", "ms-settings:"),
        ("Учётная запись", "Account", "ms-settings:yourinfo"),
        ("Приложения", "Installed apps", "ms-settings:appsfeatures"),
        (
            "Питание и батарея",
            "Power and battery",
            "ms-settings:powersleep",
        ),
    ][..];
    if page == Page::System {
        v.push(row(
            if ru {
                "Завершение работы…"
            } else {
                "Shut down…"
            },
            if ru {
                "Выберите действие в диалоге Windows"
            } else {
                "Choose in the Windows dialog"
            },
            EntryTarget::PowerDialog,
        ));
        v.push(row(
            if ru {
                "Заблокировать компьютер"
            } else {
                "Lock computer"
            },
            "Win + L",
            EntryTarget::Lock,
        ));
    }
    for &(r, en, file) in if page == Page::Places {
        folders
    } else {
        system
    } {
        v.push(path(if ru { r } else { en }, "Windows", file));
    }
    if page == Page::System {
        v.extend(
            catalog
                .iter()
                .filter(|e| {
                    matches!(
                        e.target,
                        EntryTarget::Page(Page::Processes | Page::Clipboard)
                    )
                })
                .cloned(),
        );
        v.extend(
            catalog
                .iter()
                .filter(|e| {
                    !matches!(
                        e.target,
                        EntryTarget::Window(..)
                            | EntryTarget::Path(_)
                            | EntryTarget::Page(_)
                            | EntryTarget::Program(_)
                            | EntryTarget::Recent(_)
                    )
                })
                .cloned(),
        );
        v.push(row(
            if ru {
                "Стандартный Пуск Windows"
            } else {
                "Windows Start"
            },
            "Windows",
            EntryTarget::NativeStart,
        ));
    }
}
fn append_sections(v: &mut Vec<SpotEntry>, counts: [usize; 3], ru: bool) {
    let link = |p, detail: &str| row(label(p, ru), detail, EntryTarget::Page(p));

    for (p, detail) in [
        (Page::Pins, format!("{} · Velor", counts[0])),
        (Page::Apps, counts[1].to_string()),
        (Page::Windows, counts[2].to_string()),
        (
            Page::Recent,
            if ru {
                "История Windows"
            } else {
                "Windows history"
            }
            .into(),
        ),
        (
            Page::Places,
            if ru {
                "Документы, загрузки, изображения"
            } else {
                "Documents, downloads, pictures"
            }
            .into(),
        ),
        (
            Page::System,
            if ru {
                "Параметры, блокировка, завершение работы"
            } else {
                "Settings, lock, shut down"
            }
            .into(),
        ),
    ] {
        v.push(link(p, &detail));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recent_list_skips_executables_and_non_files() {
        let dir = std::env::temp_dir().join(format!(
            "velor-recent-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(dir.join("directory.lnk")).unwrap();
        for n in ["notes.pdf.LNK", "old.exe.lnk", "test.txt"] {
            std::fs::write(dir.join(n), []).unwrap();
        }
        let entries = recent_from(&dir);
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title, "notes.pdf");
    }
    #[test]
    fn home_has_six_unique_destinations_even_on_first_launch() {
        let mut v = vec![];
        append_sections(&mut v, [0, 0, 0], true);
        assert_eq!(v.len(), 6);
        for page in [
            Page::Pins,
            Page::Apps,
            Page::Recent,
            Page::Places,
            Page::Windows,
            Page::System,
        ] {
            assert_eq!(
                v.iter()
                    .filter(|e| e.target == EntryTarget::Page(page))
                    .count(),
                1
            );
        }
    }
    #[test]
    fn global_links_exclude_session_actions() {
        let mut links = Vec::new();
        append_search_links(&mut links, true);
        assert!(
            links
                .iter()
                .all(|e| matches!(e.target, EntryTarget::Path(_)))
        );
        assert!(links.iter().any(|e| e.title == "Bluetooth"));
        assert!(links.iter().any(|e| e.title == "Документы"));
    }
    #[test]
    fn system_uses_dialog_not_immediate_shutdown() {
        let mut v = vec![];
        places(&mut v, Page::System, true, &[]);
        assert!(matches!(v[0].target, EntryTarget::PowerDialog));
        assert!(matches!(v[1].target, EntryTarget::Lock));
        assert!(v.iter().any(|e| e.target == EntryTarget::NativeStart));
    }
}
