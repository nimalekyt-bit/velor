use core_types::{LayoutMode, MaterialKind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum IpcCommand {
    Ping,
    ReloadConfig,
    OpenSettings,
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
    #[serde(default)]
    pub spotlight_shortcut: Option<core_types::SpotlightShortcut>,
    #[serde(default)]
    pub spotlight_registered: bool,
    pub active_theme: String,
    pub active_material: MaterialKind,
    pub active_layout: LayoutMode,
    pub fps_estimate: f32,
    /// Current system-output peak, shared by dock and live wallpaper reactions.
    pub audio_peak: f32,
    #[serde(default)]
    pub audio_raw_peak: f32,
    #[serde(default)]
    pub audio_energy: [f32; 4],
    #[serde(default)]
    pub sound_palette: [f32; 3],
    #[serde(default)]
    pub sound_origin: f32,
    #[serde(default)]
    pub sound_phase: f32,
    #[serde(default)]
    pub sound_album: bool,
    #[serde(default)]
    pub audio_devices: [u32; 2],
    #[serde(default)]
    pub audio_bands: [f32; 16],
    pub gpu_frame_ms: f32,
    pub working_set_mb: f32,
    pub window_count: usize,
    pub safe_mode: bool,
    #[serde(default)]
    pub replacement_ready: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum IpcResponse {
    Ok,
    Pong { version: String },
    Stats(RuntimeStatsSnapshot),
    Error(String),
}
