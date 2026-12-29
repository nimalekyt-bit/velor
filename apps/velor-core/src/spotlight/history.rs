use super::*;
use crate::clip_history::{Content, Entry};
use crate::spotlight_catalog::{EntryTarget as Target, home::Page};
use render_engine::icon_atlas::IconGpuCache;

pub(super) struct PageState {
    pub(super) revision: u64,
    pub(super) atlas: IconGpuCache,
    pub(super) confirm: Option<Target>,
    pub(super) pressed: Option<Target>,
}
impl Default for PageState {
    fn default() -> Self {
        Self {
            revision: 0,
            atlas: IconGpuCache::new(6),
            confirm: None,
            pressed: None,
        }
    }
}
impl PageState {
    pub(super) fn reset(&mut self, g: &VelorAppState) {
        self.revision = g.history.revision();
        self.atlas.clear();
        self.confirm = None;
        self.pressed = None;
    }
}

fn summary(text: &str) -> String {
    let mut line = text
        .chars()
        .filter(|c| !matches!(*c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .map(|c| if c.is_control() { ' ' } else { c });
    let mut label: String = line.by_ref().take(46).collect();
    if line.next().is_some() {
        label.push('…');
    }
    label
}

fn clip(e: &Entry, i: &I18nService) -> SpotEntry {
    let (title, kind, color) = match &e.content {
        Content::Text(text) if e.is_link() => {
            (summary(text), i.text("clip-link"), [0.09, 0.58, 0.81])
        }
        Content::Text(text) => (summary(text), i.text("clip-text"), [0.36, 0.32, 0.88]),
        Content::Image { width, height, .. } => (
            format!("{}  ·  {width} × {height}", i.text("clip-image")),
            i.text("clip-image"),
            [0.12, 0.68, 0.50],
        ),
    };
    SpotEntry {
        title,
        subtitle: format!("{}   ·   {}", kind, i.text("clip-copy")),
        kind_tag: i.text("clip-space"),
        badge_color: color,
        icon_path: None,
        target: Target::History(e.id),
    }
}

pub(crate) fn rows(g: &VelorAppState, i: &I18nService) -> Vec<SpotEntry> {
    let mut items: Vec<_> = g
        .history
        .entries()
        .iter()
        .map(|entry| clip(entry, i))
        .collect();
    let action = |title: &str, hint: &str, target, badge_color| SpotEntry {
        title: i.text(title),
        subtitle: i.text(hint),
        kind_tag: String::new(),
        badge_color,
        icon_path: None,
        target,
    };
    if items.is_empty() {
        let title = if g.history.available() {
            "clip-empty"
        } else {
            "clip-unavailable"
        };
        items.push(action(
            title,
            "clip-empty-note",
            Target::EmptyHistory,
            [0.23, 0.5, 0.64],
        ));
    } else {
        items.push(action(
            "clip-clear",
            "clip-local",
            Target::ClearHistory,
            [0.83, 0.32, 0.18],
        ));
    }
    items.push(action(
        "clip-disable",
        "clip-off",
        Target::DisableHistory,
        [0.59, 0.26, 0.37],
    ));
    items.push(action(
        "clip-back",
        "spotlight-placeholder",
        Target::Page(Page::Home),
        [0.14, 0.49, 0.93],
    ));
    items
}

fn allow_space(query: &str, explicit: bool, title: &str) -> bool {
    query.is_empty()
        || explicit
        || query.trim().eq_ignore_ascii_case(title)
        || query.trim().to_lowercase() == title.to_lowercase()
}

impl SpotlightPopup {
    pub(super) fn sync_history(&mut self, g: &VelorAppState, i: &I18nService) -> bool {
        if !self.in_history() || self.clips.revision == g.history.revision() {
            return false;
        }
        let selected = self.entry(self.selected).map(|e| e.target.clone());
        let old_row = self.selected.saturating_sub(self.offset);
        let explicit = self.explicit_selection;
        self.clips.reset(g);
        self.home = rows(g, i);
        self.recompute_matches(i);
        if let Some(target) = selected
            && let Some(n) = self
                .matches
                .iter()
                .position(|&j| self.home[j].target == target)
        {
            self.selected = n;
            self.offset = n
                .saturating_sub(old_row)
                .min(self.total().saturating_sub(SPOT_MAX_ROWS));
            self.explicit_selection = explicit;
        } else {
            self.quick.close();
        }
        true
    }

    pub(super) fn history_pointer(
        &mut self,
        ev: &HostWindowEvent,
        g: &mut VelorAppState,
        i: &I18nService,
    ) -> bool {
        let (x, y, down) = match *ev {
            HostWindowEvent::LeftDown(x, y) => (x, y, true),
            HostWindowEvent::LeftClick(x, y) => (x, y, false),
            HostWindowEvent::CursorLeft => {
                self.clips.pressed = None;
                return false;
            }
            _ => return false,
        };
        let local = |v: i32| v as f32 / self.scale - FLOATING_SHADOW_PAD;
        let row = spot_row_at_y(
            local(x),
            local(y),
            SPOT_W_DIP,
            SPOT_EMPTY_H_DIP,
            SPOT_ROW_H_DIP,
            self.visible_count(),
        );
        let target = row
            .and_then(|n| self.entry_at_row(n))
            .map(|e| e.target.clone());
        if down {
            self.clips.pressed = target;
        } else if let Some(clicked) = self.clips.pressed.take()
            && Some(&clicked) == target.as_ref()
            && self.clips.revision == g.history.revision()
        {
            if let Some(n) = row {
                self.selected = n + self.offset;
            }
            self.history_action(clicked, g, i);
        }
        true
    }

    pub fn in_history(&self) -> bool {
        self.page == Page::Clipboard
    }

    pub fn show_history(&mut self, g: &VelorAppState, i: &I18nService) {
        self.navigate(Page::Clipboard, g, i);
    }

    pub(super) fn history_action(
        &mut self,
        target: Target,
        g: &mut VelorAppState,
        i: &I18nService,
    ) {
        if self.clips.revision != g.history.revision() && !matches!(target, Target::History(_)) {
            return;
        }
        match target {
            Target::History(id) => {
                if g.history.copy(id) {
                    self.request_close();
                } else {
                    self.notice = Some(i.text("clip-failed"));
                }
            }
            Target::DisableHistory | Target::ClearHistory => {
                if self.clips.confirm.as_ref() != Some(&target) {
                    self.clips.confirm = Some(target);
                    self.notice = Some(i.text("clip-confirm"));
                    return;
                }
                if target == Target::DisableHistory {
                    g.config.clipboard_history = false;
                    g.config_dirty = true;
                    g.history.sync(false);
                    self.request_close();
                } else {
                    g.history.clear();
                }
                self.show_history(g, i);
            }
            Target::Page(Page::Home) => self.navigate(Page::Home, g, i),
            _ => {}
        }
    }

    pub(super) fn preview(&mut self, g: &VelorAppState, i: &I18nService) -> bool {
        let Some(entry) = self.entry(self.selected) else {
            return false;
        };
        if !allow_space(&self.query, self.explicit_selection, &entry.title) {
            return false;
        }
        match entry.target.clone() {
            Target::Path(path) | Target::Recent(path)
                if std::path::Path::new(&path).is_absolute() =>
            {
                self.quick.open(&path)
            }
            Target::History(id) => {
                let Some(e) = g.history.entries().iter().find(|item| item.id == id) else {
                    return false;
                };
                match &e.content {
                    Content::Text(text) => self.quick.open_text(
                        &i.text(if e.is_link() {
                            "clip-link"
                        } else {
                            "clip-text"
                        }),
                        text,
                    ),
                    Content::Image {
                        width,
                        height,
                        rgba,
                    } => self
                        .quick
                        .open_rgba(&i.text("clip-image"), *width, *height, rgba),
                }
            }
            _ => return false,
        }
        self.notice = None;
        true
    }

    // Keep all thumbnails in the private popup cache. A history revision, lock
    // or page change drops them. Never use file names or text as atlas keys.
    pub(super) fn clip_icons(
        &mut self,
        g: &VelorAppState,
        ctx: &RenderContext,
    ) -> Vec<(usize, String)> {
        let mut icons = Vec::new();
        for row in 0..self.visible_count() {
            if SPOT_EMPTY_H_DIP + 41. + row as f32 * SPOT_ROW_H_DIP > self.height_spring.value {
                break;
            }
            let Some(Target::History(id)) = self.entry_at_row(row).map(|e| &e.target) else {
                continue;
            };
            let key = id.to_string();
            if self.clips.atlas.get(&key).is_none() {
                let Some(Content::Image {
                    width,
                    height,
                    rgba,
                }) = g
                    .history
                    .entries()
                    .iter()
                    .find(|e| e.id == *id)
                    .map(|e| &e.content)
                else {
                    continue;
                };
                let mut thumb = thumbnail(*width, *height, rgba);
                win_platform::image_decode::apply_rounded_rect_mask(&mut thumb, 64, 64, 15.);
                let _ = self
                    .clips
                    .atlas
                    .get_or_upload(&ctx.gpu.device, &key, 64, 64, &thumb);
            }
            icons.push((row, key));
        }
        icons
    }
}

fn thumbnail(w: u32, h: u32, pixels: &[u8]) -> Vec<u8> {
    let side = w.min(h);
    let mut data = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64 {
        for x in 0..64 {
            let pos = (((h - side) / 2 + y * side / 64) * w + (w - side) / 2 + x * side / 64)
                as usize
                * 4;
            data.extend_from_slice(&pixels[pos..pos + 4]);
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn space_preserves_multiword_queries_until_selection() {
        assert!(!allow_space("Договор", false, "Договор аренды.pdf"));
        assert!(allow_space("Договор", true, "Договор аренды.pdf"));
        assert!(allow_space("фото.png", false, "Фото.png"));
        assert!(allow_space("", false, "photo"));
    }
    #[test]
    fn row_labels_are_bounded_and_do_not_leak_paths_to_icon_workers() {
        let e = Entry {
            id: 32,
            content: Content::Text("A\nБ\u{202e}".repeat(500)),
        };
        let r = clip(&e, &I18nService::new("ru", None));
        assert!(r.title.chars().count() <= 47 && !r.title.contains(['\n', '\u{202e}']));
        assert!(r.icon_path.is_none());
        assert!(matches!(r.target, Target::History(32)));
        assert_eq!(
            thumbnail(1, 1, &[8, 12, 35, 255]),
            [8, 12, 35, 255].repeat(4096)
        );
    }
}
