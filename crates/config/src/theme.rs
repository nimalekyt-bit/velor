use core_types::{MaterialKind, Rgba};
use serde::{Deserialize, Serialize};
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ThemeError {
    #[error("failed to read theme file: {0}")]
    Io(#[from] std::io::Error),
    #[error("failed to parse theme TOML: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("unknown built-in theme: {0}")]
    UnknownBuiltin(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeConfig {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub material: MaterialKind,
    pub corner_radius: f32,
    pub squircle_power: f32,
    pub blur_radius: f32,
    pub refraction_ior: f32,
    pub chromatic_aberration: f32,
    pub specular_strength: f32,
    pub tint_color: [f32; 4],
    pub rim_color: [f32; 4],
    pub accent_color: [f32; 4],
    pub adaptive_contrast: bool,
    pub custom_shader_path: Option<String>,
    /// Runtime opacity multiplier derived from `VelorConfig::dock_opacity` (never persisted in
    /// theme files; defaults to 1.0 for hand-written themes).
    #[serde(default = "default_opacity_scale")]
    pub opacity_scale: f32,
}

fn default_opacity_scale() -> f32 {
    1.0
}

impl ThemeConfig {
    #[must_use]
    pub const fn tint_rgba(&self) -> Rgba {
        Rgba::new(
            self.tint_color[0],
            self.tint_color[1],
            self.tint_color[2],
            self.tint_color[3],
        )
    }

    pub fn builtin(id: &str) -> Result<Self, ThemeError> {
        let raw = match id {
            "liquid_glass_dark" => include_str!("../../../assets/themes/liquid_glass_dark.toml"),
            "liquid_glass_light" => include_str!("../../../assets/themes/liquid_glass_light.toml"),
            "macos_frosted" => include_str!("../../../assets/themes/macos_frosted.toml"),
            "windows_mica_clean" => include_str!("../../../assets/themes/windows_mica_clean.toml"),
            "hypr_minimal" => include_str!("../../../assets/themes/hypr_minimal.toml"),
            "oled_stealth" => include_str!("../../../assets/themes/oled_stealth.toml"),
            "aura_glow" => include_str!("../../../assets/themes/aura_glow.toml"),
            "sunset_amber" => include_str!("../../../assets/themes/sunset_amber.toml"),
            "emerald_aurora" => include_str!("../../../assets/themes/emerald_aurora.toml"),
            "tahoe_sapphire" => include_str!("../../../assets/themes/tahoe_sapphire.toml"),
            "cyber_neon" => include_str!("../../../assets/themes/cyber_neon.toml"),
            "rose_quartz" => include_str!("../../../assets/themes/rose_quartz.toml"),
            _ => return Err(ThemeError::UnknownBuiltin(id.to_owned())),
        };
        Ok(toml::from_str(raw)?)
    }

    pub fn load_from_path(path: &Path) -> Result<Self, ThemeError> {
        let raw = std::fs::read_to_string(path)?;
        Ok(toml::from_str(&raw)?)
    }

    #[must_use]
    pub fn builtin_ids() -> &'static [&'static str] {
        &[
            "liquid_glass_dark",
            "liquid_glass_light",
            "macos_frosted",
            "windows_mica_clean",
            "hypr_minimal",
            "oled_stealth",
            "aura_glow",
            "sunset_amber",
            "emerald_aurora",
            "tahoe_sapphire",
            "cyber_neon",
            "rose_quartz",
        ]
    }
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self::builtin("liquid_glass_dark").unwrap_or_else(|_| Self {
            schema_version: 1,
            id: "flat_fallback".to_owned(),
            name: "Flat Fallback".to_owned(),
            material: MaterialKind::FlatMinimal,
            corner_radius: 16.0,
            squircle_power: 3.0,
            blur_radius: 0.0,
            refraction_ior: 1.0,
            chromatic_aberration: 0.0,
            specular_strength: 0.1,
            tint_color: [0.08, 0.09, 0.12, 0.90],
            rim_color: [0.9, 0.95, 1.0, 0.3],
            accent_color: [0.35, 0.72, 1.0, 1.0],
            adaptive_contrast: false,
            custom_shader_path: None,
            opacity_scale: 1.0,
        })
    }
}
