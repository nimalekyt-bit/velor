use std::path::Path;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_VIEWPORT, ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11PixelShader,
    ID3D11RenderTargetView, ID3D11VertexShader,
};

use crate::materials::compile_or_embedded;
use crate::materials::d3d_helpers::{create_dynamic_cb, create_ps, create_vs, update_cb};

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct LiveWallpaperUniforms {
    pub surface_size: [f32; 2],
    pub cursor_uv: [f32; 2],
    pub cursor_vel: [f32; 2],
    pub drag_active: f32,
    pub virtual_aspect: f32,
    pub monitor_rect: [f32; 4],
    pub drag_rect: [f32; 4],
    pub ripples: [[f32; 4]; 4],
    pub primary_color: [f32; 4],
    pub accent_color: [f32; 4],
    pub base_color: [f32; 4],
    pub time_sec: f32,
    pub audio_level: f32,
    pub mode: f32,
    pub speed: f32,
}

pub struct LiveWallpaperRenderer {
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    cb: ID3D11Buffer,
}

impl LiveWallpaperRenderer {
    pub fn new(device: &ID3D11Device, shader_dir: Option<&Path>) -> Result<Self, String> {
        let vs_bytes = compile_or_embedded(
            shader_dir,
            "fullscreen_vs.hlsl",
            include_str!("../../../../assets/shaders/fullscreen_vs.hlsl"),
            "main",
            "vs_5_0",
        )?;
        let ps_bytes = compile_or_embedded(
            shader_dir,
            "live_wallpaper.hlsl",
            include_str!("../../../../assets/shaders/live_wallpaper.hlsl"),
            "main",
            "ps_5_0",
        )?;
        // SAFETY: Creating D3D11 shader objects and dynamic constant buffer from validated bytecode.
        unsafe {
            let vs = create_vs(device, &vs_bytes)?;
            let ps = create_ps(device, &ps_bytes)?;
            let cb = create_dynamic_cb(device, std::mem::size_of::<LiveWallpaperUniforms>())?;
            Ok(Self { vs, ps, cb })
        }
    }

    pub fn render(
        &self,
        context: &ID3D11DeviceContext,
        rtv: &ID3D11RenderTargetView,
        width: u32,
        height: u32,
        uniforms: &LiveWallpaperUniforms,
    ) {
        let vp = D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: width.max(1) as f32,
            Height: height.max(1) as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        // SAFETY: Binding fullscreen triangle pipeline and rendering procedural live wallpaper pass.
        unsafe {
            update_cb(context, &self.cb, uniforms);
            context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            context.RSSetViewports(Some(&[vp]));
            context.OMSetBlendState(None, None, 0xFFFF_FFFF);
            context.IASetInputLayout(None);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.VSSetShader(&self.vs, None);
            context.PSSetShader(&self.ps, None);
            context.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
            context.Draw(3, 0);
        }
    }
}
