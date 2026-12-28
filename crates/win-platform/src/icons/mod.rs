mod app_identity;
pub mod hicon_extract;
pub mod lnk_resolver;
pub mod macos_style;
pub mod pe_extract;
pub mod uwp_manifest;
pub mod win32_extract;

#[derive(Debug, Clone)]
pub struct ExtractedIconRgba {
    pub width: u32,
    pub height: u32,
    pub pixels_rgba: Vec<u8>,
}

#[must_use]
pub fn extract_app_icon(exe_path: &str, target_size: u32) -> Option<ExtractedIconRgba> {
    extract_app_icon_styled(exe_path, target_size, false)
}

#[must_use]
pub fn extract_app_icon_styled(
    exe_path: &str,
    target_size: u32,
    uniform_squircle: bool,
) -> Option<ExtractedIconRgba> {
    extract_window_icon_styled(exe_path, None, "", target_size, uniform_squircle)
}

#[must_use]
pub fn extract_window_icon_styled(
    exe_path: &str,
    window: Option<core_types::WindowId>,
    title: &str,
    target_size: u32,
    uniform_squircle: bool,
) -> Option<ExtractedIconRgba> {
    let raw = if exe_path.starts_with("velor:") {
        None
    } else {
        app_identity::icon(exe_path, window, title, target_size)
    };
    macos_style::polish_macos_icon_styled(exe_path, raw, target_size, uniform_squircle)
}
