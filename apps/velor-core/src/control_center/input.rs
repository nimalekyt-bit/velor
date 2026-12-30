use super::*;
use panel::{MIX_W, MIX_X, SOUND_W, SOUND_X};

#[derive(PartialEq, Eq, Debug)]
pub(super) enum Press {
    Main(usize),
    Device(Page, String),
    Detail(Page, usize),
    Back,
    Footer(Page),
    Mute,
    Louder,
}

fn hit(panel: &Panel, devices: &Devices, bubble: usize, x: f32, y: f32) -> Option<Press> {
    if panel.expanded() && bubble == 7 {
        if hit_circle(x, y, 319., 275., 17.) {
            return Some(Press::Back);
        }
        if panel.footer_contains(devices.rows(panel.page), x, y) {
            return Some(Press::Footer(panel.page));
        }
        let idx = panel.row(x, y, devices.rows(panel.page))?;
        return Some(if let Some(item) = devices.list(panel.page).get(idx) {
            Press::Device(panel.page, item.id.clone())
        } else {
            Press::Detail(panel.page, idx)
        });
    }
    let action = panel::main_action(bubble, x, y);
    Some(match action {
        8 if (355. ..381.).contains(&y) && x < SOUND_X - 7. => Press::Mute,
        8 if (355. ..381.).contains(&y) && x > SOUND_X + SOUND_W + 7. => Press::Louder,
        _ => Press::Main(action),
    })
}

impl ControlCenterPopup {
    pub(super) fn handle_event(
        &mut self,
        ev: HostWindowEvent,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
    ) {
        let scale = self.scale;
        let dip = |p: i32| p as f32 / scale - FLOATING_SHADOW_PAD;
        match ev {
            HostWindowEvent::LeftDown(px, py) => {
                let (x, y) = (dip(px), dip(py));
                self.pressed_bubble = hit_cc_bubble(x, y, self.card_bottom());
                self.pressed_target = self
                    .pressed_bubble
                    .and_then(|b| hit(&self.panel, &self.devices, b, x, y));
                self.dragging_slider = self.slider_at(x, y);
                if let Some(target) = self.dragging_slider {
                    self.update_slider(target, x, guard);
                }
            }
            HostWindowEvent::CursorMoved(px, py) => {
                let (x, y) = (dip(px), dip(py));
                self.cursor_local = Some((x, y));
                self.hover_bubble = hit_cc_bubble(x, y, self.card_bottom());
                self.panel.focus = if self.panel.expanded() {
                    self.panel
                        .row(x, y, self.devices.rows(self.panel.page))
                        .map(|idx| idx + 1)
                } else {
                    None
                };
                if let Some(target) = self.dragging_slider {
                    self.update_slider(target, x, guard);
                }
            }
            HostWindowEvent::CursorLeft => {
                self.cursor_local = None;
                self.hover_bubble = None;
                self.pressed_bubble = None;
                self.pressed_target = None;
                self.panel.focus = None;
                if matches!(self.dragging_slider.take(), Some(SliderTarget::Mixer(_))) {
                    self.queue(Job::Mixer);
                }
            }
            HostWindowEvent::LeftClick(px, py) => {
                let (x, y) = (dip(px), dip(py));
                self.pressed_bubble = None;
                let pressed = self.pressed_target.take();
                if let Some(target) = self.dragging_slider.take() {
                    self.update_slider(target, x, guard);
                    if let SliderTarget::Mixer(idx) = target
                        && let Some(app) = self.devices.sessions.get(idx)
                    {
                        self.queue(Job::SetLevel(app.clone(), app.volume));
                    }
                    return;
                }
                if let Some(bubble) = hit_cc_bubble(x, y, self.card_bottom())
                    && pressed.is_some()
                    && pressed == hit(&self.panel, &self.devices, bubble, x, y)
                {
                    if self.panel.expanded() && bubble == 7 {
                        self.detail_click(x, y);
                    } else {
                        self.main_click(panel::main_action(bubble, x, y), x, y, guard, theme);
                    }
                }
            }
            HostWindowEvent::RightClick {
                local_x, local_y, ..
            } => match hit_cc_bubble(dip(local_x), dip(local_y), self.card_bottom()) {
                Some(8) => self.apply_audio(toggle_master_mute()),
                Some(9) => self.settings("ms-settings:network-proxy"),
                _ => {
                    self.request_close();
                    win_platform::window_tracker::open_quick_settings();
                }
            },
            HostWindowEvent::MouseWheel { delta, .. } => self.wheel(delta),
            HostWindowEvent::KeyChar(' ') => self.handle_key(32, guard, theme),
            HostWindowEvent::KeyDown(key) => self.handle_key(key, guard, theme),
            ref event if crate::popup_host::dismiss(event) => self.request_close(),
            _ => {}
        }
    }

    fn slider_at(&self, x: f32, y: f32) -> Option<SliderTarget> {
        if self.panel.expanded() {
            if self.panel.page == Page::Mixer
                && (MIX_X - 6. ..=MIX_X + MIX_W + 6.).contains(&x)
                && (y - panel::LIST_Y).rem_euclid(panel::ROW_H) >= 16.
            {
                return self
                    .panel
                    .row(x, y, self.devices.sessions.len())
                    .map(SliderTarget::Mixer);
            }
            return None;
        }
        if (276. ..=311.).contains(&y) && (44. ..=312.).contains(&x) {
            Some(SliderTarget::Glow)
        } else if (355. ..381.).contains(&y)
            && (SOUND_X - 7. ..=SOUND_X + SOUND_W + 7.).contains(&x)
        {
            Some(SliderTarget::Sound)
        } else {
            None
        }
    }

    pub(super) fn apply_audio(
        &mut self,
        level: Option<tray_widgets::audio_mixer::AudioEndpointSnapshot>,
    ) {
        self.audio = level;
    }

    pub(super) fn update_slider(
        &mut self,
        target: SliderTarget,
        x: f32,
        guard: &mut VelorAppState,
    ) {
        match target {
            SliderTarget::Glow => {
                let ratio = ((x - 56.) / 248.).clamp(0., 1.);
                if self.brightness.is_some() {
                    if let Some(b) = set_primary_brightness(ratio) {
                        self.brightness = Some(b);
                    }
                } else {
                    guard.config.glow_intensity = ratio * 1.5;
                    guard.config_dirty = true;
                }
            }
            SliderTarget::Sound => {
                self.apply_audio(set_master_volume(((x - SOUND_X) / SOUND_W).clamp(0., 1.)))
            }
            SliderTarget::Mixer(idx) => {
                if let Some(app) = self.devices.sessions.get_mut(idx) {
                    app.volume = ((x - MIX_X) / MIX_W).clamp(0., 1.);
                    app.muted = app.volume <= 0.005;
                }
            }
        }
    }

    pub(super) fn main_click(
        &mut self,
        action: usize,
        x: f32,
        y: f32,
        guard: &mut VelorAppState,
        theme: &mut ThemeConfig,
    ) {
        self.failed = false;
        match action {
            0 => {
                let uri = match self.devices.net_kind {
                    Some(tray_widgets::network::ConnectionKind::Ethernet) => {
                        "ms-settings:network-ethernet"
                    }
                    _ => "ms-settings:network-wifi",
                };
                self.settings(uri);
            }
            1 => {
                guard.config.game_guard.enabled = !guard.config.game_guard.enabled;
                guard.config_dirty = true;
            }
            2 => toggle_replace_taskbar(guard),
            3 => handle_studio_click(x, y, self.now_playing.is_some(), guard, theme),
            4 if win_platform::desktop_icons::toggle_desktop_icons() => {
                self.desktop_hidden = !self.desktop_hidden
            }
            5 => {
                guard.config.smart_autohide = !guard.config.smart_autohide;
                guard.config_dirty = true;
            }
            6 => {
                guard.config.window_previews_enabled = !guard.config.window_previews_enabled;
                guard.config_dirty = true;
            }
            8 if (355. ..381.).contains(&y) && x < SOUND_X - 7. => {
                self.apply_audio(toggle_master_mute())
            }
            8 if (355. ..381.).contains(&y) && x > SOUND_X + SOUND_W + 7. => {
                self.apply_audio(adjust_master_volume(0.05))
            }
            8 => self.show_outputs(),
            9 => self.show(Page::Inputs),
            10 => self.show(Page::Mixer),
            11 => self.show(Page::Bluetooth),
            12 => {
                if let Some(proxy) = self.devices.proxy.filter(|p| p.configured) {
                    self.queue(Job::SetProxy(!proxy.enabled));
                } else {
                    self.settings("ms-settings:network-proxy");
                }
            }
            13 => self.settings("ms-settings:network-vpn"),
            14 => {
                guard.open_settings_requested = true;
                self.request_close();
            }
            15 => {
                guard.toggle_tray_requested = Some(-1);
                self.request_close();
            }
            16 => {
                win_platform::window_tracker::open_terminal();
                self.request_close();
            }
            17 => {
                win_platform::window_tracker::minimize_all_windows();
                self.request_close();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tray_widgets::audio_mixer::Endpoint;
    #[test]
    fn releasing_over_proxy_or_a_different_device_cancels_the_press() {
        let mut p = Panel::default();
        let mut d = Devices::default();
        let proxy = hit(&p, &d, 9, 213., 462.);
        assert_eq!(proxy, Some(Press::Main(12)));
        for other in [85., 295.] {
            assert_ne!(proxy, hit(&p, &d, 9, other, 462.));
        }
        p.page = Page::Outputs;
        d.outputs = ["a", "b"]
            .map(|id| Endpoint {
                id: id.into(),
                name: "USB".into(),
                selected: false,
            })
            .to_vec();
        let pressed = hit(&p, &d, 7, 71., 313.);
        assert_ne!(pressed, hit(&p, &d, 7, 71., 353.));
        d.outputs.swap(0, 1);
        assert_ne!(pressed, hit(&p, &d, 7, 71., 313.));
        assert_ne!(pressed, hit(&p, &d, 7, 71., 547.));
    }
}
