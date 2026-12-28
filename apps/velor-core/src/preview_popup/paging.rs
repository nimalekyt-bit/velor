use super::{AppWindowEntry, WindowPreviewPopup, build_slots};
use core_types::WindowId;

pub(super) struct Pages {
    entries: Vec<AppWindowEntry>,
    capacity: usize,
    offset: usize,
    delta: i32,
}

impl Pages {
    pub(super) fn new(entries: Vec<AppWindowEntry>, capacity: usize) -> Self {
        Self {
            entries,
            capacity: capacity.clamp(1, 6),
            offset: 0,
            delta: 0,
        }
    }
    pub(super) fn visible(&self) -> &[AppWindowEntry] {
        &self.entries[self.offset..(self.offset + self.capacity).min(self.entries.len())]
    }
    pub(super) fn scroll(&mut self, delta: i16) -> bool {
        self.delta += i32::from(delta);
        let steps = self.delta / 120;
        self.delta %= 120;
        let old = self.offset;
        self.offset = self
            .offset
            .saturating_add_signed(-(steps as isize))
            .min(self.entries.len().saturating_sub(self.capacity));
        old != self.offset
    }
    pub(super) fn label(&self, index: usize, title: String) -> String {
        if self.entries.len() > self.capacity {
            format!(
                "{}/{}  ·  {title}",
                self.offset + index + 1,
                self.entries.len()
            )
        } else {
            title
        }
    }
    pub(super) fn remove(&mut self, id: WindowId) {
        self.entries.retain(|e| e.id != id);
        self.offset = self
            .offset
            .min(self.entries.len().saturating_sub(self.capacity));
    }
}

impl WindowPreviewPopup {
    pub(super) fn rebind_page(&mut self) {
        self.hovered_card = None;
        self.hovered_close = None;
        self.needs_redraw = true;
        self.slots = build_slots(self.pages.visible(), self.card_w, self.bounds, self.scale);
        if self.slots.is_empty() {
            self.closing = true;
            return;
        }
        self.sync_thumbnails(self.morph.opacity.value.clamp(0., 1.));
        for slot in &self.slots {
            slot.thumb_host.show();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reach_tenth_and_close_it_without_leaving_an_empty_slot() {
        let entries = (1..=10)
            .map(|n| AppWindowEntry {
                id: WindowId(n),
                title: "Browser".into(),
                minimized: false,
            })
            .collect();
        let mut p = Pages::new(entries, 6);
        assert!(!p.scroll(-60));
        assert!(p.scroll(-60));
        assert!(p.scroll(-480));
        assert_eq!(p.visible()[5].id, WindowId(10));
        assert!(!p.scroll(-120));
        p.remove(WindowId(10));
        assert_eq!(p.visible()[5].id, WindowId(9));
        assert!(p.scroll(360));
        assert_eq!(p.visible()[0].id, WindowId(1));
    }
}
