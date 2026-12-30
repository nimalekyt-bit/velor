use core_types::PhysicalRect;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
mod cadence;
mod damage;
mod wallpaper;
pub use cadence::begin_frame;
pub use wallpaper::WallpaperFrames;

// A shared sequence also prevents a newly allocated SRV at a recycled COM address
// from accidentally reusing an unrelated old blur result.
fn next_generation() -> u64 {
    static SEQUENCE: AtomicU64 = AtomicU64::new(1);
    SEQUENCE.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FrameRegion {
    frame: u64,
    bounds: PhysicalRect,
}

use windows::Win32::Graphics::Direct3D::D3D11_SRV_DIMENSION_TEXTURE2D;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_SHADER_RESOURCE, D3D11_BOX, D3D11_SHADER_RESOURCE_VIEW_DESC,
    D3D11_SHADER_RESOURCE_VIEW_DESC_0, D3D11_TEX2D_SRV, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    ID3D11Device, ID3D11DeviceContext, ID3D11ShaderResourceView, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    DXGI_OUTDUPL_FRAME_INFO, IDXGIDevice, IDXGIOutput1, IDXGIOutputDuplication, IDXGIResource,
};
use windows::core::Interface;

type OutputRect = (i32, i32, i32, i32);

struct OutputCapture {
    cadence: cadence::Cadence,
    damage: damage::Damage,
    duplication: IDXGIOutputDuplication,
    frame_tex: ID3D11Texture2D,
    output_rect: OutputRect,
    frame: u64,
}

struct CaptureRegistry {
    device_key: usize,
    outputs: HashMap<u32, OutputCapture>,
}

// SAFETY: All COM objects stored in the registry are apartment-agnostic D3D11/DXGI interfaces,
// and access is serialized by the surrounding Mutex.
unsafe impl Send for CaptureRegistry {}

static REGISTRY: OnceLock<Mutex<CaptureRegistry>> = OnceLock::new();

fn registry() -> &'static Mutex<CaptureRegistry> {
    REGISTRY.get_or_init(|| {
        Mutex::new(CaptureRegistry {
            device_key: 0,
            outputs: HashMap::new(),
        })
    })
}

fn clear_registry() {
    if let Some(lock) = REGISTRY.get()
        && let Ok(mut reg) = lock.lock()
    {
        reg.outputs.clear();
        reg.device_key = 0;
    }
}

pub struct DesktopCaptureRoi {
    pub(crate) contrast_grid: Option<std::sync::Arc<crate::glass::Grid>>,
    roi_tex: ID3D11Texture2D,
    roi_srv: ID3D11ShaderResourceView,
    width: u32,
    height: u32,
    region: Option<FrameRegion>,
    pub desktop_frame: bool,
    mode: Option<(bool, bool)>,
    pub has_valid_frame: bool,
    pub generation: u64,
    pub last_dirty_rects: usize,
}

impl DesktopCaptureRoi {
    pub fn new(device: &ID3D11Device, width: u32, height: u32) -> Result<Self, String> {
        let w = width.max(1);
        let h = height.max(1);
        let (roi_tex, roi_srv) = create_roi_texture(device, w, h)?;
        Ok(Self {
            contrast_grid: None,
            roi_tex,
            roi_srv,
            width: w,
            height: h,
            region: None,
            desktop_frame: false,
            mode: None,
            has_valid_frame: false,
            generation: 0,
            last_dirty_rects: 0,
        })
    }

    pub fn resize(&mut self, device: &ID3D11Device, width: u32, height: u32) -> Result<(), String> {
        let w = width.max(1);
        let h = height.max(1);
        if w == self.width && h == self.height {
            return Ok(());
        }
        let (tex, srv) = create_roi_texture(device, w, h)?;
        self.roi_tex = tex;
        self.roi_srv = srv;
        self.width = w;
        self.height = h;
        self.invalidate();
        Ok(())
    }

    #[must_use]
    pub const fn srv(&self) -> &ID3D11ShaderResourceView {
        &self.roi_srv
    }

    pub(crate) const fn size(&self) -> [u32; 2] {
        [self.width, self.height]
    }

    /// Drops the currently cached ROI so the next frame is treated as a fresh capture
    /// (used when switching between static-wallpaper fallback and live desktop capture).
    pub fn invalidate(&mut self) {
        self.contrast_grid = None;
        self.generation = 0;
        self.has_valid_frame = false;
        self.region = None;
        self.desktop_frame = false;
        self.last_dirty_rects = 0;
    }

    /// Returns true when a window needs to replace its backdrop and capture affinity.
    pub fn sync_source(&mut self, desktop: bool, wallpaper: bool) -> bool {
        let next = (desktop, wallpaper);
        if self.mode == Some(next) {
            return false;
        }
        self.mode = Some(next);
        self.invalidate();
        true
    }

    /// Acquires the latest composited desktop frame (including live wallpaper layers) for `roi`.
    ///
    /// A single shared DXGI output duplication is cached per output, so the dock, top bar and every
    /// popup can all refract the same live desktop without fighting over `DuplicateOutput`.
    pub fn try_acquire_roi(
        &mut self,
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
        roi: PhysicalRect,
    ) -> bool {
        self.desktop_frame = false;
        let device_key = device.as_raw() as usize;
        let Ok(mut reg) = registry().lock() else {
            self.last_dirty_rects = 0;
            return false;
        };
        if reg.device_key != device_key {
            reg.outputs.clear();
            reg.device_key = device_key;
        }

        let center = (roi.left + roi.width() / 2, roi.top + roi.height() / 2);
        let existing = reg.outputs.iter().find_map(|(&idx, cap)| {
            let (l, t, r, b) = cap.output_rect;
            (center.0 >= l && center.0 < r && center.1 >= t && center.1 < b).then_some(idx)
        });
        let output_index = match existing {
            Some(idx) => idx,
            None => {
                let Some((idx, rect)) = find_output_for_point(device, center) else {
                    self.last_dirty_rects = 0;
                    return false;
                };
                if reg
                    .outputs
                    .get(&idx)
                    .is_some_and(|cap| cap.output_rect != rect)
                {
                    reg.outputs.remove(&idx);
                }
                if let std::collections::hash_map::Entry::Vacant(entry) = reg.outputs.entry(idx) {
                    let Some(cap) = create_output_capture(device, idx, rect) else {
                        self.last_dirty_rects = 0;
                        return false;
                    };
                    entry.insert(cap);
                }
                idx
            }
        };
        let Some(state) = reg.outputs.get_mut(&output_index) else {
            self.last_dirty_rects = 0;
            return false;
        };

        if state.cadence.due(state.frame != 0) && refresh_output(context, state).is_err() {
            // Desktop switches, display changes and sleep can invalidate a duplication.
            reg.outputs.remove(&output_index);
            self.invalidate();
            return false;
        }
        if state.frame == 0 {
            self.last_dirty_rects = 0;
            return false;
        }
        self.desktop_frame = true;
        if self.width == roi.width() as u32
            && self.height == roi.height() as u32
            && state.damage.unchanged(self.region, roi, state.output_rect)
        {
            // Keep the SRV generation stable for Kawase, but advance the
            // frame cursor for checking damage on the next acquisition.
            self.region = Some(FrameRegion {
                frame: state.frame,
                bounds: roi,
            });
            self.last_dirty_rects = 0;
            return false;
        }
        self.copy_frame(
            context,
            &state.frame_tex,
            state.frame,
            state.output_rect,
            roi,
        )
    }

    fn copy_frame(
        &mut self,
        context: &ID3D11DeviceContext,
        texture: &ID3D11Texture2D,
        frame: u64,
        output: OutputRect,
        bounds: PhysicalRect,
    ) -> bool {
        let region = FrameRegion { frame, bounds };
        if self.region == Some(region) {
            self.last_dirty_rects = 0;
            return false;
        }
        if !copy_clamped_roi(
            context,
            &self.roi_tex,
            texture,
            bounds,
            self.width,
            self.height,
            output,
        ) {
            self.invalidate();
            return false;
        }
        self.contrast_grid = None;
        self.region = Some(region);
        self.has_valid_frame = true;
        self.generation = next_generation();
        self.last_dirty_rects = 1;
        true
    }

    pub fn release_for_game_mode(&mut self) {
        clear_registry();
        self.invalidate();
    }

    pub fn upload_bgra_fallback(
        &mut self,
        context: &ID3D11DeviceContext,
        width: u32,
        height: u32,
        bgra: &[u8],
    ) -> bool {
        if width != self.width
            || height != self.height
            || bgra.len() < (width * height * 4) as usize
        {
            return false;
        }
        // SAFETY: Uploading exact ROI BGRA bytes to matching D3D11_USAGE_DEFAULT texture.
        unsafe {
            context.UpdateSubresource(&self.roi_tex, 0, None, bgra.as_ptr().cast(), width * 4, 0);
        }
        self.has_valid_frame = true;
        self.region = None;
        self.desktop_frame = false;
        self.mode = Some((false, false));
        self.contrast_grid = Some(std::sync::Arc::new(crate::glass::Grid::from_bgra(
            width, height, bgra,
        )));
        self.generation = next_generation();
        true
    }
}

fn refresh_output(context: &ID3D11DeviceContext, state: &mut OutputCapture) -> Result<(), ()> {
    let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();
    let mut resource: Option<IDXGIResource> = None;
    // SAFETY: AcquireNextFrame is paired with ReleaseFrame below; only cached state is updated.
    let res = unsafe {
        state
            .duplication
            .AcquireNextFrame(0, &mut frame_info, &mut resource)
    };
    if let Err(err) = res {
        return if err.code() == windows::Win32::Graphics::Dxgi::DXGI_ERROR_WAIT_TIMEOUT {
            Ok(())
        } else {
            Err(())
        };
    }
    // Pointer-only notifications do not change the background.
    if (state.frame == 0 || frame_info.LastPresentTime != 0)
        && let Some(res) = resource
        && let Ok(desktop_tex) = res.cast::<ID3D11Texture2D>()
    {
        state.damage.update(
            &state.duplication,
            state.frame,
            frame_info.TotalMetadataBufferSize,
        );
        let out_w = (state.output_rect.2 - state.output_rect.0).max(1);
        let out_h = (state.output_rect.3 - state.output_rect.1).max(1);
        state
            .damage
            .copy_frame(context, &state.frame_tex, &desktop_tex, out_w, out_h);
        state.frame = next_generation();
    }
    // SAFETY: Matching the successful AcquireNextFrame above.
    unsafe { state.duplication.ReleaseFrame().map_err(|_| ()) }
}

fn create_output_capture(
    device: &ID3D11Device,
    output_index: u32,
    output_rect: OutputRect,
) -> Option<OutputCapture> {
    // SAFETY: Enumerating the adapter's output and duplicating it with our D3D11 device.
    let duplication = unsafe {
        let dxgi_dev: IDXGIDevice = device.cast().ok()?;
        let adapter = dxgi_dev.GetAdapter().ok()?;
        let output = adapter.EnumOutputs(output_index).ok()?;
        let output1: IDXGIOutput1 = output.cast().ok()?;
        output1.DuplicateOutput(device).ok()?
    };
    let width = (output_rect.2 - output_rect.0).max(1) as u32;
    let height = (output_rect.3 - output_rect.1).max(1) as u32;
    let frame_tex = create_plain_texture(device, width, height)?;
    Some(OutputCapture {
        cadence: cadence::Cadence::default(),
        damage: damage::Damage::default(),
        duplication,
        frame_tex,
        output_rect,
        frame: 0,
    })
}

fn find_output_for_point(device: &ID3D11Device, point: (i32, i32)) -> Option<(u32, OutputRect)> {
    // SAFETY: Read-only DXGI output enumeration.
    unsafe {
        let dxgi_dev: IDXGIDevice = device.cast().ok()?;
        let adapter = dxgi_dev.GetAdapter().ok()?;
        for index in 0..32 {
            let Ok(output) = adapter.EnumOutputs(index) else {
                break;
            };
            let Ok(desc) = output.GetDesc() else {
                continue;
            };
            let r = desc.DesktopCoordinates;
            let rect = (r.left, r.top, r.right, r.bottom);
            if point.0 >= r.left && point.0 < r.right && point.1 >= r.top && point.1 < r.bottom {
                return Some((index, rect));
            }
        }
        None
    }
}

fn copy_clamped_roi(
    context: &ID3D11DeviceContext,
    roi_tex: &ID3D11Texture2D,
    source_tex: &ID3D11Texture2D,
    roi: PhysicalRect,
    width: u32,
    height: u32,
    output_rect: OutputRect,
) -> bool {
    let (origin_x, origin_y, out_w, out_h) = output_rect;
    let out_w = (out_w - origin_x).max(1);
    let out_h = (out_h - origin_y).max(1);
    let rel_left = roi.left - origin_x;
    let rel_top = roi.top - origin_y;
    let rel_right = rel_left + width as i32;
    let rel_bottom = rel_top + height as i32;
    let src_left = rel_left.clamp(0, out_w);
    let src_top = rel_top.clamp(0, out_h);
    let src_right = rel_right.clamp(0, out_w);
    let src_bottom = rel_bottom.clamp(0, out_h);
    if src_right <= src_left || src_bottom <= src_top {
        return false;
    }
    let dst_x = (src_left - rel_left).max(0) as u32;
    let dst_y = (src_top - rel_top).max(0) as u32;
    let src_box = D3D11_BOX {
        left: src_left as u32,
        top: src_top as u32,
        front: 0,
        right: src_right as u32,
        bottom: src_bottom as u32,
        back: 1,
    };
    // SAFETY: Clamped source box lies inside the full-output frame texture.
    unsafe {
        context.CopySubresourceRegion(roi_tex, 0, dst_x, dst_y, 0, source_tex, 0, Some(&src_box));
    }
    true
}

fn create_plain_texture(device: &ID3D11Device, width: u32, height: u32) -> Option<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: 0,
        ..Default::default()
    };
    let mut tex = None;
    // SAFETY: Creating a default-usage texture on the caller's device.
    unsafe {
        device.CreateTexture2D(&desc, None, Some(&mut tex)).ok()?;
    }
    tex
}

fn create_roi_texture(
    device: &ID3D11Device,
    width: u32,
    height: u32,
) -> Result<(ID3D11Texture2D, ID3D11ShaderResourceView), String> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        ..Default::default()
    };
    let mut tex = None;
    // SAFETY: Creating ROI texture and matching SRV on the caller's device.
    unsafe {
        device
            .CreateTexture2D(&desc, None, Some(&mut tex))
            .map_err(|e| e.to_string())?;
        let tex = tex.expect("roi texture");
        let srv_desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D11_TEX2D_SRV {
                    MostDetailedMip: 0,
                    MipLevels: 1,
                },
            },
        };
        let mut srv = None;
        device
            .CreateShaderResourceView(&tex, Some(&srv_desc), Some(&mut srv))
            .map_err(|e| e.to_string())?;
        Ok((tex, srv.expect("roi srv")))
    }
}
