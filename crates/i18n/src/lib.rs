#![forbid(unsafe_code)]

pub mod fallback;
pub mod hot_swap;
pub mod loader;
pub mod locale_detect;
pub mod pseudo;

pub use hot_swap::I18nService;
pub use loader::LocaleCatalog;
