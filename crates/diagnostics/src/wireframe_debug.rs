use core_types::DipRect;

#[derive(Debug, Clone, Default)]
pub struct WireframeOverlayState {
    pub enabled: bool,
    pub surface_bounds: DipRect,
    pub item_bounds: Vec<DipRect>,
    pub dirty_rects_count: usize,
}
