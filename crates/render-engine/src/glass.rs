//! Per-surface contrast. CPU uploads already contain the source pixels. For
//! desktop duplication, GPU reduction is asynchronous and only runs on damage.
mod reduction;

use crate::{GpuDevice, capture_dxgi::DesktopCaptureRoi};
use reduction::Reduction;
use std::sync::Arc;

#[derive(Debug, Clone, Copy)]
pub struct Pill {
    pub shadow: bool,
    /// Optional satellite center, radius and smooth-union distance, in physical pixels.
    pub orb: [f32; 4],
    /// State, transient intensity, real progress and satellite reveal.
    pub effect: [f32; 4],
    /// Local x, y, width and height in physical pixels.
    pub rect: [f32; 4],
    pub radius: f32,
    pub accent: [f32; 3],
    pub opacity: f32,
    pub bass: f32,
    pub time_sec: f32,
    pub reduced: bool,
    pub on_battery: bool,
    /// Extra frosting for very busy backdrops. The shader also measures locally.
    pub frost: f32,
}
impl Default for Pill {
    fn default() -> Self {
        Self {
            shadow: false,
            orb: [0.; 4],
            effect: [0.; 4],
            rect: [0.; 4],
            radius: 100.,
            accent: [0.36, 0.71, 1.],
            opacity: 1.,
            bass: 0.,
            time_sec: 0.,
            reduced: false,
            on_battery: false,
            frost: 0.,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub luma: f32,
    pub variation: f32,
    pub low: f32,
    pub high: f32,
}
impl Sample {
    #[must_use]
    pub fn flat(luma: f32) -> Self {
        let luma = unit(luma);
        Self {
            luma,
            variation: 0.,
            low: luma,
            high: luma,
        }
    }
}

pub(crate) fn unit(n: f32) -> f32 {
    if n.is_finite() { n.clamp(0., 1.) } else { 0. }
}

fn luma([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

// Approximate perceptual lightness in display space. The weighted RMS is
// exact on the grey ramp and, unlike weighting gamma-encoded RGB directly,
// does not misclassify a saturated red surface as nearly black.
fn lightness(rgb: [f32; 3]) -> f32 {
    luma(rgb.map(|c| c * c)).sqrt()
}

// Four representative luminances per cell (RGBA8). The two paths use the same
// grid and stratified offsets. The prime-sized footprint avoids most regular
// wallpaper patterns; adjacent samples also resolve fine lines and checkerboards.
pub(crate) struct Grid {
    size: [u32; 2],
    cells: Vec<[u8; 4]>,
}
impl Grid {
    fn layout([w, h]: [u32; 2]) -> [u32; 2] {
        [w.div_ceil(7).clamp(1, 256), h.div_ceil(3).clamp(1, 16)]
    }
    fn new(size: [u32; 2]) -> Self {
        let [cols, rows] = Self::layout(size);
        Self {
            size,
            cells: vec![[0; 4]; (cols * rows) as usize],
        }
    }
    pub(crate) fn from_bgra(w: u32, h: u32, data: &[u8]) -> Self {
        let mut out = Self::new([w, h]);
        let [cols, rows] = Self::layout([w, h]);
        for y in 0..rows {
            for x in 0..cols {
                let px = ((2 * x + 1) * w) / (cols * 2);
                let py = ((2 * y + 1) * h) / (rows * 2);
                let at = |a: u32, b: u32| {
                    let i = ((b.min(h - 1) * w + a.min(w - 1)) * 4) as usize;
                    lightness([data[i + 2] as f32, data[i + 1] as f32, data[i] as f32]).round()
                        as u8
                };
                out.cells[(y * cols + x) as usize] = [
                    at(px, py),
                    at(px + 1, py),
                    at(px.saturating_sub(w / cols / 3), py.saturating_sub(1)),
                    at(px + w / cols / 3, py + 1),
                ];
            }
        }
        out
    }
    fn sample(&self, [x, y, w, h]: [f32; 4]) -> Option<Sample> {
        if w <= 0. || h <= 0. || ![x, y, w, h].into_iter().all(f32::is_finite) {
            return None;
        }
        let [cols, rows] = Self::layout(self.size);
        let range = |a: f32, len: f32, n: u32, d: u32| {
            let scale = n as f32 / d as f32;
            let lo = (a * scale).floor().clamp(0., n as f32) as usize;
            let hi = ((a + len) * scale).ceil().clamp(0., n as f32) as usize;
            lo..hi
        };
        let xs = range(x, w, cols, self.size[0]);
        let ys = range(y, h, rows, self.size[1]);
        if xs.is_empty() || ys.is_empty() {
            return None;
        }
        let n = 4 * (xs.len() * ys.len()) as u32;
        let (mut sum, mut squares, mut lo, mut hi) = (0u32, 0u32, u8::MAX, 0u8);
        for row in ys {
            let offset = row * cols as usize;
            for cell in &self.cells[offset + xs.start..offset + xs.end] {
                for &v in cell {
                    let u = u32::from(v);
                    sum += u;
                    squares += u * u;
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
        }
        let avg = sum as f32 / n as f32;
        let deviation = (squares as f32 / n as f32 - avg * avg).max(0.).sqrt();
        Some(Sample {
            luma: avg / 255.,
            variation: unit(deviation / 96.),
            low: f32::from(lo) / 255.,
            high: f32::from(hi) / 255.,
        })
    }
}

#[derive(Default)]
pub struct ContrastMap {
    generation: u64,
    last_submit: Option<std::time::Instant>,
    grid: Option<Arc<Grid>>,
    reduction: Option<Reduction>,
}
impl ContrastMap {
    /// Call on an existing draw only. No timer, map wait or forced GPU flush.
    pub fn update(&mut self, gpu: &GpuDevice, cap: Option<&DesktopCaptureRoi>) {
        let Some(cap) = cap.filter(|c| c.has_valid_frame && c.generation != 0) else {
            if self.generation != 0 || self.grid.is_some() {
                *self = Self::default();
            }
            return;
        };
        if self.generation == cap.generation && self.reduction.as_ref().is_none_or(|r| !r.pending) {
            return;
        }
        if let Some(grid) = &cap.contrast_grid {
            self.grid = Some(Arc::clone(grid));
            self.generation = cap.generation;
            self.reduction = None;
            return;
        }
        if self
            .reduction
            .as_ref()
            .is_none_or(|r| !r.matches(gpu, cap.size()))
        {
            self.grid = None;
            self.reduction = Reduction::new(gpu, cap.size());
            self.generation = 0;
        }
        let Some(r) = &mut self.reduction else {
            self.generation = cap.generation;
            return;
        };
        if r.pending {
            if !r.read(gpu, &mut self.grid) {
                return;
            }
            r.pending = false;
        }
        if self.generation != cap.generation
            && self
                .last_submit
                .is_none_or(|t| t.elapsed() >= std::time::Duration::from_millis(100))
        {
            r.submit(gpu, cap);
            self.generation = cap.generation;
            self.last_submit = Some(std::time::Instant::now());
            r.pending = true;
        }
    }
    /// A pending copy can finish on the next ordinary UI wake, even if the
    /// desktop became static immediately after the previous GPU submission.
    pub fn collect(&mut self, gpu: &GpuDevice) -> bool {
        if let Some(r) = self.reduction.as_mut()
            && r.pending
            && r.read(gpu, &mut self.grid)
        {
            r.pending = false;
            return true;
        }
        false
    }
    /// Available immediately when a caller already owns a BGRA buffer.
    #[must_use]
    pub fn from_bgra(width: u32, height: u32, bgra: &[u8]) -> Self {
        if !(1..=16384).contains(&width)
            || !(1..=16384).contains(&height)
            || bgra.len() < (width * height * 4) as usize
        {
            return Self::default();
        }
        Self {
            grid: Some(Arc::new(Grid::from_bgra(width, height, bgra))),
            ..Self::default()
        }
    }
    #[must_use]
    pub fn sample(&self, rect: [f32; 4], fallback: f32) -> Sample {
        self.grid
            .as_ref()
            .and_then(|g| g.sample(rect))
            .unwrap_or_else(|| Sample::flat(fallback))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ink {
    pub fg: [f32; 4],
    pub scrim: [f32; 4],
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Contrast {
    dark_text: Option<bool>,
    opacity: f32,
}
impl Contrast {
    /// Hysteresis keeps midtone motion from flickering between two text colors.
    /// Raise minimum protection immediately; release it smoothly while the UI
    /// is already drawing. Never pass through grey-on-grey when polarity flips.
    pub fn resolve(&mut self, s: Sample, tint: [f32; 4], dt: f32, reduced: bool) -> Ink {
        let [r, g, b, a] = tint.map(unit);
        let over = |v: f32| unit(v) * (1. - a) + lightness([r, g, b]) * a;
        let mean = over(s.luma);
        let busy = unit(s.variation) * (1. - a);
        let previous = self.dark_text;
        let dark = mean
            > match previous {
                Some(true) => 0.43,
                Some(false) => 0.59,
                None => 0.51,
            };
        self.dark_text = Some(dark);
        // Keep the darkest light backing above ~0.55 and the brightest dark
        // backing below ~0.40 in display space. Extreme samples, not just the
        // average, protect the text when a light ribbon crosses a dark surface.
        let (fg, base, floor) = if dark {
            (
                [0.035, 0.054, 0.094, 1.],
                [0.985, 0.99, 1.],
                (0.55 - over(s.low)) / (0.985 - over(s.low)).max(0.01),
            )
        } else {
            (
                [0.985, 0.991, 1., 1.],
                [0.018, 0.028, 0.052],
                (over(s.high) - 0.40) / (over(s.high) - 0.052).max(0.01),
            )
        };
        let min = unit(floor);
        let goal = (min + busy * 0.10).min(0.78);
        let k = if previous != Some(dark) || reduced {
            1.
        } else {
            1. - (-unit(dt) * 14.).exp()
        };
        self.opacity = (self.opacity + (goal - self.opacity) * k).max(min);
        if (self.opacity - goal).abs() < 0.002 {
            self.opacity = goal;
        }
        Ink {
            fg,
            scrim: [base[0], base[1], base[2], self.opacity],
        }
    }
}

#[cfg(test)]
mod tests;
