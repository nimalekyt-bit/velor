use core_types::PhysicalRect;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11RenderTargetView, ID3D11Texture2D};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET, DXGI_PRESENT, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
    DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1,
};
use windows::core::Interface;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresentOutcome {
    Presented,
    DeviceLost(String),
    Error(String),
}

pub struct DCompSurface {
    _dcomp_device: IDCompositionDevice,
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
    swap_chain: IDXGISwapChain1,
    rtv: ID3D11RenderTargetView,
    width: u32,
    height: u32,
}

impl DCompSurface {
    pub fn clear(&self, gpu: &crate::GpuDevice) {
        // SAFETY: this surface and context share a device. Clear only the owned render target.
        unsafe {
            gpu.context.ClearRenderTargetView(&self.rtv, &[0.; 4]);
        }
    }
    pub fn create(
        d3d_device: &ID3D11Device,
        hwnd: HWND,
        bounds: PhysicalRect,
    ) -> Result<Self, String> {
        let width = bounds.width().max(1) as u32;
        let height = bounds.height().max(1) as u32;

        // SAFETY: Standard DirectComposition + SwapChainForComposition initialization with premultiplied alpha.
        unsafe {
            let dxgi_device: IDXGIDevice = d3d_device.cast().map_err(|e| e.to_string())?;
            let adapter = dxgi_device.GetAdapter().map_err(|e| e.to_string())?;
            let factory: IDXGIFactory2 = adapter.GetParent().map_err(|e| e.to_string())?;

            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: width,
                Height: height,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };

            let swap_chain = factory
                .CreateSwapChainForComposition(&dxgi_device, &desc, None)
                .map_err(|e| e.to_string())?;

            let dcomp_device: IDCompositionDevice =
                DCompositionCreateDevice(&dxgi_device).map_err(|e| e.to_string())?;
            let target = dcomp_device
                .CreateTargetForHwnd(hwnd, true)
                .map_err(|e| e.to_string())?;
            let visual = dcomp_device.CreateVisual().map_err(|e| e.to_string())?;
            visual.SetContent(&swap_chain).map_err(|e| e.to_string())?;
            target.SetRoot(&visual).map_err(|e| e.to_string())?;
            dcomp_device.Commit().map_err(|e| e.to_string())?;

            let backbuffer: ID3D11Texture2D = swap_chain.GetBuffer(0).map_err(|e| e.to_string())?;
            let mut rtv = None;
            d3d_device
                .CreateRenderTargetView(&backbuffer, None, Some(&mut rtv))
                .map_err(|e| e.to_string())?;

            Ok(Self {
                _dcomp_device: dcomp_device,
                _target: target,
                _visual: visual,
                swap_chain,
                rtv: rtv.ok_or_else(|| "missing RTV".to_owned())?,
                width,
                height,
            })
        }
    }

    #[must_use]
    pub const fn rtv(&self) -> &ID3D11RenderTargetView {
        &self.rtv
    }

    #[must_use]
    pub const fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn backbuffer_surface(&self) -> Result<IDXGISurface, String> {
        // SAFETY: Retrieving swapchain backbuffer 0 as IDXGISurface for transient D2D target binding.
        unsafe { self.swap_chain.GetBuffer(0).map_err(|e| e.to_string()) }
    }

    pub fn present_checked(&self) -> PresentOutcome {
        // SAFETY: Presenting primary composition swapchain with vsync sync interval 1.
        let hr = unsafe { self.swap_chain.Present(1, DXGI_PRESENT(0)) };
        if hr.is_ok() {
            return PresentOutcome::Presented;
        }
        let msg = hr.message();
        if hr == DXGI_ERROR_DEVICE_REMOVED || hr == DXGI_ERROR_DEVICE_RESET {
            PresentOutcome::DeviceLost(msg)
        } else {
            PresentOutcome::Error(msg)
        }
    }

    pub fn present(&self) -> Result<(), String> {
        match self.present_checked() {
            PresentOutcome::Presented => Ok(()),
            PresentOutcome::DeviceLost(e) | PresentOutcome::Error(e) => Err(e),
        }
    }

    pub fn present_immediate(&self) -> Result<(), String> {
        // SAFETY: DirectComposition flip-model swapchains composite atomically on VBlank without tearing.
        unsafe {
            self.swap_chain
                .Present(0, DXGI_PRESENT(0))
                .ok()
                .map_err(|e| e.to_string())
        }
    }

    pub fn resize(
        &mut self,
        d3d_device: &ID3D11Device,
        width: u32,
        height: u32,
    ) -> Result<(), String> {
        let w = width.max(1);
        let h = height.max(1);
        if w == self.width && h == self.height {
            return Ok(());
        }
        // SAFETY: Releasing backbuffer RTV before ResizeBuffers and recreating RTV.
        unsafe {
            drop(std::mem::replace(
                &mut self.rtv,
                create_dummy_rtv(d3d_device)?,
            ));
            self.swap_chain
                .ResizeBuffers(2, w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SWAP_CHAIN_FLAG(0))
                .map_err(|e| e.to_string())?;
            let backbuffer: ID3D11Texture2D =
                self.swap_chain.GetBuffer(0).map_err(|e| e.to_string())?;
            let mut rtv = None;
            d3d_device
                .CreateRenderTargetView(&backbuffer, None, Some(&mut rtv))
                .map_err(|e| e.to_string())?;
            self.rtv = rtv.ok_or_else(|| "missing resized RTV".to_owned())?;
            self.width = w;
            self.height = h;
            Ok(())
        }
    }
}

unsafe fn create_dummy_rtv(device: &ID3D11Device) -> Result<ID3D11RenderTargetView, String> {
    use windows::Win32::Graphics::Direct3D11::{
        D3D11_BIND_RENDER_TARGET, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    };
    let desc = D3D11_TEXTURE2D_DESC {
        Width: 1,
        Height: 1,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
        ..Default::default()
    };
    let mut tex = None;
    unsafe {
        device
            .CreateTexture2D(&desc, None, Some(&mut tex))
            .map_err(|e| e.to_string())?;
        let mut rtv = None;
        device
            .CreateRenderTargetView(tex.as_ref().expect("tex"), None, Some(&mut rtv))
            .map_err(|e| e.to_string())?;
        Ok(rtv.expect("dummy rtv"))
    }
}

#[cfg(debug_assertions)]
impl DCompSurface {
    /// Test instrumentation only. Read the actual composited surface before
    /// Present, stripping any row pitch padding. The release loop has no readback.
    pub fn debug_bgra(&self, gpu: &crate::GpuDevice) -> Result<Vec<u8>, String> {
        use windows::Win32::Graphics::Direct3D11::{
            D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC,
            D3D11_USAGE_STAGING,
        };
        // SAFETY: the staging resource mirrors the swap chain and stays mapped
        // while its tightly packed rows are copied into the owned byte buffer.
        unsafe {
            let src: ID3D11Texture2D = self.swap_chain.GetBuffer(0).map_err(|e| e.to_string())?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            src.GetDesc(&mut desc);
            desc.Usage = D3D11_USAGE_STAGING;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            desc.BindFlags = 0;
            desc.MiscFlags = 0;
            let mut out = None;
            gpu.device
                .CreateTexture2D(&desc, None, Some(&mut out))
                .map_err(|e| e.to_string())?;
            let out = out.ok_or_else(|| "missing staging texture".to_string())?;
            gpu.context.CopyResource(&out, &src);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            gpu.context
                .Map(&out, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .map_err(|e| e.to_string())?;
            let pitch = mapped.RowPitch as usize;
            let row_bytes = desc.Width as usize * 4;
            let mut pixels = Vec::with_capacity(row_bytes * desc.Height as usize);
            for y in 0..desc.Height as usize {
                let row = mapped.pData.cast::<u8>().add(y * pitch);
                pixels.extend_from_slice(std::slice::from_raw_parts(row, row_bytes));
            }
            gpu.context.Unmap(&out, 0);
            Ok(pixels)
        }
    }
}
