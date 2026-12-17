use core_types::{LayoutMode, MaterialKind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum IpcCommand {
    Ping,
    ReloadConfig,
    SetTheme(String),
    SetMaterial(MaterialKind),
    SetLayout(LayoutMode),
    SetLocale(String),
    SetLogFilter(String),
    ToggleHide,
    ToggleWireframe,
    TogglePerfHud,
    GetStats,
    ExportDiagnosticBundle(String),
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuntimeStatsSnapshot {
    pub pid: u32,
    pub active_theme: String,
    pub active_material: MaterialKind,
    pub active_layout: LayoutMode,
    pub fps_estimate: f32,
    pub gpu_frame_ms: f32,
    pub working_set_mb: f32,
    pub window_count: usize,
    pub safe_mode: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum IpcResponse {
    Ok,
    Pong { version: String },
    Stats(RuntimeStatsSnapshot),
    Error(String),
}
