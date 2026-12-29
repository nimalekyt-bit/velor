//! RAM only. Store full payloads here, never in settings, search indexes
//! or diagnostics. A fresh subscription cannot receive a stale worker reply.
pub use win_platform::clipboard::Content;
use win_platform::clipboard::Watch;

const COUNT: usize = 25;
const BUDGET: usize = 24 * 1024 * 1024;

pub struct Entry {
    pub id: u64,
    pub content: Content,
}

impl Entry {
    pub fn is_link(&self) -> bool {
        let Content::Text(text) = &self.content else {
            return false;
        };
        let Some((scheme, rest)) = text.trim().split_once("://") else {
            return false;
        };
        (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
            && !rest.is_empty()
            && !rest.starts_with(['/', '?', '#'])
            && !rest.contains(char::is_whitespace)
    }

    fn size(&self) -> usize {
        match &self.content {
            Content::Text(s) => s.capacity(),
            Content::Image { rgba, .. } => rgba.capacity(),
        }
    }
}

#[derive(Default)]
pub struct History {
    watch: Option<Watch>,
    enabled: bool,
    available: bool,
    entries: Vec<Entry>,
    revision: u64,
}

impl History {
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn available(&self) -> bool {
        self.available
    }

    pub fn copy(&self, id: u64) -> bool {
        self.entries
            .iter()
            .find(|e| e.id == id)
            .is_some_and(|e| e.content.restore())
    }

    pub fn clear(&mut self) {
        // Cancel queued or in-progress reads as well as stored entries.
        // The new listener ignores content that predates its registration.
        self.watch = None;
        self.entries.clear();
        self.available = false;
        self.revision = self.revision.wrapping_add(1);
        if self.enabled {
            self.watch = Watch::start();
        }
    }

    pub fn sync(&mut self, enabled: bool) -> bool {
        let previous = self.revision;
        if self.enabled != enabled || (!enabled && self.available) {
            self.enabled = enabled;
            self.clear();
        }
        if let Some(watch) = &self.watch {
            let ready = watch.available();
            if ready != self.available {
                self.available = ready;
                self.revision = self.revision.wrapping_add(1);
                if !ready {
                    self.entries.clear();
                }
            }
            if ready && let Some(next) = watch.take() {
                self.insert(next);
            }
        }
        previous != self.revision
    }

    fn insert(&mut self, content: Content) {
        let previous = self.entries.iter().position(|e| e.content == content);
        if previous == Some(0) {
            return;
        }
        self.revision = self.revision.wrapping_add(1);
        let entry = if let Some(index) = previous {
            self.entries.remove(index)
        } else {
            Entry {
                id: self.revision,
                content,
            }
        };
        self.entries.insert(0, entry);
        self.entries.truncate(COUNT);
        let mut bytes: usize = self.entries.iter().map(Entry::size).sum();
        while bytes > BUDGET {
            let Some(oldest) = self.entries.pop() else {
                break;
            };
            bytes -= oldest.size();
        }
    }

    #[cfg(test)]
    pub fn seed(&mut self, content: Content) {
        assert!(self.watch.is_none());
        self.available = true;
        self.insert(content);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_is_disabled_and_does_no_work_until_opt_in() {
        fn assert_send<T: Send>() {}
        assert_send::<History>();
        let mut h = History::default();
        assert!(!h.sync(false));
        assert!(!h.available());
        assert!(h.watch.is_none());
        assert_eq!(h.revision(), 0);
    }

    #[test]
    fn repeated_copies_keep_identity_and_old_rows_cannot_target_new_data() {
        let mut h = History::default();
        h.seed(Content::Text("HTTPS://velor.test/doc".into()));
        let old = h.entries()[0].id;
        assert!(h.entries()[0].is_link());
        h.seed(Content::Text("HTTPS://velor.test/doc".into()));
        assert_eq!(h.revision(), old);
        h.seed(Content::Text("https://example.com is text".into()));
        assert!(!h.entries()[0].is_link());
        h.seed(Content::Text("HTTPS://velor.test/doc".into()));
        assert_eq!(h.entries()[0].id, old);
        assert_eq!(h.entries().len(), 2);
        h.clear();
        assert!(h.entries().is_empty());
        h.seed(Content::Text("other".into()));
        assert_ne!(h.entries()[0].id, old);
        assert!(!h.copy(old));
        assert!(h.sync(false));
        assert!(h.entries().is_empty());
        assert!(!h.available());
    }

    #[test]
    fn newest_entries_fit_both_limits() {
        let mut h = History::default();
        for n in 0..COUNT + 4 {
            h.seed(Content::Text(n.to_string()));
        }
        assert_eq!(h.entries().len(), COUNT);
        for n in 0..2 {
            h.seed(Content::Image {
                width: 2048,
                height: 2048,
                rgba: vec![n; 16 * 1024 * 1024],
            });
        }
        assert_eq!(h.entries().len(), 1);
        assert!(!h.entries()[0].is_link());
        assert!(h.entries()[0].size() <= BUDGET);
    }
}
