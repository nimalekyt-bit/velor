use core_types::Point;

use crate::layout::LayoutItemRect;

#[must_use]
pub fn hit_test_items(items: &[LayoutItemRect], cursor: Point) -> Option<usize> {
    items
        .iter()
        .find(|item| item.rect.contains(cursor))
        .map(|item| item.index)
}
