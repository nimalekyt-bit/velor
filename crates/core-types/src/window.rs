use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WindowId(pub isize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DockPosition {
    #[default]
    Bottom,
    Top,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum WindowState {
    #[default]
    Normal,
    Minimized,
    Maximized,
    Focused,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppItem {
    pub id: String,
    pub title: String,
    pub exe_path: String,
    pub aumid: Option<String>,
    pub pinned: bool,
    pub primary_hwnd: Option<WindowId>,
    pub window_count: usize,
    pub state: WindowState,
    pub badge_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowGroup {
    pub app_key: String,
    pub title: String,
    pub windows: Vec<WindowId>,
    pub active_window: Option<WindowId>,
}
