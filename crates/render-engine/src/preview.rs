//! Off-screen version of the desktop wallpaper pass. No desktop capture.
use crate::GpuDevice;
use crate::materials::live_wallpaper::{LiveWallpaperRenderer, LiveWallpaperUniforms};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING, ID3D11RenderTargetView,
    ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC};
pub struct Preview {
    gpu: GpuDevice,
    renderer: LiveWallpaperRenderer,
    target: ID3D11Texture2D,
    view: ID3D11RenderTargetView,
    staging: ID3D11Texture2D,
    width: u32,
    height: u32,
}
impl Preview {
    pub fn new(gpu: GpuDevice, width: u32, height: u32, rain: Option<&[u8]>) -> Option<Self> {
        if !(1..=2048).contains(&width) || !(1..=2048).contains(&height) {
            return None;
        }
        let mut renderer = LiveWallpaperRenderer::new(&gpu.device, None).ok()?;
        if let Some(pixels) = rain {
            renderer.set_rain_backdrop_rgba(&gpu.device, 1280, 720, pixels);
        }
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
            ..Default::default()
        };
        let read = D3D11_TEXTURE2D_DESC {
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..desc
        };
        let (mut target, mut staging, mut view) = (None, None, None);
        // SAFETY: the target and readback texture have identical size and format.
        unsafe {
            gpu.device
                .CreateTexture2D(&desc, None, Some(&mut target))
                .ok()?;
            gpu.device
                .CreateTexture2D(&read, None, Some(&mut staging))
                .ok()?;
            gpu.device
                .CreateRenderTargetView(target.as_ref()?, None, Some(&mut view))
                .ok()?;
        }
        Some(Self {
            gpu,
            renderer,
            target: target?,
            staging: staging?,
            view: view?,
            width,
            height,
        })
    }
    pub fn set_sakura_backdrop(&mut self, width: u32, height: u32, rgba: &[u8]) {
        self.renderer
            .set_sakura_backdrop_rgba(&self.gpu.device, width, height, rgba);
    }
    pub fn set_winter_backdrop(&mut self, width: u32, height: u32, rgba: &[u8]) {
        self.renderer
            .set_winter_backdrop_rgba(&self.gpu.device, width, height, rgba);
    }
    pub fn set_sakura_petals(&mut self, width: u32, height: u32, rgba: &[u8]) {
        self.renderer
            .set_sakura_petals_rgba(&self.gpu.device, width, height, rgba);
    }
    pub fn rgba(&mut self, mut uniforms: LiveWallpaperUniforms) -> Option<Vec<u8>> {
        uniforms.surface_size = [self.width as f32, self.height as f32];
        self.renderer.render(
            &self.gpu.context,
            &self.view,
            self.width,
            self.height,
            &uniforms,
        );
        let stride = self.width as usize * 4;
        let mut data = Vec::with_capacity(stride * self.height as usize);
        let context = &self.gpu.context;
        // SAFETY: Map succeeds before any read. Row padding is excluded and
        // the output owns its pixels before the mapping is released.
        unsafe {
            context.CopyResource(&self.staging, &self.target);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            use windows::Win32::Graphics::{
                Direct3D11::D3D11_MAP_FLAG_DO_NOT_WAIT, Dxgi::DXGI_ERROR_WAS_STILL_DRAWING,
            };
            if let Err(err) = context.Map(
                &self.staging,
                0,
                D3D11_MAP_READ,
                D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32,
                Some(&mut map),
            ) {
                if err.code() != DXGI_ERROR_WAS_STILL_DRAWING {
                    return None;
                }
                context.Flush();
                std::thread::sleep(std::time::Duration::from_millis(1));
                context
                    .Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut map))
                    .ok()?;
            }
            for y in 0..self.height as usize {
                let ptr = map.pData.cast::<u8>().add(y * map.RowPitch as usize);
                data.extend_from_slice(std::slice::from_raw_parts(ptr, stride));
            }
            context.Unmap(&self.staging, 0);
        }
        Some(data)
    }
}
