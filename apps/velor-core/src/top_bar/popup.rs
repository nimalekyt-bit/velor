use super::*;
impl TopBarController {
    pub(super) fn tick_popup(
        &mut self,
        dt: f32,
        g: &mut VelorAppState,
        rctx: &mut RenderContext,
        locale: &I18nService,
        actions: &mut Vec<TopBarAction>,
    ) {
        if self.popup.is_none()
            && self.island.expanded()
            && let Some(mon) = g.monitors.iter().find(|m| m.id == self.monitor).cloned()
            && let Some([x, y, w, h]) = self.island.rect()
        {
            let anchor = PhysicalRect {
                left: self.bounds.left + x as i32,
                top: self.bounds.top + y as i32,
                right: self.bounds.left + (x + w) as i32,
                bottom: self.bounds.top + (y + h) as i32,
            };
            self.popup =
                crate::island_popup::IslandPopup::open(&mon, anchor, &self.island, g, rctx).ok();
        }
        if let Some(popup) = &mut self.popup {
            let (done, outputs) = popup.tick(&mut self.island, dt, Instant::now(), g, rctx, locale);
            if outputs {
                actions.push(TopBarAction::ShowOutputs);
            }
            if done {
                self.popup = None;
            }
        }
    }
}
