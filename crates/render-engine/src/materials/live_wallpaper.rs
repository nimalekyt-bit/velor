use std::path::Path;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_SHADER_RESOURCE, D3D11_SUBRESOURCE_DATA, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11_VIEWPORT, ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11PixelShader,
    ID3D11RenderTargetView, ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11VertexShader,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC};

use crate::materials::compile_or_embedded;
use crate::materials::d3d_helpers::{
    create_dynamic_cb, create_linear_sampler, create_ps, create_vs, update_cb,
};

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
    pub intensity: f32,
    pub interactive: f32,
    pub bloom: f32,
    pub detail: f32,
    pub sound: [f32; 4],
    pub finger: [[f32; 4]; 12],
}

pub struct LiveWallpaperRenderer {
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    cb: ID3D11Buffer,
    sampler: ID3D11SamplerState,
    rain_srv: Option<ID3D11ShaderResourceView>,
    sakura_srv: Option<ID3D11ShaderResourceView>,
    winter_srv: Option<ID3D11ShaderResourceView>,
    sakura_petals_srv: Option<ID3D11ShaderResourceView>,
    aurora_srv: Option<ID3D11ShaderResourceView>,
    space_srv: Option<ID3D11ShaderResourceView>,
}

impl LiveWallpaperRenderer {
    pub fn new(device: &ID3D11Device, shader_dir: Option<&Path>) -> Result<Self, String> {
        let vs_bytes = compile_or_embedded(
            shader_dir,
            "fullscreen_vs.hlsl",
            include_bytes!(concat!(env!("OUT_DIR"), "/fullscreen_vs.main.cso")),
            "main",
            "vs_5_0",
        )?;
        let ps_bytes = compile_or_embedded(
            shader_dir,
            "live_wallpaper.hlsl",
            include_bytes!(concat!(env!("OUT_DIR"), "/live_wallpaper.main.cso")),
            "main",
            "ps_5_0",
        )?;
        // SAFETY: Creating D3D11 shader objects, sampler, and dynamic constant buffer from validated bytecode.
        unsafe {
            let vs = create_vs(device, &vs_bytes)?;
            let ps = create_ps(device, &ps_bytes)?;
            let cb = create_dynamic_cb(device, std::mem::size_of::<LiveWallpaperUniforms>())?;
            let sampler = create_linear_sampler(device)?;
            Ok(Self {
                vs,
                ps,
                cb,
                sampler,
                rain_srv: None,
                sakura_srv: None,
                winter_srv: None,
                sakura_petals_srv: None,
                aurora_srv: None,
                space_srv: None,
            })
        }
    }

    fn create_backdrop_srv(
        device: &ID3D11Device,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Option<ID3D11ShaderResourceView> {
        if width == 0 || height == 0 || rgba.len() < (width * height * 4) as usize {
            return None;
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
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            ..Default::default()
        };
        let init = D3D11_SUBRESOURCE_DATA {
            pSysMem: rgba.as_ptr().cast(),
            SysMemPitch: width * 4,
            SysMemSlicePitch: 0,
        };
        // SAFETY: Uploading caller-owned RGBA8 backdrop texture for live wallpaper shader sampling.
        unsafe {
            let mut tex = None;
            if device
                .CreateTexture2D(&desc, Some(&init), Some(&mut tex))
                .is_ok()
                && let Some(t) = tex
            {
                let mut srv = None;
                if device
                    .CreateShaderResourceView(&t, None, Some(&mut srv))
                    .is_ok()
                {
                    return srv;
                }
            }
        }
        None
    }

    pub fn set_rain_backdrop_rgba(
        &mut self,
        device: &ID3D11Device,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        if let Some(srv) = Self::create_backdrop_srv(device, width, height, rgba) {
            self.rain_srv = Some(srv);
        }
    }

    pub fn set_sakura_backdrop_rgba(
        &mut self,
        device: &ID3D11Device,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        if let Some(srv) = Self::create_backdrop_srv(device, width, height, rgba) {
            self.sakura_srv = Some(srv);
        }
    }

    pub fn set_winter_backdrop_rgba(
        &mut self,
        device: &ID3D11Device,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        if let Some(srv) = Self::create_backdrop_srv(device, width, height, rgba) {
            self.winter_srv = Some(srv);
        }
    }

    pub fn set_sakura_petals_rgba(
        &mut self,
        device: &ID3D11Device,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        if let Some(srv) = Self::create_backdrop_srv(device, width, height, rgba) {
            self.sakura_petals_srv = Some(srv);
        }
    }

    pub fn set_aurora_backdrop_rgba(
        &mut self,
        device: &ID3D11Device,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        if let Some(srv) = Self::create_backdrop_srv(device, width, height, rgba) {
            self.aurora_srv = Some(srv);
        }
    }

    pub fn set_space_backdrop_rgba(
        &mut self,
        device: &ID3D11Device,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        if let Some(srv) = Self::create_backdrop_srv(device, width, height, rgba) {
            self.space_srv = Some(srv);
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
            context.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            let srvs: [Option<ID3D11ShaderResourceView>; 6] = [
                self.rain_srv.clone(),
                self.sakura_srv.clone(),
                self.winter_srv.clone(),
                self.sakura_petals_srv.clone(),
                self.aurora_srv.clone(),
                self.space_srv.clone(),
            ];
            context.PSSetShaderResources(0, Some(&srvs));
            context.Draw(3, 0);
            let null_srv: [Option<ID3D11ShaderResourceView>; 6] =
                [None, None, None, None, None, None];
            context.PSSetShaderResources(0, Some(&null_srv));
        }
    }
}
