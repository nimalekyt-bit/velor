use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    #[must_use]
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    #[must_use]
    pub const fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }

    #[must_use]
    pub fn luminance(self) -> f32 {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b
    }
}

impl Default for Rgba {
    fn default() -> Self {
        Self::new(0.08, 0.10, 0.14, 0.45)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveContrast {
    pub background_luma: f32,
    pub foreground_is_light: bool,
}

impl AdaptiveContrast {
    #[must_use]
    pub fn from_luma(luma: f32) -> Self {
        Self {
            background_luma: luma.clamp(0.0, 1.0),
            foreground_is_light: luma < 0.55,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemePalette {
    pub tint: Rgba,
    pub rim: Rgba,
    pub accent: Rgba,
}

impl Default for ThemePalette {
    fn default() -> Self {
        Self {
            tint: Rgba::new(0.08, 0.10, 0.14, 0.38),
            rim: Rgba::new(0.92, 0.96, 1.00, 0.55),
            accent: Rgba::new(0.35, 0.72, 1.00, 1.00),
        }
    }
}
