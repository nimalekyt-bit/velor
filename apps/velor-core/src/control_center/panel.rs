use super::*;
use tray_widgets::audio_mixer::Flow;

pub(super) const ROWS: usize = 6;
pub(super) const LIST_Y: f32 = 298.;
pub(super) const ROW_H: f32 = 40.;
pub(super) const FOOTER_H: f32 = 38.;
pub(super) const MIX_X: f32 = 66.;
pub(super) const MIX_W: f32 = 250.;
pub(super) const PROXY_LEFT: f32 = 151.;
pub(super) const VPN_LEFT: f32 = 260.;
pub(super) const SOUND_X: f32 = 54.;
pub(super) const SOUND_W: f32 = 244.;

#[derive(Default, Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum Page {
    #[default]
    Main,
    Outputs,
    Inputs,
    Mixer,
    Bluetooth,
}

#[derive(Default)]
pub(super) struct Panel {
    pub page: Page,
    pub offset: usize,
    pub focus: Option<usize>,
    partial: i32,
}

impl Panel {
    pub fn expanded(&self) -> bool {
        self.page != Page::Main
    }
    pub fn footer_top(&self, total: usize) -> f32 {
        LIST_Y + ROW_H * total.clamp(1, ROWS) as f32
    }

    pub fn footer_contains(&self, total: usize, x: f32, y: f32) -> bool {
        let top = self.footer_top(total);
        (26.0..=332.).contains(&x) && (top..top + FOOTER_H).contains(&y)
    }

    pub fn bottom(&self, total: usize) -> Option<f32> {
        self.expanded().then(|| self.footer_top(total) + FOOTER_H)
    }

    pub fn clamp(&mut self, total: usize) {
        self.offset = self.offset.min(total.saturating_sub(ROWS));
        if self.expanded() {
            self.focus = self.focus.map(|n| n.min(total + 1));
        }
    }

    fn scroll(&mut self, delta: i16, total: usize) {
        self.partial += i32::from(delta);
        let steps = self.partial / 120;
        self.partial %= 120;
        if steps != 0 {
            self.offset = self.offset.saturating_add_signed(-(steps as isize));
            self.clamp(total);
            self.focus = None;
        }
    }

    fn navigate(&mut self, key: u16, count: usize) {
        let limit = if self.expanded() { count + 2 } else { 18 };
        let Some(next) = crate::popup_host::navigate(key, self.focus, limit, 1) else {
            return;
        };
        self.focus = Some(next);
        if self.expanded() && next > 0 && next <= count {
            self.offset = self.offset.min(next - 1).max(next.saturating_sub(ROWS));
        }
    }

    pub fn row(&self, x: f32, y: f32, total: usize) -> Option<usize> {
        if !self.expanded()
            || !(23.0..=335.0).contains(&x)
            || !(LIST_Y..LIST_Y + ROW_H * ROWS as f32).contains(&y)
        {
            return None;
        }
        let idx = self.offset + ((y - LIST_Y) / ROW_H) as usize;
        (idx < total).then_some(idx)
    }
}

pub(super) fn main_action(bubble: usize, x: f32, y: f32) -> usize {
    match bubble {
        8 if x >= 249. && y >= 381. => 10,
        8 if y >= 381. => 9,
        9 if x >= VPN_LEFT => 13,
        9 if x >= PROXY_LEFT => 12,
        9 => 11,
        10..=13 => bubble + 4,
        _ => bubble,
    }
}

pub(super) fn main_bubble(action: usize) -> usize {
    match action {
        8..=10 => 8,
        11..=13 => 9,
        14..=17 => action - 4,
        _ => action,
    }
}

impl ControlCenterPopup {
    pub(super) fn card_bottom(&self) -> Option<f32> {
        self.panel.bottom(self.devices.rows(self.panel.page))
    }

    pub fn show_outputs(&mut self) {
        self.show(Page::Outputs);
    }

    pub(super) fn show(&mut self, page: Page) {
        self.panel = Panel {
            page,
            ..Panel::default()
        };
        self.hover_bubble = None;
        self.dragging_slider = None;
        self.failed = false;
        self.needs_redraw = true;
        match page {
            Page::Mixer => self.queue(Job::Mixer),
            Page::Outputs | Page::Inputs if self.devices.audio_ready => self.queue(Job::Audio),
            Page::Bluetooth if self.devices.network_ready => self.queue(Job::Connect),
            _ => {}
        }
    }
    pub(super) fn settings(&mut self, uri: &'static str) {
        if win_platform::window_tracker::launch_path(uri) {
            self.request_close();
        } else {
            self.failed = true;
        }
    }

    fn footer(&mut self) {
        self.settings(match self.panel.page {
            Page::Bluetooth => "ms-settings:bluetooth",
            Page::Mixer => "ms-settings:apps-volume",
            _ => "ms-settings:sound",
        });
    }

    fn choose(&mut self, idx: usize) {
        let page = self.panel.page;
        match page {
            Page::Outputs | Page::Inputs => {
                if let Some(item) = self.devices.list(page).get(idx) {
                    let flow = if page == Page::Outputs {
                        Flow::Output
                    } else {
                        Flow::Input
                    };
                    let id = item.id.clone();
                    self.show(Page::Main);
                    self.queue(Job::Select(flow, id));
                }
            }
            Page::Bluetooth => self.footer(),
            _ => {}
        }
    }

    pub(super) fn detail_click(&mut self, x: f32, y: f32) {
        if hit_circle(x, y, 319., 275., 17.) {
            self.show(Page::Main);
        } else if self
            .panel
            .footer_contains(self.devices.rows(self.panel.page), x, y)
        {
            self.footer();
        } else if let Some(idx) = self.panel.row(x, y, self.devices.rows(self.panel.page)) {
            self.choose(idx);
        }
    }

    pub(super) fn wheel(&mut self, delta: i16) {
        if self.panel.expanded() {
            if self.dragging_slider.is_none() {
                self.panel.scroll(delta, self.devices.rows(self.panel.page));
            }
        } else if delta != 0 {
            self.apply_audio(adjust_master_volume(if delta > 0 { 0.05 } else { -0.05 }));
        }
    }

    pub(super) fn handle_key(
        &mut self,
        key: u16,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
    ) {
        let page = self.panel.page;
        let count = self.devices.rows(page);
        if key == 27 || key == 8 && self.panel.expanded() {
            if self.panel.expanded() {
                self.show(Page::Main);
            } else {
                self.request_close();
            }
            return;
        }
        if let Some(index) = self.panel.focus {
            if matches!(key, 37 | 39) {
                let delta = if key == 37 { -0.05 } else { 0.05 };
                match (page, index) {
                    (Page::Mixer, n) if n > 0 && n <= count => {
                        let app = &self.devices.sessions[n - 1];
                        self.queue(Job::SetLevel(
                            app.clone(),
                            (app.volume + delta).clamp(0., 1.),
                        ));
                        return;
                    }
                    (Page::Main, 8) => {
                        self.apply_audio(adjust_master_volume(delta));
                        return;
                    }
                    (Page::Main, 7) => {
                        let value = self.brightness.unwrap_or(guard.config.glow_intensity / 1.5);
                        self.update_slider(SliderTarget::Glow, 56. + (value + delta) * 248., guard);
                        return;
                    }
                    _ => {}
                }
            }
            if matches!(key, 13 | 32) {
                if self.panel.expanded() {
                    if index == 0 {
                        self.show(Page::Main);
                    } else if index > count {
                        self.footer();
                    } else {
                        self.choose(index - 1);
                    }
                } else {
                    self.main_click(index, 267., 134., guard, theme);
                }
                return;
            }
        }
        self.panel.navigate(key, count);
        self.hover_bubble = self.panel.focus.map(|n| {
            if self.panel.expanded() {
                7
            } else {
                main_bubble(n)
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn card_and_footer_follow_the_visible_rows_at_every_scale() {
        let mut panel = Panel::default();
        assert_eq!(panel.bottom(3), None);
        for page in [Page::Outputs, Page::Inputs, Page::Bluetooth, Page::Mixer] {
            panel.page = page;
            for (count, visible) in [(0, 1_usize), (1, 1), (2, 2), (3, 3), (6, 6), (24, 6)] {
                let top = panel.footer_top(count);
                let edge = panel.bottom(count).unwrap();
                assert_eq!(edge, LIST_Y + visible as f32 * ROW_H + FOOTER_H);
                assert!(edge <= CC_H_DIP);
                assert_eq!(
                    panel.row(130., top - 1., count),
                    visible.checked_sub(1).filter(|_| count > 0)
                );
                assert_eq!(panel.row(130., top, count), None);
                for scale in [1., 1.25, 1.5, 1.75, 2.] {
                    let cy = ((top + FOOTER_H / 2.) * scale).round() / scale;
                    assert!(panel.footer_contains(count, 150., cy));
                    assert!(!panel.footer_contains(count, 150., edge + 1.));
                    assert_eq!(hit_cc_bubble(150., cy, Some(edge)), Some(7));
                    assert_eq!(hit_cc_bubble(150., edge + 2., Some(edge)), None);
                }
            }
        }
    }

    #[test]
    fn panel_scroll_handles_partial_ticks_shrink_and_keyboard() {
        let mut p = Panel {
            page: Page::Mixer,
            ..Panel::default()
        };
        p.scroll(-60, 9);
        assert_eq!(p.offset, 0);
        p.scroll(-60, 9);
        assert_eq!(p.row(100., LIST_Y, 9), Some(1));
        assert_eq!(p.row(100., LIST_Y + ROW_H * ROWS as f32, 9), None);
        p.navigate(35, 9);
        p.navigate(38, 9);
        assert_eq!((p.offset, p.focus), (3, Some(9)));
        p.clamp(2);
        assert_eq!((p.offset, p.focus), (0, Some(3)));
        assert_eq!(p.row(100., LIST_Y + 2. * ROW_H, 2), None);
    }

    #[test]
    fn device_links_mixer_and_network_controls_are_distinct_at_all_dpis() {
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            for (x, y, expected) in [
                (111., 344., 8),
                (108., 399., 9),
                (292., 399., 10),
                (66., 462., 11),
                (205., 462., 12),
                (304., 462., 13),
            ] {
                let local = |v: f32| {
                    ((v + FLOATING_SHADOW_PAD) * scale).round() / scale - FLOATING_SHADOW_PAD
                };
                let (x, y) = (local(x), local(y));
                let bubble = hit_cc_bubble(x, y, None).unwrap();
                assert_eq!(main_action(bubble, x, y), expected);
                assert_eq!(main_bubble(expected), bubble);
            }
        }
    }
}
