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
use windows::core::Interface;

use crate::materials::compile_or_embedded;

const MAX_BLUR_POOL: usize = 12;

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
}

struct BlurPyramid {
    src_key: usize,
    width: u32,
    height: u32,
    last_generation: u64,
    last_used: u64,
    half: BlurTarget,
    quarter: BlurTarget,
    eighth: BlurTarget,
}

pub struct BlurInput<'a> {
    pub device: &'a ID3D11Device,
    pub context: &'a ID3D11DeviceContext,
    pub fullscreen_vs: &'a ID3D11VertexShader,
    pub sampler: &'a ID3D11SamplerState,
    pub src_srv: &'a ID3D11ShaderResourceView,
    pub width: u32,
    pub height: u32,
    pub generation: u64,
}

pub struct KawaseBlurPass {
    down_ps: ID3D11PixelShader,
    up_ps: ID3D11PixelShader,
    cb: ID3D11Buffer,
    pool: Vec<BlurPyramid>,
    tick: u64,
    #[cfg(test)]
    renders: u64,
}

impl KawaseBlurPass {
    pub fn new(device: &ID3D11Device, shader_dir: Option<&Path>) -> Result<Self, String> {
        let down_bytes = compile_or_embedded(
            shader_dir,
            "kawase_down.hlsl",
            include_bytes!(concat!(env!("OUT_DIR"), "/kawase_down.main.cso")),
            "main",
            "ps_5_0",
        )?;
        let up_bytes = compile_or_embedded(
            shader_dir,
            "kawase_up.hlsl",
            include_bytes!(concat!(env!("OUT_DIR"), "/kawase_up.main.cso")),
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
                pool: Vec::with_capacity(MAX_BLUR_POOL),
                tick: 0,
                #[cfg(test)]
                renders: 0,
            })
        }
    }

    pub fn blur_to_srv(&mut self, input: &BlurInput<'_>) -> Option<&ID3D11ShaderResourceView> {
        let w = input.width.max(8);
        let h = input.height.max(8);
        let src_key = input.src_srv.as_raw() as usize;
        let idx = self.acquire_slot(input.device, src_key, w, h)?;

        self.tick = self.tick.wrapping_add(1);
        let entry = &mut self.pool[idx];
        entry.last_used = self.tick;
        if input.generation > 0 && entry.last_generation == input.generation {
            return Some(&entry.half.srv);
        }

        // A failed upload must not poison the cache or expose an old
        // generation after an incomplete render.
        entry.last_generation = 0;
        #[cfg(test)]
        {
            self.renders += 1;
        }
        let context = input.context;
        let _scope = GpuScope::begin(context, "Velor::KawaseBlurHalfRes");
        let (hw, hh) = ((w / 2).max(1), (h / 2).max(1));
        let (qw, qh) = ((w / 4).max(1), (h / 4).max(1));
        let (ew, eh) = ((w / 8).max(1), (h / 8).max(1));

        unsafe {
            context.OMSetBlendState(None, None, u32::MAX);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.VSSetShader(input.fullscreen_vs, None);
            context.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
            context.PSSetSamplers(0, Some(&[Some(input.sampler.clone())]));
        }

        let steps = [
            (
                &self.down_ps,
                input.src_srv,
                &entry.half.rtv,
                hw,
                hh,
                1.5_f32,
            ),
            (
                &self.down_ps,
                &entry.half.srv,
                &entry.quarter.rtv,
                qw,
                qh,
                2.0,
            ),
            (
                &self.down_ps,
                &entry.quarter.srv,
                &entry.eighth.rtv,
                ew,
                eh,
                2.2,
            ),
            (
                &self.up_ps,
                &entry.eighth.srv,
                &entry.quarter.rtv,
                qw,
                qh,
                2.0,
            ),
            (
                &self.up_ps,
                &entry.quarter.srv,
                &entry.half.rtv,
                hw,
                hh,
                1.65,
            ),
        ];
        for (ps, src, dst, tw, th, off) in steps {
            run_blur_pass(context, ps, &self.cb, src, dst, tw, th, off)?;
        }

        entry.last_generation = input.generation;
        Some(&entry.half.srv)
    }

    fn acquire_slot(
        &mut self,
        device: &ID3D11Device,
        src_key: usize,
        w: u32,
        h: u32,
    ) -> Option<usize> {
        if let Some(pos) = self
            .pool
            .iter()
            .position(|p| p.src_key == src_key && p.width == w && p.height == h)
        {
            return Some(pos);
        }
        let pyramid = create_blur_pyramid(device, src_key, w, h).ok()?;
        if self.pool.len() >= MAX_BLUR_POOL
            && let Some((evict_idx, _)) = self
                .pool
                .iter()
                .enumerate()
                .min_by_key(|(_, p)| p.last_used)
        {
            self.pool[evict_idx] = pyramid;
            return Some(evict_idx);
        }
        self.pool.push(pyramid);
        Some(self.pool.len() - 1)
    }
}

fn create_blur_pyramid(
    device: &ID3D11Device,
    src_key: usize,
    w: u32,
    h: u32,
) -> Result<BlurPyramid, String> {
    let half = create_blur_target(device, (w / 2).max(1), (h / 2).max(1))?;
    let quarter = create_blur_target(device, (w / 4).max(1), (h / 4).max(1))?;
    let eighth = create_blur_target(device, (w / 8).max(1), (h / 8).max(1))?;
    Ok(BlurPyramid {
        src_key,
        width: w,
        height: h,
        last_generation: 0,
        last_used: 0,
        half,
        quarter,
        eighth,
    })
}

#[allow(clippy::too_many_arguments)]
fn run_blur_pass(
    context: &ID3D11DeviceContext,
    ps: &ID3D11PixelShader,
    cb: &ID3D11Buffer,
    src_srv: &ID3D11ShaderResourceView,
    dst_rtv: &ID3D11RenderTargetView,
    w: u32,
    h: u32,
    offset: f32,
) -> Option<()> {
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
        context
            .Map(cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))
            .ok()?;
        std::ptr::copy_nonoverlapping(&u, mapped.pData.cast::<BlurUniforms>(), 1);
        context.Unmap(cb, 0);
        context.OMSetRenderTargets(Some(&[Some(dst_rtv.clone())]), None);
        context.RSSetViewports(Some(&[vp]));
        context.PSSetShader(ps, None);
        context.PSSetShaderResources(0, Some(&[Some(src_srv.clone())]));
        context.Draw(3, 0);
        let null_srvs: [Option<ID3D11ShaderResourceView>; 1] = [None];
        context.PSSetShaderResources(0, Some(&null_srvs));
    }
    Some(())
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
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materials::d3d_helpers::{create_linear_sampler, create_vs};

    #[test]
    fn warp_blur_reuses_only_matching_nonzero_generation_region_and_source() {
        let gpu = crate::GpuDevice::create_warp(false).expect("WARP");
        let device = &gpu.device;
        let mut pass = KawaseBlurPass::new(device, None).unwrap();
        let a = create_blur_target(device, 64, 64).unwrap();
        let b = create_blur_target(device, 64, 64).unwrap();
        // SAFETY: the vertex object is built for the same device with validated DXBC.
        let vs = unsafe {
            create_vs(
                device,
                include_bytes!(concat!(env!("OUT_DIR"), "/fullscreen_vs.main.cso")),
            )
        }
        .unwrap();
        let sampler = unsafe { create_linear_sampler(device) }.unwrap();
        let mut input = BlurInput {
            device,
            context: &gpu.context,
            fullscreen_vs: &vs,
            sampler: &sampler,
            src_srv: &a.srv,
            generation: 1,
            width: 64,
            height: 64,
        };
        assert!(pass.blur_to_srv(&input).is_some());
        assert!(pass.blur_to_srv(&input).is_some());
        assert_eq!(pass.renders, 1);
        input.generation = 2;
        assert!(pass.blur_to_srv(&input).is_some());
        input.src_srv = &b.srv;
        assert!(pass.blur_to_srv(&input).is_some());
        input.width = 48;
        assert!(pass.blur_to_srv(&input).is_some());
        input.generation = 0;
        assert!(pass.blur_to_srv(&input).is_some());
        assert!(pass.blur_to_srv(&input).is_some());
        assert_eq!(pass.renders, 6);
    }
}
