use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LWIN, VK_RWIN};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Policy {
    pub launcher: bool,
    pub slots: u8,
}

impl Policy {
    pub fn bits(self) -> u32 {
        u32::from(self.slots.min(9)) | (u32::from(self.launcher) << 4)
    }

    pub fn from_bits(bits: u32) -> Self {
        Self {
            launcher: bits & 16 != 0,
            slots: (bits & 15) as u8,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Gesture {
    // No character history. Only a possible Win tap and dock digit pairs
    // consumed by this hook need to survive between callbacks.
    candidate: Option<u16>,
    consumed: u16,
    revision: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Action {
    Pass,
    ArmMouse,
    Launcher,
    Slot(u8),
    Suppress,
}

impl Gesture {
    pub fn cancel(&mut self) {
        self.candidate = None;
    }

    pub fn armed(self) -> bool {
        self.candidate.is_some()
    }

    pub fn consume(&mut self, slot: u8) {
        self.consumed |= 1 << slot;
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn route(
        &mut self,
        revision: u32,
        vk: u16,
        down: bool,
        win_held: bool,
        modified: bool,
    ) -> Action {
        if self.revision != revision {
            self.cancel();
            self.revision = revision;
        }
        let policy = Policy::from_bits(revision);
        if vk == VK_LWIN.0 || vk == VK_RWIN.0 {
            if !down {
                return if self.candidate.take() == Some(vk) && !modified && policy.launcher {
                    Action::Launcher
                } else {
                    Action::Pass
                };
            }
            if modified || !policy.launcher {
                self.cancel();
            } else if !win_held {
                self.candidate = Some(vk);
                return Action::ArmMouse;
            } else if self.candidate != Some(vk) {
                // Both Win keys, or repeat after a chord.
                self.cancel();
            }
            return Action::Pass;
        }

        self.cancel();
        if !(0x31..=0x39).contains(&vk) {
            return Action::Pass;
        }
        let slot = (vk - 0x30) as u8;
        let bit = 1 << slot;
        if self.consumed & bit != 0 {
            if !down {
                self.consumed &= !bit;
            }
            return Action::Suppress;
        }
        if down && !modified && win_held && slot <= policy.slots {
            Action::Slot(slot)
        } else {
            Action::Pass
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const BOTH: u32 = 16 + 5;
    const WIN: u16 = VK_LWIN.0;
    const RIGHT: u16 = VK_RWIN.0;

    #[test]
    fn solo_left_or_right_is_one_action_on_release_even_with_repeat() {
        for key in [WIN, RIGHT] {
            let mut g = Gesture::default();
            assert_eq!(g.route(BOTH, key, true, false, false), Action::ArmMouse);
            assert_eq!(g.route(BOTH, key, true, true, false), Action::Pass);
            assert_eq!(g.route(BOTH, key, false, true, false), Action::Launcher);
            assert_eq!(g.route(BOTH, key, false, false, false), Action::Pass);
        }
    }

    #[test]
    fn native_mode_modifiers_and_chords_pass_through() {
        for key in [0x45, 0x20, 0x4c, 0x09, 0x10, 0x11, 0x12, RIGHT, 0x30, 0x36] {
            let mut g = Gesture::default();
            assert_eq!(g.route(BOTH, WIN, true, false, false), Action::ArmMouse);
            assert_eq!(g.route(BOTH, key, true, true, false), Action::Pass);
            assert_eq!(g.route(BOTH, key, false, true, false), Action::Pass);
            assert_eq!(g.route(BOTH, WIN, true, true, false), Action::Pass);
            assert_eq!(g.route(BOTH, WIN, false, true, false), Action::Pass);
        }
        for (policy, modifier) in [(0, false), (5, false), (BOTH, true)] {
            let mut g = Gesture::default();
            assert_eq!(g.route(policy, WIN, true, false, modifier), Action::Pass);
            assert_eq!(g.route(policy, WIN, false, true, false), Action::Pass);
        }
    }

    #[test]
    fn cancelled_gesture_never_rearms_on_repeat_or_policy_change() {
        let mut g = Gesture::default();
        g.route(BOTH, WIN, true, false, false);
        g.cancel();
        assert_eq!(g.route(BOTH, WIN, true, true, false), Action::Pass);
        assert_eq!(g.route(BOTH, WIN, false, true, false), Action::Pass);
        g.route(BOTH, WIN, true, false, false);
        assert_eq!(g.route(BOTH + 32, WIN, false, true, false), Action::Pass);
    }

    #[test]
    fn lost_key_up_after_stall_cannot_consume_the_next_digit() {
        let mut g = Gesture::default();
        g.consume(2);
        g.reset();
        assert_eq!(g.route(BOTH, 0x32, true, false, false), Action::Pass);
    }

    #[test]
    fn slot_is_consumed_only_after_dispatch_and_key_up_is_paired() {
        let mut g = Gesture::default();
        g.route(BOTH, WIN, true, false, false);
        assert_eq!(g.route(BOTH, 0x31, true, true, true), Action::Pass);
        assert_eq!(g.route(BOTH, 0x31, false, true, false), Action::Pass);
        assert_eq!(g.route(BOTH, 0x32, true, true, false), Action::Slot(2));
        g.consume(2);
        assert_eq!(g.route(BOTH, 0x32, true, true, false), Action::Suppress);
        assert_eq!(g.route(BOTH, WIN, false, true, false), Action::Pass);
        assert_eq!(g.route(0, 0x32, false, false, false), Action::Suppress);
        assert_eq!(g.route(0, 0x32, true, false, false), Action::Pass);
    }
}
