use crate::materials::d3d_helpers::update_cb;
use crate::materials::{IconDrawItem, compile_or_embedded};
use diagnostics::GpuScope;
use std::path::Path;
use windows::Win32::Graphics::Direct3D11::{
    ID3D11Buffer, ID3D11DeviceContext, ID3D11PixelShader, ID3D11RenderTargetView,
    ID3D11SamplerState, ID3D11ShaderResourceView,
};

pub const MAX_GLASS_BUBBLES: usize = 16;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct LiquidBubblesUniforms {
    pub surface_size: [f32; 2],
    pub count: f32,
    pub alpha: f32,
    pub tint_color: [f32; 4],
    pub rim_color: [f32; 4],
    pub time_sec: f32,
    pub has_live_bg: f32,
    pub cursor_px: [f32; 2],
    pub rects: [[f32; 4]; MAX_GLASS_BUBBLES],
    pub sound: [f32; 4],
    pub sound_glass: [f32; 4],
    pub radii_flags: [[f32; 4]; MAX_GLASS_BUBBLES],
}

pub struct LiquidBubblesRequest<'a> {
    pub rtv: &'a ID3D11RenderTargetView,
    pub width: u32,
    pub height: u32,
    pub bg_srv: Option<&'a ID3D11ShaderResourceView>,
    pub bg_generation: u64,
    pub uniforms: LiquidBubblesUniforms,
    pub icons: &'a [IconDrawItem<'a>],
}

pub fn compile_ps(shader_dir: Option<&Path>) -> Result<Vec<u8>, String> {
    compile_or_embedded(
        shader_dir,
        "liquid_bubbles.hlsl",
        include_bytes!(concat!(env!("OUT_DIR"), "/liquid_bubbles.main.cso")),
        "main",
        "ps_5_0",
    )
}

pub(crate) unsafe fn draw_bubbles(
    context: &ID3D11DeviceContext,
    bubbles_ps: &ID3D11PixelShader,
    bubbles_cb: &ID3D11Buffer,
    sampler: &ID3D11SamplerState,
    bg_srv: Option<&ID3D11ShaderResourceView>,
    blurred_srv: Option<&ID3D11ShaderResourceView>,
    uniforms: &LiquidBubblesUniforms,
) {
    let _scope = GpuScope::begin(context, "Velor::LiquidBubblesPass");
    unsafe {
        update_cb(context, bubbles_cb, uniforms);
        context.PSSetShader(bubbles_ps, None);
        context.PSSetConstantBuffers(0, Some(&[Some(bubbles_cb.clone())]));
        context.PSSetSamplers(0, Some(&[Some(sampler.clone())]));
        match (bg_srv, blurred_srv) {
            (Some(sharp), Some(blur)) => {
                context.PSSetShaderResources(0, Some(&[Some(sharp.clone()), Some(blur.clone())]));
            }
            (Some(sharp), None) => {
                context.PSSetShaderResources(0, Some(&[Some(sharp.clone()), Some(sharp.clone())]));
            }
            _ => {}
        }
        context.Draw(3, 0);
        let null_srvs: [Option<ID3D11ShaderResourceView>; 2] = [None, None];
        context.PSSetShaderResources(0, Some(&null_srvs));
    }
}
