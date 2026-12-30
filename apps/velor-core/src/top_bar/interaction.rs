use super::*;
use tray_widgets::media_smtc;
fn send(action: Action) {
    match action {
        Action::Previous => media_smtc::send_media_prev(),
        Action::PlayPause => media_smtc::send_media_play_pause(),
        Action::Next => media_smtc::send_media_next(),
    }
}
impl TopBarController {
    pub(super) fn handle_event(
        &mut self,
        ev: HostWindowEvent,
        actions: &mut Vec<TopBarAction>,
        i18n: &I18nService,
        cfg: &config::VelorConfig,
    ) {
        match ev {
            HostWindowEvent::CursorMoved(px, py) => {
                self.island.set_pointer_hover(px as f32, py as f32);
                let lx = px as f32 / self.scale;
                let next = self
                    .zones
                    .iter()
                    .find(|(_, x1, x2)| lx >= *x1 && lx <= *x2)
                    .map(|(z, _, _)| *z);
                if next != self.hovered {
                    self.hovered = next;
                    let b = next.and_then(|hz| {
                        self.zones
                            .iter()
                            .find(|(z, _, _)| *z == hz)
                            .map(|(_, x1, x2)| (*x1, *x2))
                    });
                    self.hover_pill.set_target(b);
                    self.needs_redraw = true;
                }
            }
            HostWindowEvent::CursorLeft => {
                self.island_drag_x = None;
                self.island.set_hovered(false);
                if self.hovered.take().is_some() {
                    self.hover_pill.set_target(None);
                    self.needs_redraw = true;
                }
            }
            HostWindowEvent::LeftDown(px, py) => {
                self.island_drag_x = self.island.hit(px as f32, py as f32).then_some(px as f32);
            }
            HostWindowEvent::LeftClick(px, py) => self.on_left_click(px, py, actions, i18n),
            HostWindowEvent::MiddleClick(px, py) => {
                if self.island.hit(px as f32, py as f32) && self.island.swap_activities() {
                    self.needs_redraw = true;
                }
            }
            HostWindowEvent::RightClick {
                local_x,
                local_y,
                screen_x,
                screen_y,
            } => {
                if self.island.hit(local_x as f32, local_y as f32) {
                    if let Some(action) = self.island.right_click(local_x as f32, local_y as f32) {
                        send(action);
                    }
                    self.needs_redraw = true;
                } else {
                    actions.push(TopBarAction::OpenDockMenu(screen_x, screen_y + 4));
                }
            }
            HostWindowEvent::MouseWheel { x, y, delta } => self.on_wheel(x, y, delta, cfg),
            _ => {}
        }
    }

    fn on_left_click(
        &mut self,
        px: i32,
        py: i32,
        actions: &mut Vec<TopBarAction>,
        i18n: &I18nService,
    ) {
        let drag_dx = self
            .island_drag_x
            .take()
            .map(|start| (px as f32 - start).abs())
            .unwrap_or(0.);
        if drag_dx >= 18. * self.scale && self.island.swap_activities() {
            self.needs_redraw = true;
            return;
        }
        if self.island.hit(px as f32, py as f32) {
            if let Some(action) = self.island.click(px as f32, py as f32, Instant::now()) {
                send(action);
            }
            self.needs_redraw = true;
            actions.push(TopBarAction::DismissPopups);
            return;
        }
        self.island.set_expanded(false);
        let lx = px as f32 / self.scale;
        if let Some((zone, x1, x2)) = self
            .zones
            .iter()
            .find(|(_, x1, x2)| lx >= *x1 && lx <= *x2)
            .copied()
        {
            self.handle_zone_click(zone, x1, x2, actions, i18n);
        } else {
            actions.push(TopBarAction::DismissPopups);
        }
    }

    fn on_wheel(&mut self, x: i32, y: i32, delta: i16, cfg: &config::VelorConfig) {
        if x < 0 || y < 0 || x >= self.bounds.width() || y >= self.bounds.height() {
            return;
        }
        if self.island.is_timer_at(x as f32, y as f32) {
            let step = if delta > 0 { 60 } else { -60 };
            self.island.adjust_timer(step, Instant::now());
            self.needs_redraw = true;
            return;
        }
        let pill = self.island.hit(x as f32, y as f32);
        let mut desktop_cfg;
        let cfg = if self.zones.iter().any(|(z, l, r)| {
            *z == TopZone::Desktops && (*l..=*r).contains(&(x as f32 / self.scale))
        }) {
            desktop_cfg = cfg.clone();
            desktop_cfg.top_bar_wheel = config::schema::BarWheel::Desktops;
            &desktop_cfg
        } else {
            cfg
        };
        let Some(action) = self.wheel.take(cfg, pill, delta, Instant::now()) else {
            return;
        };
        match action {
            wheel::Step::Volume(change) => {
                if let Some(audio) = adjust_master_volume(change) {
                    self.volume_notice(audio);
                }
            }
            wheel::Step::Desktop(previous) => {
                win_platform::window_tracker::switch_desktop(previous)
            }
            wheel::Step::Track(previous) if self.island.media().is_some() => send(if previous {
                Action::Previous
            } else {
                Action::Next
            }),
            _ => {}
        }
    }
    fn handle_zone_click(
        &mut self,
        zone: TopZone,
        x1_dip: f32,
        x2_dip: f32,
        actions: &mut Vec<TopBarAction>,
        i18n: &I18nService,
    ) {
        let sx = self.bounds.left + (x1_dip * self.scale) as i32;
        let sy = self.bounds.bottom + 4;
        match zone {
            TopZone::System | TopZone::File | TopZone::View | TopZone::Windows => {
                actions.push(TopBarAction::OpenMenu(zone, sx, sy));
            }
            TopZone::Tray => {
                let cx = self.bounds.left + ((x1_dip + x2_dip) * 0.5 * self.scale) as i32;
                actions.push(TopBarAction::ToggleTray(cx));
            }
            TopZone::Search => actions.push(TopBarAction::ToggleSpotlight),
            TopZone::Keyboard => {
                actions.push(TopBarAction::DismissPopups);
                if let Some(next_tag) = cycle_keyboard_layout() {
                    self.island
                        .notify(Notice::Layout(next_tag.clone()), Instant::now());
                    self.layout_tag = next_tag;
                    self.compute_zones();
                    self.last_poll = Instant::now();
                    self.needs_redraw = true;
                } else {
                    self.poll_widgets(i18n);
                }
            }
            TopZone::Volume | TopZone::ControlCenter | TopZone::Network | TopZone::Battery => {
                actions.push(TopBarAction::ToggleControlCenter);
            }
            TopZone::Clock => actions.push(TopBarAction::ToggleCalendar),
            TopZone::Notifications => actions.push(TopBarAction::ToggleNotifications),
            TopZone::Widget => actions.push(TopBarAction::OpenSettings),
            TopZone::Desktops => {
                win_platform::virtual_desktop::show_task_view();
            }
        }
    }
}
