use core_types::{DockPosition, LayoutMode, QualityTier, TaskbarMode, WinKeyAction};
use serde::{Deserialize, Serialize};

pub const CURRENT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BarWheel {
    #[default]
    Volume,
    Desktops,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PillWheel {
    Volume,
    #[default]
    Track,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GlowEffect {
    #[default]
    Auto,
    SoftBloom,
    LiquidFlow,
    NeonRing,
    AuroraPrism,
    PulseWave,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GlowColorMode {
    #[default]
    Theme,
    IconAdaptive,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SpectrumStyle {
    #[default]
    Crystal,
    Halo,
    Pearls,
    Wings,
    Tide,
    Prism,
    Orbit,
    Silk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Finish {
    #[default]
    Theme,
    Liquid,
    Frost,
    Opal,
    Matte,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ClickFxStyle {
    #[default]
    Ripple,
    PulseGlow,
    SparkBurst,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum IndicatorStyle {
    #[default]
    Pill,
    Dot,
    Line,
    Ring,
    GlowBar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LiveWallpaperMode {
    #[default]
    Off,
    LiquidMesh,
    AuroraWave,
    GlassRain,
    StarParallax,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AnimationPreset {
    Airy,
    #[default]
    MacOs,
    Snappy,
    Jelly,
    Magnetic,
    ReduceMotion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UpdateChannel {
    #[default]
    Stable,
    Beta,
    Nightly,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpringTuning {
    pub stiffness: f32,
    pub damping: f32,
}

impl AnimationPreset {
    #[must_use]
    pub const fn tuning(self) -> SpringTuning {
        match self {
            Self::Airy => SpringTuning {
                stiffness: 210.0,
                damping: 20.0,
            },
            Self::MacOs => SpringTuning {
                stiffness: 320.0,
                damping: 26.0,
            },
            Self::Snappy => SpringTuning {
                stiffness: 480.0,
                damping: 34.0,
            },
            Self::Jelly => SpringTuning {
                stiffness: 290.0,
                damping: 13.5,
            },
            Self::Magnetic => SpringTuning {
                stiffness: 620.0,
                damping: 29.0,
            },
            Self::ReduceMotion => SpringTuning {
                stiffness: 1200.0,
                damping: 80.0,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisplaySettings {
    pub max_content_width_ultrawide: f32,
    pub oled_care_enabled: bool,
    pub oled_idle_dim: f32,
    pub oled_pixel_shift_px: f32,
    pub fps_cap: Option<u32>,
    #[serde(default = "default_true")]
    pub multi_monitor_bars: bool,
    #[serde(default)]
    pub multi_monitor_docks: bool,
    #[serde(default = "default_true")]
    pub show_windows_all_monitors: bool,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            max_content_width_ultrawide: 2200.0,
            oled_care_enabled: true,
            oled_idle_dim: 0.85,
            oled_pixel_shift_px: 1.5,
            fps_cap: None,
            multi_monitor_bars: true,
            multi_monitor_docks: false,
            show_windows_all_monitors: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppThemeRule {
    pub process_name: String,
    pub theme_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoProfileConfig {
    pub day_night_enabled: bool,
    pub day_start_hour: u8,
    pub night_start_hour: u8,
    pub day_theme: String,
    pub night_theme: String,
    #[serde(default)]
    pub app_rules: Vec<AppThemeRule>,
}

impl Default for AutoProfileConfig {
    fn default() -> Self {
        Self {
            day_night_enabled: false,
            day_start_hour: 7,
            night_start_hour: 20,
            day_theme: "liquid_glass_light".to_owned(),
            night_theme: "liquid_glass_dark".to_owned(),
            app_rules: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameGuardConfig {
    pub enabled: bool,
    pub per_monitor: bool,
    pub force_game_processes: Vec<String>,
    pub ignore_processes: Vec<String>,
}

impl Default for GameGuardConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            per_monitor: true,
            force_game_processes: Vec::new(),
            ignore_processes: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VelorConfig {
    pub schema_version: u32,
    pub locale: String,
    pub active_theme: String,
    pub layout: LayoutMode,
    pub position: DockPosition,
    pub taskbar_mode: TaskbarMode,
    pub win_key_action: WinKeyAction,
    #[serde(default)]
    pub velor_alt_tab: bool,
    #[serde(default)]
    pub spotlight_shortcut: core_types::SpotlightShortcut,
    pub custom_launcher_cmd: Option<String>,
    pub animation_preset: AnimationPreset,
    pub icon_size_dip: f32,
    pub icon_spacing_dip: f32,
    pub magnification_scale: f32,
    pub magnification_radius_dip: f32,
    pub auto_hide: bool,
    pub quality_tier: QualityTier,
    pub screenshot_friendly: bool,
    pub update_channel: UpdateChannel,
    pub auto_check_updates: bool,
    pub onboarding_completed: bool,
    #[serde(default)]
    pub pins_imported: bool,
    #[serde(default = "default_true")]
    pub smart_autohide: bool,
    #[serde(default)]
    pub active_wallpaper: Option<String>,
    #[serde(default)]
    pub original_wallpaper: Option<String>,
    #[serde(default)]
    pub uniform_macos_icons: bool,
    #[serde(default)]
    pub glow_effect: GlowEffect,
    #[serde(default)]
    pub glow_color_mode: GlowColorMode,
    #[serde(default = "default_glow_color")]
    pub glow_custom_color: [f32; 3],
    #[serde(default = "default_glow_intensity")]
    pub glow_intensity: f32,
    #[serde(default = "default_one")]
    pub glow_radius: f32,
    #[serde(default = "default_one")]
    pub glow_speed: f32,
    #[serde(default = "default_true")]
    pub glow_idle_flow: bool,
    #[serde(default = "default_true")]
    pub window_previews_enabled: bool,
    #[serde(default)]
    pub top_bar_transparent: bool,
    #[serde(default)]
    pub top_bar_wheel: BarWheel,
    #[serde(default)]
    pub island_wheel: PillWheel,
    #[serde(default)]
    pub virtual_desktop_filter: bool,
    #[serde(default)]
    pub perf_hud_enabled: bool,
    #[serde(default)]
    pub indicator_style: IndicatorStyle,
    #[serde(default = "default_true")]
    pub audio_reactive_dock: bool,
    #[serde(default)]
    pub spectrum_style: SpectrumStyle,
    #[serde(default = "default_one")]
    pub spectrum_strength: f32,
    #[serde(default = "default_surface")]
    pub sound_surface: String,
    #[serde(default = "theme_palette")]
    pub sound_palette: String,
    #[serde(default = "default_glow_color")]
    pub sound_color: [f32; 3],
    #[serde(default)]
    pub sound_spill: bool,
    #[serde(default = "default_one")]
    pub sound_particles: f32,
    #[serde(default = "default_one")]
    pub sound_travel: f32,
    #[serde(default)]
    pub sound_deform: f32,
    #[serde(default = "default_one")]
    pub sound_bounce: f32,
    #[serde(default)]
    pub sound_icon_motion: bool,
    #[serde(default = "default_one")]
    pub sound_tempo: f32,
    #[serde(default)]
    pub finish: Finish,
    #[serde(default = "default_true")]
    pub audio_header: bool,
    #[serde(default = "default_true")]
    pub audio_light: bool,
    #[serde(default = "default_one")]
    pub spectrum_gain: f32,
    #[serde(default = "default_one")]
    pub spectrum_decay: f32,
    #[serde(default = "default_mix")]
    pub spectrum_mix: [f32; 3],
    #[serde(default)]
    pub click_fx_style: ClickFxStyle,
    #[serde(default = "default_true")]
    pub click_ripple_enabled: bool,
    #[serde(default)]
    pub live_wallpaper_mode: LiveWallpaperMode,
    #[serde(default)]
    pub waves_custom: bool,
    #[serde(default = "default_glow_color")]
    pub waves_color: [f32; 3],
    #[serde(default = "default_true")]
    pub live_wallpaper_audio: bool,
    #[serde(default = "default_one")]
    pub live_wallpaper_speed: f32,
    /// Overall glass opacity multiplier (0.15..=1.0) applied to dock, top bar and popups.
    #[serde(default = "default_one")]
    pub dock_opacity: f32,
    /// Frosted blur radius multiplier for optical surfaces (0.0..=2.0).
    #[serde(default = "default_one")]
    pub dock_blur: f32,
    /// Custom dock corner radius in DIP (0 = use the active theme radius).
    #[serde(default)]
    pub dock_corner_radius: f32,
    /// Optional custom glass tint replacing the theme tint RGB.
    #[serde(default)]
    pub dock_tint_enabled: bool,
    #[serde(default = "default_glass_tint")]
    pub dock_tint_color: [f32; 3],
    /// Glass refraction (IOR deviation from 1.0) multiplier.
    #[serde(default = "default_one")]
    pub glass_refraction: f32,
    /// Chromatic aberration multiplier.
    #[serde(default = "default_one")]
    pub glass_chromatic: f32,
    /// Specular highlight multiplier.
    #[serde(default = "default_one")]
    pub glass_specular: f32,
    /// Live wallpaper exposure / vibrancy (0.4..=2.0).
    #[serde(default = "default_one")]
    pub live_wallpaper_intensity: f32,
    /// Live wallpaper cursor, ripple and drag influence (0.0..=1.5).
    #[serde(default = "default_one")]
    pub live_wallpaper_interactive: f32,
    /// Live wallpaper luminous bloom / glow boost (0.0..=1.5).
    #[serde(default = "default_one")]
    pub live_wallpaper_bloom: f32,
    /// Live wallpaper micro-detail density: stars, droplets, ribbons (0.0..=1.5).
    #[serde(default = "default_one")]
    pub live_wallpaper_detail: f32,
    #[serde(default)]
    pub wallpaper_fps: Option<u32>,
    pub pinned_apps: Vec<String>,
    pub display: DisplaySettings,
    pub game_guard: GameGuardConfig,
    #[serde(default)]
    pub auto_profiles: AutoProfileConfig,
}

fn default_mix() -> [f32; 3] {
    [1.; 3]
}
fn default_true() -> bool {
    true
}

fn default_glow_color() -> [f32; 3] {
    [0.22, 0.83, 1.0]
}

fn default_glow_intensity() -> f32 {
    0.95
}

fn theme_palette() -> String {
    "theme".into()
}
fn default_surface() -> String {
    "aurora".into()
}
fn default_one() -> f32 {
    1.0
}

fn default_glass_tint() -> [f32; 3] {
    [0.10, 0.12, 0.18]
}

impl Default for VelorConfig {
    #[allow(
        clippy::too_many_lines,
        reason = "Keep all persisted field defaults in one struct literal"
    )]
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            locale: "auto".to_owned(),
            active_theme: "liquid_glass_dark".to_owned(),
            layout: LayoutMode::DualBar,
            position: DockPosition::Bottom,
            taskbar_mode: TaskbarMode::KeepWindows,
            win_key_action: WinKeyAction::NativeStart,
            velor_alt_tab: false,
            spotlight_shortcut: Default::default(),
            custom_launcher_cmd: None,
            animation_preset: AnimationPreset::MacOs,
            icon_size_dip: 48.0,
            icon_spacing_dip: 8.0,
            magnification_scale: 1.48,
            magnification_radius_dip: 140.0,
            auto_hide: false,
            quality_tier: QualityTier::Auto,
            screenshot_friendly: true,
            update_channel: UpdateChannel::Stable,
            auto_check_updates: true,
            onboarding_completed: false,
            pins_imported: false,
            smart_autohide: true,
            active_wallpaper: None,
            original_wallpaper: None,
            uniform_macos_icons: false,
            glow_effect: GlowEffect::Auto,
            glow_color_mode: GlowColorMode::Theme,
            glow_custom_color: default_glow_color(),
            glow_intensity: default_glow_intensity(),
            glow_radius: default_one(),
            glow_speed: default_one(),
            glow_idle_flow: true,
            window_previews_enabled: true,
            top_bar_transparent: false,
            top_bar_wheel: BarWheel::default(),
            island_wheel: PillWheel::default(),
            virtual_desktop_filter: false,
            perf_hud_enabled: false,
            indicator_style: IndicatorStyle::Pill,
            audio_reactive_dock: true,
            spectrum_style: SpectrumStyle::default(),
            spectrum_strength: default_one(),
            sound_surface: default_surface(),
            sound_palette: theme_palette(),
            sound_color: default_glow_color(),
            sound_spill: false,
            sound_particles: 1.,
            sound_travel: 1.,
            sound_deform: 0.,
            sound_bounce: 1.,
            sound_icon_motion: false,
            sound_tempo: 1.,
            finish: Finish::Theme,
            audio_header: true,
            audio_light: true,
            spectrum_gain: 1.,
            spectrum_decay: 1.,
            spectrum_mix: default_mix(),
            click_fx_style: ClickFxStyle::Ripple,
            click_ripple_enabled: true,
            live_wallpaper_mode: LiveWallpaperMode::Off,
            waves_custom: false,
            waves_color: default_glow_color(),
            live_wallpaper_audio: true,
            live_wallpaper_speed: default_one(),
            dock_opacity: default_one(),
            dock_blur: default_one(),
            dock_corner_radius: 0.0,
            dock_tint_enabled: false,
            dock_tint_color: default_glass_tint(),
            glass_refraction: default_one(),
            glass_chromatic: default_one(),
            glass_specular: default_one(),
            live_wallpaper_intensity: default_one(),
            live_wallpaper_interactive: default_one(),
            live_wallpaper_bloom: default_one(),
            live_wallpaper_detail: default_one(),
            wallpaper_fps: None,
            pinned_apps: Vec::new(),
            display: DisplaySettings::default(),
            game_guard: GameGuardConfig::default(),
            auto_profiles: AutoProfileConfig::default(),
        }
    }
}

#[cfg(test)]
mod tests;
