#![forbid(unsafe_code)]

pub mod color;
pub mod display;
pub mod events;
pub mod geometry;
pub mod window;

pub use color::{AdaptiveContrast, Rgba, ThemePalette};
pub use display::{DisplayAspect, MonitorId, MonitorInfo};
pub use events::{
    LayoutMode, MaterialKind, QualityTier, SpotlightShortcut, TaskbarMode, VelorEvent, WinKeyAction,
};
pub use geometry::{DipRect, Insets, PhysicalRect, Point, ScaleFactor, Size};
pub use window::{AppItem, DockPosition, WindowGroup, WindowId, WindowState};
