//! Desktop duplication reports damage relative to the preceding acquired
//! frame. Never skip a copy for an ROI that missed a frame, moved, or resized.
use super::{FrameRegion, OutputRect};
use core_types::PhysicalRect;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D11::{ID3D11DeviceContext, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::{DXGI_OUTDUPL_MOVE_RECT, IDXGIOutputDuplication};

const LIMIT: usize = 128;
#[derive(Default)]
pub(super) struct Damage {
    previous: u64,
    has_moves: bool,
    rects: Vec<RECT>,
    dirty_only: Vec<RECT>,
}

impl Damage {
    pub(super) fn update(
        &mut self,
        duplication: &IDXGIOutputDuplication,
        previous: u64,
        bytes: u32,
    ) {
        self.previous = 0;
        self.has_moves = false;
        self.rects.clear();
        self.dirty_only.clear();
        if previous == 0 || bytes == 0 || bytes as usize > LIMIT * size_of::<RECT>() {
            return;
        }
        let mut moved = [DXGI_OUTDUPL_MOVE_RECT::default(); LIMIT];
        let mut dirty = [RECT::default(); LIMIT];
        let mut dirty_len = 0;
        let mut moved_len = 0;
        // SAFETY: an acquired duplication frame is held until both metadata
        // calls finish. The typed buffers have their exact byte lengths.
        unsafe {
            if duplication
                .GetFrameMoveRects(
                    size_of_val(&moved) as u32,
                    moved.as_mut_ptr(),
                    &mut moved_len,
                )
                .is_err()
                || duplication
                    .GetFrameDirtyRects(
                        size_of_val(&dirty) as u32,
                        dirty.as_mut_ptr(),
                        &mut dirty_len,
                    )
                    .is_err()
            {
                return;
            }
        }
        let Some(moves) = moved.get(..moved_len as usize / size_of::<DXGI_OUTDUPL_MOVE_RECT>())
        else {
            return;
        };
        let Some(pixels) = dirty.get(..dirty_len as usize / size_of::<RECT>()) else {
            return;
        };
        self.has_moves = !moves.is_empty();
        self.dirty_only.extend_from_slice(pixels);
        self.rects.extend_from_slice(pixels);
        self.rects.extend(moves.iter().map(|m| m.DestinationRect));
        if !self.rects.is_empty() {
            self.previous = previous;
        }
    }

    /// Copies dirty rects when possible; otherwise copies the full frame.
    pub(super) fn copy_frame(
        &self,
        context: &ID3D11DeviceContext,
        dst: &ID3D11Texture2D,
        src: &ID3D11Texture2D,
        out_w: i32,
        out_h: i32,
    ) {
        if let Some(dirty_rects) = self.partial_copy_rects(out_w, out_h) {
            for r in dirty_rects {
                let l = r.left.clamp(0, out_w) as u32;
                let t = r.top.clamp(0, out_h) as u32;
                let rr = r.right.clamp(0, out_w) as u32;
                let bb = r.bottom.clamp(0, out_h) as u32;
                if rr <= l || bb <= t {
                    continue;
                }
                let src_box = windows::Win32::Graphics::Direct3D11::D3D11_BOX {
                    left: l,
                    top: t,
                    front: 0,
                    right: rr,
                    bottom: bb,
                    back: 1,
                };
                // SAFETY: Clamped box lies inside both textures sharing identical dimensions.
                unsafe {
                    context.CopySubresourceRegion(dst, 0, l, t, 0, src, 0, Some(&src_box));
                }
            }
        } else {
            // SAFETY: Both textures share the same device and output dimensions.
            unsafe {
                context.CopyResource(dst, src);
            }
        }
    }

    /// Returns pure dirty rects suitable for partial GPU copy when no move rects
    /// are present and total dirty area is strictly below 35% of the output.
    pub(super) fn partial_copy_rects(&self, out_w: i32, out_h: i32) -> Option<&[RECT]> {
        if self.previous == 0
            || self.has_moves
            || self.dirty_only.is_empty()
            || self.dirty_only.len() > 16
        {
            return None;
        }
        let limit = (i64::from(out_w.max(1)) * i64::from(out_h.max(1)) * 35) / 100;
        let mut area = 0_i64;
        for r in &self.dirty_only {
            let l = r.left.clamp(0, out_w);
            let t = r.top.clamp(0, out_h);
            let rr = r.right.clamp(0, out_w);
            let bb = r.bottom.clamp(0, out_h);
            if rr > l && bb > t {
                area += i64::from(rr - l) * i64::from(bb - t);
                if area >= limit {
                    return None;
                }
            }
        }
        Some(&self.dirty_only)
    }

    pub(super) fn unchanged(
        &self,
        old: Option<FrameRegion>,
        roi: PhysicalRect,
        output: OutputRect,
    ) -> bool {
        self.previous != 0
            && old
                == Some(FrameRegion {
                    frame: self.previous,
                    bounds: roi,
                })
            && !self.rects.iter().any(|r| {
                r.left < roi.right - output.0
                    && r.right > roi.left - output.0
                    && r.top < roi.bottom - output.1
                    && r.bottom > roi.top - output.1
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn never_reuse_when_moved_stale_or_touched_on_negative_origin_display() {
        let output = (-1920, -400, 0, 680);
        let bounds = PhysicalRect {
            left: -1920,
            top: -400,
            right: -1400,
            bottom: -370,
        };
        let old = Some(FrameRegion { frame: 4, bounds });
        let mut d = Damage {
            previous: 4,
            has_moves: false,
            rects: vec![RECT {
                left: 10,
                right: 120,
                top: 30,
                bottom: 65,
            }],
            dirty_only: vec![RECT {
                left: 10,
                right: 120,
                top: 30,
                bottom: 65,
            }],
        };
        assert!(d.unchanged(old, bounds, output));
        assert!(d.partial_copy_rects(1920, 1080).is_some());
        d.has_moves = true;
        assert!(d.partial_copy_rects(1920, 1080).is_none());
        d.has_moves = false;
        d.dirty_only = vec![RECT {
            left: 0,
            top: 0,
            right: 1200,
            bottom: 800,
        }];
        assert!(d.partial_copy_rects(1920, 1080).is_none());
        assert!(!d.unchanged(None, bounds, output));
        assert!(!d.unchanged(
            old,
            PhysicalRect {
                left: -1919,
                ..bounds
            },
            output
        ));
        d.previous = 5;
        assert!(!d.unchanged(old, bounds, output));
        d.previous = 4;
        d.rects[0].top = 29;
        assert!(!d.unchanged(old, bounds, output));
    }
}
