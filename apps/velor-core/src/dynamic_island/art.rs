use super::{Island, Page};
use render_engine::{GpuDevice, icon_atlas::IconGpuCache, materials::IconDrawItem};

const CURRENT: &str = "live-pill";
#[derive(Default)]
pub(super) struct Cover {
    cache: Option<IconGpuCache>,
    loaded: bool,
}
impl Cover {
    pub(super) fn invalidate(&mut self) {
        self.loaded = false;
        if let Some(cache) = &mut self.cache {
            cache.clear();
        }
    }
}

impl Island {
    pub fn art_rect(&self) -> Option<[f32; 4]> {
        let [x, y, _, h] = self.rect()?;
        if self.page() != Page::Player {
            return None;
        }
        let side = (h - self.scale * 6.).round().max(1.);
        Some([
            (x + self.scale * 6.).round(),
            (y + (h - side) * 0.5).round(),
            side,
            side,
        ])
    }

    /// Upload once per artwork change, on the render thread that owns this bar.
    pub fn sync_art(&mut self, gpu: &GpuDevice) {
        if self.art.loaded || self.page() != Page::Player {
            return;
        }
        self.art.loaded = true;
        if let Some((w, h, rgba)) = self.media.as_ref().and_then(|m| m.art_rgba.as_ref())
            && (1..=4096).contains(w)
            && (1..=4096).contains(h)
            && rgba.len() == (*w as usize) * (*h as usize) * 4
        {
            let cache = self.art.cache.get_or_insert_with(|| IconGpuCache::new(1));
            let _ = cache.insert_or_replace(&gpu.device, CURRENT, *w, *h, rgba);
        }
    }
    pub fn art_for(&self, rect: [f32; 4], opacity: f32) -> Option<IconDrawItem<'_>> {
        let texture = self.art.cache.as_ref()?.get(CURRENT)?;
        Some(IconDrawItem::plain(
            [rect[0], rect[1]],
            [rect[2], rect[3]],
            0.,
            opacity,
            texture,
        ))
    }
    pub fn art_icon(&self) -> Option<IconDrawItem<'_>> {
        let [x, y, w, h] = self.art_rect()?;
        let texture = self.art.cache.as_ref()?.get(CURRENT)?;
        Some(IconDrawItem::plain([x, y], [w, h], 0., 1., texture))
    }
}
