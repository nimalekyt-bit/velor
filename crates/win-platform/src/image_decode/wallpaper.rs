//! Cache exact wallpaper pixels for static glass. During a burst of layout
//! changes, one decode serves every region. On the existing maintenance tick
//! keep only the recently sampled rows. No timer, thread or additional scaling.
use super::decode_image_scaled_rgba;
use core_types::PhysicalRect;
use std::{
    path::Path,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

const ROWS: usize = 32;
const WARM: Duration = Duration::from_secs(2);
const BUDGET: usize = 1024 * 1024;
static CACHE: OnceLock<Mutex<Option<Wallpaper>>> = OnceLock::new();

struct Stripe {
    start: usize,
    pixels: Vec<u8>,
}
struct Wallpaper {
    path: String,
    width: usize,
    height: usize,
    full: Vec<u8>,
    stripes: Vec<Stripe>,
    recently_used: Vec<bool>,
    loaded: Instant,
}

impl Wallpaper {
    fn new(path: String, width: usize, height: usize, pixels: Vec<u8>, now: Instant) -> Self {
        Self {
            path,
            width,
            height,
            full: pixels,
            stripes: vec![],
            recently_used: vec![false; height.div_ceil(ROWS)],
            loaded: now,
        }
    }

    fn row(&mut self, y: usize) -> Option<&[u8]> {
        let start = y * self.width * 4;
        let end = start + self.width * 4;
        if !self.full.is_empty() {
            self.recently_used[y / ROWS] = true;
            return self.full.get(start..end);
        }
        self.stripes.iter().find_map(|band| {
            let offset = start.checked_sub(band.start)?;
            band.pixels.get(offset..offset + self.width * 4)
        })
    }

    fn sample(&mut self, roi: PhysicalRect, mon: PhysicalRect) -> Option<Vec<u8>> {
        let w = usize::try_from(roi.width()).ok()?;
        let h = usize::try_from(roi.height()).ok()?;
        let stride = w.checked_mul(4)?;
        let mut out = Vec::with_capacity(stride.checked_mul(h)?);
        let x = roi.left - mon.left;
        let inside = x >= 0 && roi.right <= mon.right;
        for y in roi.top..roi.bottom {
            let sy = (y - mon.top).clamp(0, mon.height() - 1) as usize;
            let row = self.row(sy)?;
            if inside {
                let offset = x as usize * 4;
                out.extend_from_slice(&row[offset..offset + stride]);
            } else {
                for dx in 0..roi.width() {
                    let offset = (x + dx).clamp(0, mon.width() - 1) as usize * 4;
                    out.extend_from_slice(&row[offset..offset + 4]);
                }
            }
        }
        Some(out)
    }

    fn compact(&mut self, now: Instant) {
        if self.full.len() <= BUDGET || now.saturating_duration_since(self.loaded) < WARM {
            return;
        }
        let span = self.width * 4 * ROWS;
        let mut remaining = BUDGET;
        // Prefer the opposing edges (top bar and dock) to a large transient popup.
        for i in 0..self.recently_used.len() {
            let band = if i % 2 == 0 {
                i / 2
            } else {
                self.recently_used.len() - 1 - i / 2
            };
            if !self.recently_used[band] {
                continue;
            }
            let start = band * span;
            let end = (start + span).min(self.full.len());
            if end - start > remaining {
                break;
            }
            self.stripes.push(Stripe {
                start,
                pixels: self.full[start..end].to_vec(),
            });
            remaining -= end - start;
        }
        self.full = Vec::new();
    }
}

pub fn compact_wallpaper_cache(now: Instant) {
    if let Some(cache) = CACHE.get()
        && let Ok(mut slot) = cache.try_lock()
        && let Some(image) = slot.as_mut()
    {
        image.compact(now);
    }
}

pub fn invalidate_wallpaper_cache() {
    if let Some(cache) = CACHE.get()
        && let Ok(mut slot) = cache.lock()
    {
        *slot = None;
    }
}

#[must_use]
pub fn sample_wallpaper_roi_bgra(roi: PhysicalRect, mon: PhysicalRect) -> Option<Vec<u8>> {
    if roi.width() <= 0 || roi.height() <= 0 || mon.width() <= 0 || mon.height() <= 0 {
        return None;
    }
    let path = crate::wallpaper::query_current_wallpaper()?;
    let width = mon.width() as usize;
    let height = mon.height() as usize;
    let mut slot = CACHE.get_or_init(|| Mutex::new(None)).lock().ok()?;
    if let Some(img) = slot.as_mut()
        && img.path == path
        && img.width == width
        && img.height == height
        && let Some(out) = img.sample(roi, mon)
    {
        return Some(out);
    }
    let mut pixels = decode_image_scaled_rgba(Path::new(&path), width as u32, height as u32)?;
    for px in pixels.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
        px[3] = 255;
    }
    let mut image = Wallpaper::new(path, width, height, pixels, Instant::now());
    let out = image.sample(roi, mon);
    *slot = Some(image);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cold_rows_are_released_without_changing_clamped_glass_samples() {
        let t = Instant::now();
        let (w, h) = (1024usize, 769usize);
        let pixels = (0..w * h * 4).map(|i| (i % 251) as u8).collect();
        let mut cache = Wallpaper::new("test".into(), w, h, pixels, t);
        let mon = PhysicalRect {
            left: -1024,
            top: -9,
            right: 0,
            bottom: 760,
        };
        let top = PhysicalRect { bottom: 19, ..mon };
        let dock = PhysicalRect {
            left: -905,
            top: 676,
            right: 8,
            bottom: 771,
        };
        let a = cache.sample(top, mon).unwrap();
        let b = cache.sample(dock, mon).unwrap();
        cache.compact(t + WARM / 2);
        assert_eq!(cache.full.len(), w * h * 4);
        cache.compact(t + WARM);
        assert!(cache.full.is_empty());
        assert!(cache.stripes.iter().map(|b| b.pixels.len()).sum::<usize>() <= BUDGET);
        assert_eq!(cache.sample(top, mon).unwrap(), a);
        assert_eq!(cache.sample(dock, mon).unwrap(), b);
        assert!(
            cache
                .sample(
                    PhysicalRect {
                        top: 230,
                        bottom: 248,
                        ..mon
                    },
                    mon
                )
                .is_none()
        );
        cache.compact(t + WARM * 2);
        assert_eq!(cache.sample(top, mon).unwrap(), a);
    }
}
