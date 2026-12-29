use super::{Action, Island, Page, Preset, Timer};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Control {
    Media(Action),
    ChooseTimer,
    Start(Preset),
    Toggle,
    Stop,
}
#[derive(Clone, Copy)]
pub(super) struct Button {
    pub center: f32,
    pub width: f32,
    pub control: Control,
}
impl Island {
    /// Paint and pointer dispatch share the exact same targets, including in a morph.
    pub(super) fn buttons(&self, width: f32) -> Vec<Button> {
        if !self.expanded {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(4);
        let mut add = |center, width, control| {
            out.push(Button {
                center,
                width,
                control,
            })
        };
        match self.page() {
            Page::Player if width >= 86. => {
                let size = if width >= 150. { 24. } else { 20. };
                let end = width - 6. - size / 2.;
                add(end, size, Control::ChooseTimer);
                if width >= 130. {
                    add(end - size, size, Control::Media(Action::Next));
                    add(end - 2. * size, size, Control::Media(Action::PlayPause));
                    add(end - 3. * size, size, Control::Media(Action::Previous));
                } else {
                    add(end - size, size, Control::Media(Action::PlayPause));
                }
            }
            Page::Player => add(width - 15., 20., Control::ChooseTimer),
            Page::Presets => {
                let start = if width >= 170. { 28. } else { 17. };
                let size = (width - start - 4.) / 3.;
                for (i, preset) in [Preset::Five, Preset::Fifteen, Preset::Focus]
                    .into_iter()
                    .enumerate()
                {
                    add(
                        start + (i as f32 + 0.5) * size,
                        size,
                        Control::Start(preset),
                    );
                }
            }
            Page::Timer => {
                let size = if width >= 120. { 24. } else { 17. };
                add(width - 5. - size * 0.5, size, Control::Stop);
                add(width - 5. - size * 1.5, size, Control::Toggle);
            }
            _ => {}
        }
        out
    }

    pub fn click(&mut self, x: f32, y: f32, now: Instant) -> Option<Action> {
        if !self.hit(x, y) {
            return None;
        }
        let [l, _, w, _] = self.rect()?;
        let dx = (x - l) / self.scale;
        if self.osd.take().is_some() {
            self.dirty = true;
            return None;
        }
        let control = self
            .buttons(w / self.scale)
            .into_iter()
            .find(|b| (dx - b.center).abs() <= b.width * 0.5)
            .map(|b| b.control);
        self.dirty = true;
        match control {
            Some(Control::Media(action)) => return Some(action),
            Some(Control::ChooseTimer) => self.presets = true,
            Some(Control::Start(preset)) => {
                self.timer.start(preset, now);
                self.presets = false;
            }
            Some(Control::Toggle) => self.timer.toggle(now),
            Some(Control::Stop) => {
                self.timer = Timer::default();
                self.set_expanded(false);
            }
            None if self.presets => self.presets = false,
            None => self.set_expanded(!self.expanded),
        }
        None
    }
}
