use serde::{Deserialize, Serialize};

use crate::display::MonitorId;
use crate::window::WindowId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SpotlightShortcut {
    #[default]
    AltSpace,
    CtrlAltSpace,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MaterialKind {
    FlatMinimal,
    NativeBackdrop,
    FrostedGlass,
    #[default]
    LiquidGlass,
    AuraGlow,
    CustomHlsl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LayoutMode {
    #[default]
    FloatingDock,
    FullTaskbar,
    SplitIslands,
    DualBar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TaskbarMode {
    #[default]
    KeepWindows,
    ReplaceWindows,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WinKeyAction {
    #[default]
    NativeStart,
    VelorLauncher,
    CustomCommand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum QualityTier {
    #[default]
    Auto,
    Ultra,
    Balanced,
    Eco,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum VelorEvent {
    WindowsChanged,
    DisplayTopologyChanged,
    PowerChanged { on_battery: bool },
    GameModeChanged { monitor: MonitorId, active: bool },
    SessionLocked(bool),
    FocusWindow(WindowId),
    ReloadConfig,
    ShutdownRequested,
}
