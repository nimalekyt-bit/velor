//! GPU-only fallback for live wallpapers when desktop duplication is unavailable.
use super::{DesktopCaptureRoi, create_plain_texture, next_generation};
use crate::{DCompSurface, GpuDevice};
use core_types::PhysicalRect;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::core::Interface;

struct Snapshot {
    cadence: super::cadence::Cadence,
    bounds: PhysicalRect,
    texture: ID3D11Texture2D,
    generation: u64,
}

/// Owned by the render context so GPU recovery always releases the old device.
#[derive(Default)]
pub struct WallpaperFrames {
    snapshots: Vec<Snapshot>,
    requested: bool,
}

impl WallpaperFrames {
    pub fn clear(&mut self) {
        self.snapshots.clear();
        self.requested = false;
    }

    /// Copy before Present rotates the swap-chain buffers. Never read pixels back to the CPU.
    pub fn publish(&mut self, gpu: &GpuDevice, surface: &DCompSurface, bounds: PhysicalRect) {
        if !self.requested {
            return;
        }
        let Ok(buffer) = surface.backbuffer_surface() else {
            return;
        };
        let Ok(src) = buffer.cast::<ID3D11Texture2D>() else {
            return;
        };
        let snapshot = if let Some(snap) = self.snapshots.iter_mut().find(|s| s.bounds == bounds) {
            snap
        } else {
            let (w, h) = surface.size();
            let Some(texture) = create_plain_texture(&gpu.device, w, h) else {
                return;
            };
            self.snapshots.push(Snapshot {
                cadence: super::cadence::Cadence::default(),
                bounds,
                texture,
                generation: 0,
            });
            self.snapshots.last_mut().expect("just created")
        };
        if !snapshot.cadence.due(snapshot.generation != 0) {
            return;
        }
        // SAFETY: the source and the cache are same-device BGRA8 textures of equal dimensions.
        unsafe { gpu.context.CopyResource(&snapshot.texture, &src) };
        snapshot.generation = next_generation();
    }

    pub fn sample(
        &mut self,
        gpu: &GpuDevice,
        cap: &mut DesktopCaptureRoi,
        roi: PhysicalRect,
    ) -> bool {
        self.requested = true;
        let Some(snap) = self
            .snapshots
            .iter()
            .find(|s| contains_center(s.bounds, roi))
        else {
            let changed = cap.has_valid_frame;
            cap.invalidate();
            return changed;
        };
        let b = snap.bounds;
        cap.copy_frame(
            &gpu.context,
            &snap.texture,
            snap.generation,
            (b.left, b.top, b.right, b.bottom),
            roi,
        )
    }
}

fn contains_center(output: PhysicalRect, roi: PhysicalRect) -> bool {
    let x = roi.left + roi.width() / 2;
    let y = roi.top + roi.height() / 2;
    (output.left..output.right).contains(&x) && (output.top..output.bottom).contains(&y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wallpaper_roi_uses_monitor_at_center_across_negative_origin() {
        let left = PhysicalRect {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        let right = PhysicalRect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let mut roi = PhysicalRect {
            left: -201,
            top: 30,
            right: 199,
            bottom: 250,
        };
        assert!(contains_center(left, roi));
        assert!(!contains_center(right, roi));
        roi.left += 1;
        roi.right += 1;
        assert!(!contains_center(left, roi));
        assert!(contains_center(right, roi));
    }
}
