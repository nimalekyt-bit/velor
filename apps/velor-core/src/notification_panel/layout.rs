use super::*;

pub(super) const MIN_H: f32 = 272.;
pub(super) const MAX_H: f32 = 588.;
pub(super) const LIST_Y: f32 = 178.;
pub(super) const ROW_H: f32 = 74.;
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Layout {
    pub height: f32,
    pub rows: usize,
}
impl Layout {
    pub fn new(snapshot: &Snapshot) -> Self {
        let rows = if snapshot.access == Access::Allowed {
            snapshot.entries.len().min(ROWS)
        } else {
            0
        };
        Self {
            height: if rows == 0 {
                MIN_H
            } else {
                (244. + rows as f32 * ROW_H).min(MAX_H)
            },
            rows,
        }
    }
    pub fn footer(self) -> f32 {
        self.height - 46.
    }
    pub fn hit(self, x: f32, y: f32) -> Option<usize> {
        if !(12.0..W - 12.).contains(&x) {
            return None;
        }
        if (50.0..90.).contains(&y) {
            Some(0)
        } else if (96.0..136.).contains(&y) {
            Some(1)
        } else if (self.footer()..self.footer() + 34.).contains(&y) {
            if x < W / 2. - 4. {
                Some(2)
            } else if x >= W / 2. + 4. {
                Some(3)
            } else {
                None
            }
        } else {
            None
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn entry() -> tray_widgets::notifications::Entry {
        tray_widgets::notifications::Entry {
            id: 1,
            app: "App".into(),
            title: "Title".into(),
            body: "Message".into(),
            stamp: 0,
        }
    }
    #[test]
    fn unavailable_and_empty_history_remain_compact_even_with_stale_entries() {
        for access in [
            Access::Loading,
            Access::NoIdentity,
            Access::Denied,
            Access::Unavailable,
            Access::Unspecified,
        ] {
            let layout = Layout::new(&Snapshot {
                access,
                entries: vec![entry(); 8],
                ..Default::default()
            });
            assert_eq!(
                layout,
                Layout {
                    height: MIN_H,
                    rows: 0
                }
            );
        }
        assert_eq!(
            Layout::new(&Snapshot {
                access: Access::Allowed,
                ..Default::default()
            })
            .height,
            MIN_H
        );
    }
    #[test]
    fn cards_footer_and_input_stay_within_the_same_adaptive_height() {
        for count in 0..10 {
            let layout = Layout::new(&Snapshot {
                access: Access::Allowed,
                entries: vec![entry(); count],
                ..Default::default()
            });
            assert!((MIN_H..=MAX_H).contains(&layout.height));
            assert_eq!(layout.hit(30., 70.), Some(0));
            assert_eq!(layout.hit(30., 110.), Some(1));
            assert_eq!(layout.hit(30., layout.footer() + 17.), Some(2));
            assert_eq!(layout.hit(300., layout.footer() + 17.), Some(3));
            assert_eq!(layout.hit(W / 2., layout.footer() + 17.), None);
            if layout.rows > 0 {
                assert!(LIST_Y + layout.rows as f32 * ROW_H <= layout.footer());
            }
            assert_eq!(layout.hit(20., layout.height + 1.), None);
        }
    }
}
