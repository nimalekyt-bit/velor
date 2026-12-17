use diagnostics::GpuScope;
use std::path::Path;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE,
    D3D11_BUFFER_DESC, D3D11_CPU_ACCESS_WRITE, D3D11_MAP_WRITE_DISCARD, D3D11_MAPPED_SUBRESOURCE,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_DYNAMIC, D3D11_VIEWPORT, ID3D11Buffer,
    ID3D11Device, ID3D11DeviceContext, ID3D11PixelShader, ID3D11RenderTargetView,
    ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};

use crate::materials::compile_or_embedded;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct BlurUniforms {
    texel_size: [f32; 2],
    offset: f32,
    _pad: f32,
}

struct BlurTarget {
    _tex: ID3D11Texture2D,
    rtv: ID3D11RenderTargetView,
    srv: ID3D11ShaderResourceView,
    width: u32,
    height: u32,
}

pub struct KawaseBlurPass {
    down_ps: ID3D11PixelShader,
    up_ps: ID3D11PixelShader,
    cb: ID3D11Buffer,
    half_target: Option<BlurTarget>,
    full_target: Option<BlurTarget>,
}

pub struct BlurInput<'a> {
    pub device: &'a ID3D11Device,
    pub context: &'a ID3D11DeviceContext,
    pub fullscreen_vs: &'a ID3D11VertexShader,
    pub sampler: &'a ID3D11SamplerState,
    pub src_srv: &'a ID3D11ShaderResourceView,
    pub width: u32,
    pub height: u32,
}

impl KawaseBlurPass {
    pub fn new(device: &ID3D11Device, shader_dir: Option<&Path>) -> Result<Self, String> {
        let down_bytes = compile_or_embedded(
            shader_dir,
            "kawase_down.hlsl",
            include_str!("../../../assets/shaders/kawase_down.hlsl"),
            "main",
            "ps_5_0",
        )?;
        let up_bytes = compile_or_embedded(
            shader_dir,
            "kawase_up.hlsl",
            include_str!("../../../assets/shaders/kawase_up.hlsl"),
            "main",
            "ps_5_0",
        )?;
        unsafe {
            let mut down_ps = None;
            device
                .CreatePixelShader(&down_bytes, None, Some(&mut down_ps))
                .map_err(|e| e.to_string())?;
            let mut up_ps = None;
            device
                .CreatePixelShader(&up_bytes, None, Some(&mut up_ps))
                .map_err(|e| e.to_string())?;

            let desc = D3D11_BUFFER_DESC {
                ByteWidth: 16,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..Default::default()
            };
            let mut cb = None;
            device
                .CreateBuffer(&desc, None, Some(&mut cb))
                .map_err(|e| e.to_string())?;

            Ok(Self {
                down_ps: down_ps.expect("down_ps"),
                up_ps: up_ps.expect("up_ps"),
                cb: cb.expect("blur cb"),
                half_target: None,
                full_target: None,
            })
        }
    }

    pub fn blur_to_srv(&mut self, input: &BlurInput<'_>) -> Option<&ID3D11ShaderResourceView> {
        let context = input.context;
        let _scope = GpuScope::begin(context, "Velor::KawaseBlur");
        let w = input.width.max(2);
        let h = input.height.max(2);
        let hw = (w / 2).max(1);
        let hh = (h / 2).max(1);

        if self
            .half_target
            .as_ref()
            .is_none_or(|t| t.width != hw || t.height != hh)
        {
            self.half_target = create_blur_target(input.device, hw, hh).ok();
        }
        if self
            .full_target
            .as_ref()
            .is_none_or(|t| t.width != w || t.height != h)
        {
            self.full_target = create_blur_target(input.device, w, h).ok();
        }

        let half = self.half_target.as_ref()?;
        let full = self.full_target.as_ref()?;

        run_blur_pass(
            context,
            input.fullscreen_vs,
            &self.down_ps,
            &self.cb,
            input.sampler,
            input.src_srv,
            &half.rtv,
            hw,
            hh,
            2.2,
        );
        run_blur_pass(
            context,
            input.fullscreen_vs,
            &self.up_ps,
            &self.cb,
            input.sampler,
            &half.srv,
            &full.rtv,
            w,
            h,
            2.0,
        );

        Some(&full.srv)
    }
}

#[allow(clippy::too_many_arguments)]
fn run_blur_pass(
    context: &ID3D11DeviceContext,
    vs: &ID3D11VertexShader,
    ps: &ID3D11PixelShader,
    cb: &ID3D11Buffer,
    sampler: &ID3D11SamplerState,
    src_srv: &ID3D11ShaderResourceView,
    dst_rtv: &ID3D11RenderTargetView,
    w: u32,
    h: u32,
    offset: f32,
) {
    let vp = D3D11_VIEWPORT {
        TopLeftX: 0.0,
        TopLeftY: 0.0,
        Width: w as f32,
        Height: h as f32,
        MinDepth: 0.0,
        MaxDepth: 1.0,
    };
    let u = BlurUniforms {
        texel_size: [1.0 / w as f32, 1.0 / h as f32],
        offset,
        _pad: 0.0,
    };
    unsafe {
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        if context
            .Map(cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))
            .is_ok()
        {
            std::ptr::copy_nonoverlapping(&u, mapped.pData.cast::<BlurUniforms>(), 1);
            context.Unmap(cb, 0);
        }
        context.OMSetRenderTargets(Some(&[Some(dst_rtv.clone())]), None);
        context.OMSetBlendState(None, None, u32::MAX);
        context.RSSetViewports(Some(&[vp]));
        context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        context.VSSetShader(vs, None);
        context.PSSetShader(ps, None);
        context.PSSetConstantBuffers(0, Some(&[Some(cb.clone())]));
        context.PSSetSamplers(0, Some(&[Some(sampler.clone())]));
        context.PSSetShaderResources(0, Some(&[Some(src_srv.clone())]));
        context.Draw(3, 0);
        let null_srvs: [Option<ID3D11ShaderResourceView>; 1] = [None];
        context.PSSetShaderResources(0, Some(&null_srvs));
    }
}

fn create_blur_target(
    device: &ID3D11Device,
    width: u32,
    height: u32,
) -> Result<BlurTarget, String> {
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
        BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
        ..Default::default()
    };
    unsafe {
        let mut tex = None;
        device
            .CreateTexture2D(&desc, None, Some(&mut tex))
            .map_err(|e| e.to_string())?;
        let tex = tex.expect("blur tex");
        let mut rtv = None;
        device
            .CreateRenderTargetView(&tex, None, Some(&mut rtv))
            .map_err(|e| e.to_string())?;
        let mut srv = None;
        device
            .CreateShaderResourceView(&tex, None, Some(&mut srv))
            .map_err(|e| e.to_string())?;
        Ok(BlurTarget {
            _tex: tex,
            rtv: rtv.expect("blur rtv"),
            srv: srv.expect("blur srv"),
            width,
            height,
        })
    }
}
