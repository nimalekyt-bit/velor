use super::*;
impl TopBarController {
    pub(super) fn build_header_cmds(
        &self,
        s: f32,
        sw: f32,
        sh: f32,
        fg: [f32; 4],
        rim: [f32; 4],
    ) -> Vec<OverlayDrawCmd> {
        let mut cmds = Vec::with_capacity(self.zones.len() * 3 + 6);
        let hovered_pill = self.hover_pill.current();
        let mut labels = Vec::with_capacity(3);
        for (zone, txt) in [
            (TopZone::File, self.file_label.as_str()),
            (TopZone::View, self.view_label.as_str()),
            (TopZone::Windows, self.win_label.as_str()),
        ] {
            if let Some((_, x1, x2)) = self.zones.iter().find(|(z, _, _)| *z == zone) {
                labels.push((*x1, *x2, txt));
            }
        }
        push_top_bar_header(
            s,
            sw,
            sh,
            BAR_HEIGHT_DIP,
            fg,
            rim,
            &self.active_app,
            hovered_pill,
            &labels,
            &mut cmds,
        );
        cmds
    }
}
