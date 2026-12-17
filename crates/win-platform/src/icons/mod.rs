pub mod lnk_resolver;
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
    win32_extract::extract_jumbo_icon(exe_path, target_size)
}
