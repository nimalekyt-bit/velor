#![forbid(unsafe_code)]

pub mod atomic_io;
pub mod migration;
pub mod paths;
pub mod profile_backup;
pub mod profiles;
pub mod schema;
pub mod theme;
pub mod theme_package;
pub mod watcher;

pub use paths::VelorPaths;
pub use schema::{
    AnimationPreset, AppThemeRule, AutoProfileConfig, DisplaySettings, GameGuardConfig,
    GlowColorMode, GlowEffect, SpringTuning, UpdateChannel, VelorConfig,
};
pub use theme::ThemeConfig;
pub use theme_package::ThemePackageManifest;
