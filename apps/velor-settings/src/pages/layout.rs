use core_types::{LayoutMode, TaskbarMode, WinKeyAction};

#[derive(Debug, Clone, Copy)]
pub struct LayoutChoiceModel {
    pub layout: LayoutMode,
    pub taskbar_mode: TaskbarMode,
    pub win_key_action: WinKeyAction,
}
