use core_types::PhysicalRect;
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

pub struct DesktopCaptureRoi {
    duplication: Option<IDXGIOutputDuplication>,
    roi_tex: ID3D11Texture2D,
    roi_srv: ID3D11ShaderResourceView,
    width: u32,
    height: u32,
    pub has_valid_frame: bool,
    pub generation: u64,
    pub last_dirty_rects: usize,
}

impl DesktopCaptureRoi {
    pub fn new(device: &ID3D11Device, width: u32, height: u32) -> Result<Self, String> {
        let w = width.max(1);
        let h = height.max(1);
        let (roi_tex, roi_srv) = create_roi_texture(device, w, h)?;
        let duplication = try_init_duplication(device);
        Ok(Self {
            duplication,
            roi_tex,
            roi_srv,
            width: w,
            height: h,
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
        self.has_valid_frame = false;
        self.generation = 0;
        Ok(())
    }

    #[must_use]
    pub const fn srv(&self) -> &ID3D11ShaderResourceView {
        &self.roi_srv
    }

    pub fn try_acquire_roi(
        &mut self,
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
        roi: PhysicalRect,
    ) -> bool {
        if self.duplication.is_none() {
            self.duplication = try_init_duplication(device);
        }
        let Some(ref dup) = self.duplication else {
            self.last_dirty_rects = 0;
            return false;
        };

        let timeout_ms = if self.has_valid_frame { 0 } else { 80 };
        let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut resource: Option<IDXGIResource> = None;
        // SAFETY: Zero-copy AcquireNextFrame (80ms only on cold start to capture first desktop frame).
        let res = unsafe { dup.AcquireNextFrame(timeout_ms, &mut frame_info, &mut resource) };
        if res.is_err() {
            self.last_dirty_rects = 0;
            return false;
        }

        self.last_dirty_rects =
            usize::from(frame_info.TotalMetadataBufferSize > 0 || !self.has_valid_frame);
        if let Some(res) = resource
            && let Ok(desktop_tex) = res.cast::<ID3D11Texture2D>()
        {
            copy_clamped_roi(
                context,
                &self.roi_tex,
                &desktop_tex,
                roi,
                self.width,
                self.height,
            );
            self.has_valid_frame = true;
            self.generation = self.generation.wrapping_add(1).max(1);
        }

        unsafe {
            let _ = dup.ReleaseFrame();
        }
        true
    }

    pub fn release_for_game_mode(&mut self) {
        self.duplication = None;
        self.has_valid_frame = false;
        self.generation = 0;
        self.last_dirty_rects = 0;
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
        self.generation = self.generation.wrapping_add(1).max(1);
        true
    }
}

fn copy_clamped_roi(
    context: &ID3D11DeviceContext,
    roi_tex: &ID3D11Texture2D,
    desktop_tex: &ID3D11Texture2D,
    roi: PhysicalRect,
    width: u32,
    height: u32,
) {
    let mut tex_desc = D3D11_TEXTURE2D_DESC::default();
    unsafe {
        desktop_tex.GetDesc(&mut tex_desc);
    }
    let left = (roi.left.max(0) as u32).min(tex_desc.Width);
    let top = (roi.top.max(0) as u32).min(tex_desc.Height);
    let right = left.saturating_add(width).min(tex_desc.Width);
    let bottom = top.saturating_add(height).min(tex_desc.Height);

    if right > left && bottom > top {
        let src_box = D3D11_BOX {
            left,
            top,
            front: 0,
            right,
            bottom,
            back: 1,
        };
        unsafe {
            context.CopySubresourceRegion(roi_tex, 0, 0, 0, 0, desktop_tex, 0, Some(&src_box));
        }
    }
}

fn try_init_duplication(device: &ID3D11Device) -> Option<IDXGIOutputDuplication> {
    unsafe {
        let dxgi_dev: IDXGIDevice = device.cast().ok()?;
        let adapter = dxgi_dev.GetAdapter().ok()?;
        let output = adapter.EnumOutputs(0).ok()?;
        let output1: IDXGIOutput1 = output.cast().ok()?;
        output1.DuplicateOutput(device).ok()
    }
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
