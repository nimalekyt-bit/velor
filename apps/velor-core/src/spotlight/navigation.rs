use super::*;
use crate::spotlight_catalog::{EntryTarget, home};

fn page_selection(key: u16, selected: usize, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    match key {
        0x21 => Some(selected.saturating_sub(SPOT_MAX_ROWS)),
        0x22 => Some((selected + SPOT_MAX_ROWS).min(last)),
        _ => None,
    }
}

fn scroll_to(selected: usize, offset: usize) -> usize {
    offset
        .min(selected)
        .max((selected + 1).saturating_sub(SPOT_MAX_ROWS))
}

fn edit_pins(pins: &mut Vec<String>, page: home::Page, entry: &SpotEntry) -> bool {
    match (page, &entry.target) {
        // Preserve the Shell launch identity (arguments, profile, working directory).
        // Never resolve a shortcut to an executable on the UI thread.
        (home::Page::Apps, EntryTarget::Program(path)) => {
            if path.is_empty() || pins.iter().any(|p| p.eq_ignore_ascii_case(path)) {
                return false;
            }
            pins.push(path.clone());
        }
        (home::Page::Pins, _) => {
            let Some(path) = entry.icon_path.as_ref() else {
                return false;
            };
            let Some(n) = pins.iter().position(|p| p.eq_ignore_ascii_case(path)) else {
                return false;
            };
            pins.remove(n);
        }
        _ => return false,
    }
    true
}

fn scoped_matches(data: &[SpotEntry], query: &str) -> Vec<usize> {
    if query.trim().is_empty() {
        return (0..data.len()).collect();
    }
    let mut indices = score_catalog(data, query);
    let back = EntryTarget::Page(home::Page::Home);
    indices.retain(|&idx| data[idx].target != back);
    if let Some(idx) = data.iter().position(|item| item.target == back) {
        indices.push(idx);
    }
    indices
}
impl SpotlightPopup {
    pub(super) fn total(&self) -> usize {
        self.matches.len() + usize::from(self.calc_entry.is_some())
    }
    pub(super) fn visible_count(&self) -> usize {
        self.total().saturating_sub(self.offset).min(SPOT_MAX_ROWS)
    }

    pub(super) fn entry_at_row(&self, row: usize) -> Option<&SpotEntry> {
        self.entry(self.offset + row)
    }

    fn scoped(&self) -> bool {
        self.query.trim().is_empty() || self.page != home::Page::Home
    }
    fn filtered(&self) -> Vec<usize> {
        if self.scoped() {
            scoped_matches(&self.home, &self.query)
        } else {
            score_catalog(&self.catalog, &self.query)
        }
    }
    fn entry(&self, row: usize) -> Option<&SpotEntry> {
        if row == 0 && self.calc_entry.is_some() {
            return self.calc_entry.as_ref();
        }
        let idx = row.checked_sub(usize::from(self.calc_entry.is_some()))?;
        let data = if self.scoped() {
            &self.home
        } else {
            &self.catalog
        };
        self.matches.get(idx).and_then(|&i| data.get(i))
    }

    pub(super) fn refresh_catalog(&mut self, guard: &VelorAppState, i18n: &I18nService) {
        let selected = self
            .entry(self.selected)
            .map(|e| e.target.clone())
            .filter(|t| self.query.trim().is_empty() || *t != EntryTarget::Page(home::Page::Home));
        let previous_offset = self.offset;
        self.catalog = build_catalog(guard, i18n);
        self.home = home::rows(self.page, guard, i18n, &self.catalog);
        self.recompute_matches(i18n);
        if let Some(target) = selected
            && let Some(idx) =
                (0..self.total()).find(|&i| self.entry(i).is_some_and(|e| e.target == target))
        {
            self.selected = idx;
            self.offset = scroll_to(
                idx,
                previous_offset.min(self.total().saturating_sub(SPOT_MAX_ROWS)),
            );
        }
    }
    pub(super) fn handle_event(
        &mut self,
        ev: HostWindowEvent,
        i18n: &I18nService,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
    ) {
        match ev {
            HostWindowEvent::KeyChar(ch) => {
                let mut tmp = [0_u8; 4];
                spot_insert_str(&mut self.query, &mut self.caret, ch.encode_utf8(&mut tmp));
                self.recompute_matches(i18n);
            }
            HostWindowEvent::KeyDown(vk) => self.handle_key_down(vk, i18n, guard, theme),
            HostWindowEvent::CursorMoved(px, py) => {
                let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                self.cursor_local = Some((lx, ly));
                self.hovered = spot_row_at_y(
                    lx,
                    ly,
                    SPOT_W_DIP,
                    SPOT_EMPTY_H_DIP,
                    SPOT_ROW_H_DIP,
                    self.visible_count(),
                );
                if let Some(idx) = self.hovered {
                    self.selected = self.offset + idx;
                }
            }
            HostWindowEvent::MouseWheel { delta, .. } => {
                self.wheel += i32::from(delta);
                let ticks = self.wheel / 120;
                self.wheel %= 120;
                if ticks != 0 {
                    let max_offset = self.total().saturating_sub(SPOT_MAX_ROWS);
                    let next = self
                        .offset
                        .saturating_add_signed(-(ticks as isize))
                        .min(max_offset);
                    self.selected = next + self.selected.saturating_sub(self.offset);
                    self.offset = next;
                }
            }
            HostWindowEvent::CursorLeft => {
                self.cursor_local = None;
                self.hovered = None;
            }
            HostWindowEvent::MiddleClick(px, py) => self.edit_pin(px, py, guard, i18n),
            HostWindowEvent::LeftClick(px, py) => {
                let lx = px as f32 / self.scale - FLOATING_SHADOW_PAD;
                let ly = py as f32 / self.scale - FLOATING_SHADOW_PAD;
                if let Some(idx) = spot_row_at_y(
                    lx,
                    ly,
                    SPOT_W_DIP,
                    SPOT_EMPTY_H_DIP,
                    SPOT_ROW_H_DIP,
                    self.visible_count(),
                ) {
                    self.activate_index(self.offset + idx, guard, theme, i18n);
                }
            }
            HostWindowEvent::FocusLost | HostWindowEvent::Closed => self.closing = true,
            _ => {}
        }
    }

    fn edit_pin(&mut self, x: i32, y: i32, g: &mut VelorAppState, i: &I18nService) {
        let Some(row) = spot_row_at_y(
            x as f32 / self.scale - FLOATING_SHADOW_PAD,
            y as f32 / self.scale - FLOATING_SHADOW_PAD,
            SPOT_W_DIP,
            SPOT_EMPTY_H_DIP,
            SPOT_ROW_H_DIP,
            self.visible_count(),
        ) else {
            return;
        };
        let Some(entry) = self.entry_at_row(row) else {
            return;
        };
        let ru = i.active_locale().starts_with("ru");
        if !matches!(self.page, home::Page::Apps | home::Page::Pins) || entry.icon_path.is_none() {
            return;
        }
        let changed = edit_pins(&mut g.config.pinned_apps, self.page, entry);
        if !changed {
            self.notice = Some(
                if ru {
                    "Уже закреплено"
                } else {
                    "Already pinned"
                }
                .into(),
            );
            return;
        }
        g.config_dirty = true;
        g.refresh_apps();
        self.refresh_catalog(g, i);
        self.notice = Some(
            match (self.page, ru) {
                (home::Page::Pins, true) => "Убрано из дока",
                (home::Page::Pins, false) => "Unpinned",
                (_, true) => "В доке",
                (_, false) => "Pinned",
            }
            .into(),
        );
    }

    fn handle_key_down(
        &mut self,
        vk: u16,
        i18n: &I18nService,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
    ) {
        if self.query.is_empty() && vk == 8 && self.page != home::Page::Home {
            self.navigate(home::Page::Home, guard, i18n);
            return;
        }
        let vis = self.total();
        if let Some(next) = page_selection(vk, self.selected, vis) {
            self.selected = next;
            self.offset = scroll_to(next, self.offset);
            return;
        }
        if self.query.is_empty() && vis > 0 && matches!(vk, 0x24 | 0x23) {
            self.selected = if vk == 0x24 { 0 } else { vis - 1 };
            self.offset = scroll_to(self.selected, self.offset);
            return;
        }
        match apply_spot_keydown(
            vk,
            &mut self.query,
            &mut self.caret,
            &mut self.selected,
            vis,
        ) {
            SpotKeyOutcome::QueryChanged => self.recompute_matches(i18n),
            SpotKeyOutcome::Activate => self.activate_index(self.selected, guard, theme, i18n),
            SpotKeyOutcome::None => self.offset = scroll_to(self.selected, self.offset),
        }
    }

    pub(super) fn recompute_matches(&mut self, i18n: &I18nService) {
        self.notice = None;
        self.calc_entry =
            eval_math_expr(&self.query).map(|ans| make_calc_entry(&self.query, &ans, i18n));
        self.matches = self.filtered();
        let only_back = self.home.len() == 1;
        if self.page != home::Page::Home
            && let Some(first) = self.home.first_mut()
        {
            let ru = i18n.active_locale().starts_with("ru");
            first.title = match (self.query.trim().is_empty(), ru) {
                (true, true) => "Назад · Пуск",
                (true, false) => "Back · Start",
                (false, true) => "Искать везде",
                (false, false) => "Search everywhere",
            }
            .into();
            if !self.query.trim().is_empty() {
                first.subtitle = if self.matches.len() == 1 && self.calc_entry.is_none() {
                    if ru {
                        "В этом разделе ничего не найдено"
                    } else {
                        "No matches in this section"
                    }
                } else {
                    "Enter"
                }
                .into();
            } else {
                first.subtitle = match (only_back, self.page, ru) {
                    (true, home::Page::Apps, true) => "Нет доступных приложений",
                    (true, home::Page::Apps, false) => "No apps available",
                    (true, home::Page::Windows, true) => "Нет открытых окон",
                    (true, home::Page::Windows, false) => "No open windows",
                    _ => "Backspace",
                }
                .into();
            }
        }
        self.selected = 0;
        self.offset = 0;
        self.wheel = 0;
    }

    fn navigate(&mut self, page: home::Page, g: &VelorAppState, i: &I18nService) {
        self.page = page;
        self.home = home::rows(page, g, i, &self.catalog);
        self.query.clear();
        self.caret = 0;
        self.recompute_matches(i);
    }
    fn activate_index(
        &mut self,
        row: usize,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
        i18n: &I18nService,
    ) {
        let Some(entry) = self.entry(row) else {
            return;
        };
        if let EntryTarget::Page(page) = entry.target {
            if page == home::Page::Home && !self.query.trim().is_empty() {
                self.page = page;
                self.home = home::rows(page, guard, i18n, &self.catalog);
                self.recompute_matches(i18n);
                return;
            }
            self.navigate(page, guard, i18n);
            return;
        }
        let removed_window = matches!(entry.target, EntryTarget::Window(..));
        self.closing = execute_entry(&entry.target, guard, theme);
        if !self.closing {
            let ru = i18n.active_locale().starts_with("ru");
            self.notice = Some(
                if ru {
                    "Не удалось открыть"
                } else {
                    "Action failed"
                }
                .into(),
            );
            // Keep the user's pins and shortcuts intact on a transient launch error.
            // Never subtract the calculator offset from its own row (copy can fail).
            if !removed_window {
                return;
            }
            let Some(idx) = row
                .checked_sub(usize::from(self.calc_entry.is_some()))
                .and_then(|n| self.matches.get(n))
                .copied()
            else {
                return;
            };
            let data = if self.scoped() {
                &mut self.home
            } else {
                &mut self.catalog
            };
            data.remove(idx);
            self.matches = self.filtered();
            self.selected = row.min(self.total().saturating_sub(1));
            self.offset = scroll_to(
                self.selected,
                self.offset.min(self.total().saturating_sub(SPOT_MAX_ROWS)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(title: &str, target: EntryTarget) -> SpotEntry {
        SpotEntry {
            title: title.into(),
            subtitle: String::new(),
            kind_tag: String::new(),
            badge_color: [0.; 3],
            icon_path: None,
            target,
        }
    }
    #[test]
    fn scoped_search_uses_real_back_row_only_once() {
        let data = [
            entry("Search everywhere", EntryTarget::Page(home::Page::Home)),
            entry("Search app", EntryTarget::Program("app".into())),
        ];
        assert_eq!(scoped_matches(&data, "Search"), [1, 0]);
        assert_eq!(scoped_matches(&data, "missing"), [0]);
        assert_eq!(scoped_matches(&data, " "), [0, 1]);
        assert_eq!(scoped_matches(&data[1..], "Search"), [0]);
        assert!(scoped_matches(&[], "x").is_empty());
    }
    #[test]
    fn pins_keep_distinct_profiles_and_ignore_documents() {
        let mut pins = vec![];
        let app = |s: &str| entry("Editor", EntryTarget::Program(s.into()));
        for path in ["Personal.lnk", "Work.lnk", r"shell:AppsFolder\Editor!App"] {
            assert!(edit_pins(&mut pins, home::Page::Apps, &app(path)));
        }
        assert!(!edit_pins(
            &mut pins,
            home::Page::Apps,
            &app("PERSONAL.LNK")
        ));
        assert!(!edit_pins(
            &mut pins,
            home::Page::Apps,
            &entry("Doc", EntryTarget::Recent("notes.lnk".into()))
        ));
        let mut pin = app("Work.lnk");
        pin.icon_path = Some("Work.lnk".into());
        assert!(edit_pins(&mut pins, home::Page::Pins, &pin));
        assert_eq!(pins, ["Personal.lnk", r"shell:AppsFolder\Editor!App"]);
    }
    #[test]
    fn paging_reaches_the_last_window_and_stops_at_edges() {
        assert_eq!(page_selection(0x22, 0, 10), Some(6));
        assert_eq!(page_selection(0x22, 6, 10), Some(9));
        assert_eq!(page_selection(0x21, 9, 10), Some(3));
        assert_eq!(page_selection(0x21, 3, 10), Some(0));
        assert_eq!(page_selection(0x22, 0, 0), None);
    }
    #[test]
    fn arrows_scroll_only_when_selection_leaves_visible_rows() {
        assert_eq!(scroll_to(5, 0), 0);
        assert_eq!(scroll_to(6, 0), 1);
        assert_eq!(scroll_to(10, 1), 5);
        assert_eq!(scroll_to(6, 5), 5);
        assert_eq!(scroll_to(4, 5), 4);
    }
}
