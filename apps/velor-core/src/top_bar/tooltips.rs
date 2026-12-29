use super::*;
impl TopBarController {
    pub(super) fn sync_tooltips(&mut self) {
        let Some(tips) = &mut self.tips else {
            return;
        };
        let items = [
            TopZone::Notifications,
            TopZone::Desktops,
            TopZone::Widget,
            TopZone::Search,
            TopZone::ControlCenter,
        ]
        .into_iter()
        .zip(&self.tip_labels)
        .filter_map(|(zone, label)| {
            let (_, left, right) = self.zones.iter().find(|z| z.0 == zone)?;
            Some((
                PhysicalRect {
                    left: (left * self.scale) as i32,
                    top: 0,
                    right: (right * self.scale) as i32,
                    bottom: self.bounds.height(),
                },
                label.clone(),
            ))
        })
        .collect();
        tips.sync(items);
    }
}
