//! Desktop duplication reports damage relative to the preceding acquired
//! frame. Never skip a copy for an ROI that missed a frame, moved, or resized.
use super::{FrameRegion, OutputRect};
use core_types::PhysicalRect;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Dxgi::{DXGI_OUTDUPL_MOVE_RECT, IDXGIOutputDuplication};

const LIMIT: usize = 128;
#[derive(Default)]
pub(super) struct Damage {
    previous: u64,
    rects: Vec<RECT>,
}

impl Damage {
    pub(super) fn update(
        &mut self,
        duplication: &IDXGIOutputDuplication,
        previous: u64,
        bytes: u32,
    ) {
        self.previous = 0;
        self.rects.clear();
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
        self.rects.extend_from_slice(pixels);
        self.rects.extend(moves.iter().map(|m| m.DestinationRect));
        if !self.rects.is_empty() {
            self.previous = previous;
        }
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
            rects: vec![RECT {
                left: 10,
                right: 120,
                top: 30,
                bottom: 65,
            }],
        };
        assert!(d.unchanged(old, bounds, output));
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
