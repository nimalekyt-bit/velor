use super::Grid;
use crate::{
    GpuDevice,
    capture_dxgi::DesktopCaptureRoi,
    materials::d3d_helpers::{create_ps, create_vs},
};
use std::sync::Arc;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_CPU_ACCESS_READ, D3D11_MAP_FLAG_DO_NOT_WAIT, D3D11_MAP_READ,
    D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING,
    D3D11_VIEWPORT, ID3D11Device, ID3D11PixelShader, ID3D11RenderTargetView, ID3D11Texture2D,
    ID3D11VertexShader,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::DXGI_ERROR_WAS_STILL_DRAWING;

pub(super) struct Reduction {
    device: ID3D11Device,
    size: [u32; 2],
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    target: ID3D11Texture2D,
    rtv: ID3D11RenderTargetView,
    staging: ID3D11Texture2D,
    pub pending: bool,
}

impl Reduction {
    pub fn new(gpu: &GpuDevice, size: [u32; 2]) -> Option<Self> {
        let device = &gpu.device;
        let [cols, rows] = Grid::layout(size);
        let desc = D3D11_TEXTURE2D_DESC {
            Width: cols,
            Height: rows,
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
        let cpu = D3D11_TEXTURE2D_DESC {
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..desc
        };
        let (mut target, mut rtv, mut staging) = (None, None, None);
        // SAFETY: both small textures have identical dimensions and format. The staging
        // resource has no bind flags. All objects are tied to this D3D11 device.
        unsafe {
            device
                .CreateTexture2D(&desc, None, Some(&mut target))
                .ok()?;
            let target = target?;
            device
                .CreateRenderTargetView(&target, None, Some(&mut rtv))
                .ok()?;
            device
                .CreateTexture2D(&cpu, None, Some(&mut staging))
                .ok()?;
            Some(Self {
                device: device.clone(),
                size,
                vs: create_vs(
                    device,
                    include_bytes!(concat!(env!("OUT_DIR"), "/fullscreen_vs.main.cso")),
                )
                .ok()?,
                ps: create_ps(
                    device,
                    include_bytes!(concat!(env!("OUT_DIR"), "/contrast_map.main.cso")),
                )
                .ok()?,
                target,
                rtv: rtv?,
                staging: staging?,
                pending: false,
            })
        }
    }
    pub fn matches(&self, gpu: &GpuDevice, size: [u32; 2]) -> bool {
        self.device == gpu.device && self.size == size
    }
    pub fn submit(&self, gpu: &GpuDevice, cap: &DesktopCaptureRoi) {
        let ctx = &gpu.context;
        let [cols, rows] = Grid::layout(self.size);
        // SAFETY: the ROI is shader-readable, distinct from the reduction target.
        // A subsequent main pass sets its own viewport, shaders, blend and RTV.
        unsafe {
            ctx.OMSetRenderTargets(Some(&[Some(self.rtv.clone())]), None);
            ctx.RSSetViewports(Some(&[D3D11_VIEWPORT {
                Width: cols as f32,
                Height: rows as f32,
                MaxDepth: 1.,
                ..Default::default()
            }]));
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.OMSetBlendState(None, None, u32::MAX);
            ctx.VSSetShader(&self.vs, None);
            ctx.PSSetShader(&self.ps, None);
            ctx.PSSetShaderResources(0, Some(&[Some(cap.srv().clone())]));
            ctx.Draw(3, 0);
            ctx.PSSetShaderResources(0, Some(&[None]));
            ctx.OMSetRenderTargets(None, None);
            ctx.CopyResource(&self.staging, &self.target);
        }
    }
    pub fn read(&self, gpu: &GpuDevice, out: &mut Option<Arc<Grid>>) -> bool {
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        let [cols, rows] = Grid::layout(self.size);
        // SAFETY: the readback is bounded by the dimensions in new(). Each row is
        // copied without its padding while the mapping remains valid.
        unsafe {
            if let Err(e) = gpu.context.Map(
                &self.staging,
                0,
                D3D11_MAP_READ,
                D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32,
                Some(&mut map),
            ) {
                if e.code() == DXGI_ERROR_WAS_STILL_DRAWING {
                    return false;
                }
                *out = None;
                return true;
            }
            let grid = out.get_or_insert_with(|| Arc::new(Grid::new(self.size)));
            let grid = Arc::get_mut(grid).expect("reduction owns the current grid");
            for y in 0..rows {
                let p = map
                    .pData
                    .cast::<u8>()
                    .add((y * map.RowPitch) as usize)
                    .cast::<[u8; 4]>();
                let row = std::slice::from_raw_parts(p, cols as usize);
                grid.cells[(y * cols) as usize..((y + 1) * cols) as usize].copy_from_slice(row);
            }
            gpu.context.Unmap(&self.staging, 0);
        }
        true
    }
}
