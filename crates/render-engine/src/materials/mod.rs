pub mod aura_glow;
pub mod custom_hlsl;
pub mod flat_minimal;
pub mod frosted_glass;
pub mod liquid_glass;
pub mod native_backdrop;

use config::ThemeConfig;
use core_types::MaterialKind;
use diagnostics::GpuScope;
use std::path::Path;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BLEND_DESC, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE,
    D3D11_BLEND_OP_ADD, D3D11_BUFFER_DESC, D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_COMPARISON_ALWAYS,
    D3D11_CPU_ACCESS_WRITE, D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_MAP_WRITE_DISCARD,
    D3D11_MAPPED_SUBRESOURCE, D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SAMPLER_DESC,
    D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_USAGE_DYNAMIC, D3D11_VIEWPORT, ID3D11BlendState,
    ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11PixelShader, ID3D11RenderTargetView,
    ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11VertexShader,
};

use crate::blur_pass::{BlurInput, KawaseBlurPass};
use crate::shader_compiler::compile_hlsl_source;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct MaterialUniforms {
    pub surface_size: [f32; 2],
    pub panel_center: [f32; 2],
    pub panel_half_size: [f32; 2],
    pub cursor_pos: [f32; 2],
    pub tint_color: [f32; 4],
    pub rim_color: [f32; 4],
    pub accent_color: [f32; 4],
    pub corner_radius: f32,
    pub squircle_power: f32,
    pub refraction_ior: f32,
    pub chromatic_aberration: f32,
    pub specular_strength: f32,
    pub background_luma: f32,
    pub dim_factor: f32,
    pub time_sec: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct IconQuadUniforms {
    pub surface_size: [f32; 2],
    pub rect_pos: [f32; 2],
    pub rect_size: [f32; 2],
    pub opacity: f32,
    pub highlight: f32,
}

#[derive(Debug, Clone)]
pub struct IconDrawItem<'a> {
    pub rect_pos: [f32; 2],
    pub rect_size: [f32; 2],
    pub highlight: f32,
    pub srv: &'a ID3D11ShaderResourceView,
}

#[derive(Debug, Clone)]
pub struct MaterialFrameParams {
    pub theme: ThemeConfig,
    pub uniforms: MaterialUniforms,
}

pub struct RenderFrameRequest<'a> {
    pub device: &'a ID3D11Device,
    pub context: &'a ID3D11DeviceContext,
    pub rtv: &'a ID3D11RenderTargetView,
    pub width: u32,
    pub height: u32,
    pub bg_srv: Option<&'a ID3D11ShaderResourceView>,
    pub frame: &'a MaterialFrameParams,
    pub icons: &'a [IconDrawItem<'a>],
}

pub struct PanelRenderEngine {
    fullscreen_vs: ID3D11VertexShader,
    icon_vs: ID3D11VertexShader,
    icon_ps: ID3D11PixelShader,
    flat_ps: ID3D11PixelShader,
    frosted_ps: ID3D11PixelShader,
    liquid_ps: ID3D11PixelShader,
    aura_ps: ID3D11PixelShader,
    blur_pass: KawaseBlurPass,
    custom_ps: Option<ID3D11PixelShader>,
    pub last_shader_error: Option<String>,
    material_cb: ID3D11Buffer,
    quad_cb: ID3D11Buffer,
    sampler: ID3D11SamplerState,
    premul_blend: ID3D11BlendState,
}

impl PanelRenderEngine {
    pub fn new(device: &ID3D11Device, shader_dir: Option<&Path>) -> Result<Self, String> {
        let vs_bytes = compile_or_embedded(
            shader_dir,
            "fullscreen_vs.hlsl",
            include_str!("../../../../assets/shaders/fullscreen_vs.hlsl"),
            "main",
            "vs_5_0",
        )?;
        let icon_vs_bytes = compile_or_embedded(
            shader_dir,
            "icon_quad.hlsl",
            include_str!("../../../../assets/shaders/icon_quad.hlsl"),
            "vs_main",
            "vs_5_0",
        )?;
        let icon_ps_bytes = compile_or_embedded(
            shader_dir,
            "icon_quad.hlsl",
            include_str!("../../../../assets/shaders/icon_quad.hlsl"),
            "ps_main",
            "ps_5_0",
        )?;

        let flat_ps_bytes = flat_minimal::compile_ps(shader_dir)?;
        let frosted_ps_bytes = frosted_glass::compile_ps(shader_dir)?;
        let liquid_ps_bytes = liquid_glass::compile_ps(shader_dir)?;
        let aura_ps_bytes = aura_glow::compile_ps(shader_dir)?;
        let blur_pass = KawaseBlurPass::new(device, shader_dir)?;

        // SAFETY: Creating D3D11 shader objects, dynamic constant buffers, sampler and premultiplied blend state.
        unsafe {
            let mut fullscreen_vs = None;
            device
                .CreateVertexShader(&vs_bytes, None, Some(&mut fullscreen_vs))
                .map_err(|e| e.to_string())?;
            let mut icon_vs = None;
            device
                .CreateVertexShader(&icon_vs_bytes, None, Some(&mut icon_vs))
                .map_err(|e| e.to_string())?;
            let mut icon_ps = None;
            device
                .CreatePixelShader(&icon_ps_bytes, None, Some(&mut icon_ps))
                .map_err(|e| e.to_string())?;

            let flat_ps = create_ps(device, &flat_ps_bytes)?;
            let frosted_ps = create_ps(device, &frosted_ps_bytes)?;
            let liquid_ps = create_ps(device, &liquid_ps_bytes)?;
            let aura_ps = create_ps(device, &aura_ps_bytes)?;

            let material_cb = create_dynamic_cb(device, std::mem::size_of::<MaterialUniforms>())?;
            let quad_cb = create_dynamic_cb(device, std::mem::size_of::<IconQuadUniforms>())?;
            let sampler = create_linear_sampler(device)?;
            let premul_blend = create_premul_blend(device)?;

            Ok(Self {
                fullscreen_vs: fullscreen_vs.expect("fullscreen_vs"),
                icon_vs: icon_vs.expect("icon_vs"),
                icon_ps: icon_ps.expect("icon_ps"),
                flat_ps,
                frosted_ps,
                liquid_ps,
                aura_ps,
                blur_pass,
                custom_ps: None,
                last_shader_error: None,
                material_cb,
                quad_cb,
                sampler,
                premul_blend,
            })
        }
    }

    pub fn try_hot_reload_liquid(&mut self, device: &ID3D11Device, shader_dir: &Path) {
        match liquid_glass::compile_ps(Some(shader_dir)) {
            Ok(bytes) => {
                if let Ok(ps) = unsafe { create_ps(device, &bytes) } {
                    self.liquid_ps = ps;
                    self.last_shader_error = None;
                }
            }
            Err(err) => {
                self.last_shader_error = Some(err);
            }
        }
    }

    pub fn render_frame(&mut self, req: &RenderFrameRequest<'_>) {
        let context = req.context;
        let _frame_scope = GpuScope::begin(context, "Velor::RenderFrame");
        let clear_rgba = [0.0_f32, 0.0, 0.0, 0.0];
        let viewport = D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: req.width.max(1) as f32,
            Height: req.height.max(1) as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };

        let needs_blur = matches!(
            req.frame.theme.material,
            MaterialKind::LiquidGlass | MaterialKind::FrostedGlass | MaterialKind::AuraGlow
        );
        let blurred_srv = if needs_blur && let Some(src) = req.bg_srv {
            self.blur_pass
                .blur_to_srv(&BlurInput {
                    device: req.device,
                    context,
                    fullscreen_vs: &self.fullscreen_vs,
                    sampler: &self.sampler,
                    src_srv: src,
                    width: req.width,
                    height: req.height,
                })
                .cloned()
        } else {
            None
        };

        unsafe {
            context.OMSetRenderTargets(Some(&[Some(req.rtv.clone())]), None);
            context.ClearRenderTargetView(req.rtv, &clear_rgba);
            context.RSSetViewports(Some(&[viewport]));
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.OMSetBlendState(&self.premul_blend, None, u32::MAX);

            self.draw_material_pass(context, req.bg_srv, blurred_srv.as_ref(), req.frame);
            if !req.icons.is_empty() {
                self.draw_icons_pass(context, req.frame, req.icons);
            }
        }
    }

    unsafe fn draw_material_pass(
        &self,
        context: &ID3D11DeviceContext,
        bg_srv: Option<&ID3D11ShaderResourceView>,
        blurred_srv: Option<&ID3D11ShaderResourceView>,
        frame: &MaterialFrameParams,
    ) {
        let _mat_scope = GpuScope::begin(context, "Velor::MaterialPass");
        unsafe {
            update_cb(context, &self.material_cb, &frame.uniforms);
            context.VSSetShader(&self.fullscreen_vs, None);
            let ps = match frame.theme.material {
                MaterialKind::FlatMinimal | MaterialKind::NativeBackdrop => &self.flat_ps,
                MaterialKind::FrostedGlass => &self.frosted_ps,
                MaterialKind::LiquidGlass => &self.liquid_ps,
                MaterialKind::AuraGlow => &self.aura_ps,
                MaterialKind::CustomHlsl => self.custom_ps.as_ref().unwrap_or(&self.liquid_ps),
            };
            context.PSSetShader(ps, None);
            context.PSSetConstantBuffers(0, Some(&[Some(self.material_cb.clone())]));
            context.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));

            match (frame.theme.material, bg_srv, blurred_srv) {
                (MaterialKind::LiquidGlass, Some(sharp), Some(blur)) => {
                    context
                        .PSSetShaderResources(0, Some(&[Some(sharp.clone()), Some(blur.clone())]));
                }
                (_, Some(sharp), Some(blur)) => {
                    context
                        .PSSetShaderResources(0, Some(&[Some(blur.clone()), Some(sharp.clone())]));
                }
                (_, Some(sharp), None) => {
                    context
                        .PSSetShaderResources(0, Some(&[Some(sharp.clone()), Some(sharp.clone())]));
                }
                _ => {}
            }
            context.Draw(3, 0);
            let null_srvs: [Option<ID3D11ShaderResourceView>; 2] = [None, None];
            context.PSSetShaderResources(0, Some(&null_srvs));
        }
    }

    unsafe fn draw_icons_pass(
        &self,
        context: &ID3D11DeviceContext,
        frame: &MaterialFrameParams,
        icons: &[IconDrawItem<'_>],
    ) {
        let _icon_scope = GpuScope::begin(context, "Velor::IconsPass");
        unsafe {
            context.VSSetShader(&self.icon_vs, None);
            context.PSSetShader(&self.icon_ps, None);
            context.VSSetConstantBuffers(0, Some(&[Some(self.quad_cb.clone())]));
            context.PSSetConstantBuffers(0, Some(&[Some(self.quad_cb.clone())]));
            context.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            for icon in icons {
                let q = IconQuadUniforms {
                    surface_size: frame.uniforms.surface_size,
                    rect_pos: icon.rect_pos,
                    rect_size: icon.rect_size,
                    opacity: frame.uniforms.dim_factor,
                    highlight: icon.highlight,
                };
                update_cb(context, &self.quad_cb, &q);
                context.PSSetShaderResources(0, Some(&[Some(icon.srv.clone())]));
                context.Draw(6, 0);
            }
            let null_srv: [Option<ID3D11ShaderResourceView>; 1] = [None];
            context.PSSetShaderResources(0, Some(&null_srv));
        }
    }
}

pub(crate) fn compile_or_embedded(
    shader_dir: Option<&Path>,
    filename: &str,
    embedded_src: &str,
    entry: &str,
    profile: &str,
) -> Result<Vec<u8>, String> {
    if let Some(dir) = shader_dir {
        let p = dir.join(filename);
        if p.exists()
            && let Ok(src) = std::fs::read_to_string(&p)
        {
            return compile_hlsl_source(&src, filename, Some(dir), entry, profile)
                .map_err(|e| e.message);
        }
    }
    let expanded = inline_embedded_commons(embedded_src);
    compile_hlsl_source(&expanded, filename, None, entry, profile).map_err(|e| e.message)
}

fn inline_embedded_commons(src: &str) -> String {
    let sdf = include_str!("../../../../assets/shaders/common/sdf.hlsl");
    let color = include_str!("../../../../assets/shaders/common/color_space.hlsl");
    src.replace("#include \"common/sdf.hlsl\"", sdf)
        .replace("#include \"common/color_space.hlsl\"", color)
}

unsafe fn create_ps(device: &ID3D11Device, bytes: &[u8]) -> Result<ID3D11PixelShader, String> {
    let mut ps = None;
    unsafe {
        device
            .CreatePixelShader(bytes, None, Some(&mut ps))
            .map_err(|e| e.to_string())?;
    }
    ps.ok_or_else(|| "missing pixel shader".to_owned())
}

unsafe fn create_dynamic_cb(
    device: &ID3D11Device,
    byte_width: usize,
) -> Result<ID3D11Buffer, String> {
    let aligned = byte_width.div_ceil(16) * 16;
    let desc = D3D11_BUFFER_DESC {
        ByteWidth: aligned as u32,
        Usage: D3D11_USAGE_DYNAMIC,
        BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
        ..Default::default()
    };
    let mut buf = None;
    unsafe {
        device
            .CreateBuffer(&desc, None, Some(&mut buf))
            .map_err(|e| e.to_string())?;
    }
    buf.ok_or_else(|| "missing dynamic cbuffer".to_owned())
}

unsafe fn update_cb<T: Copy>(context: &ID3D11DeviceContext, buf: &ID3D11Buffer, data: &T) {
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    unsafe {
        if context
            .Map(buf, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))
            .is_ok()
        {
            std::ptr::copy_nonoverlapping(data, mapped.pData.cast::<T>(), 1);
            context.Unmap(buf, 0);
        }
    }
}

unsafe fn create_linear_sampler(device: &ID3D11Device) -> Result<ID3D11SamplerState, String> {
    let desc = D3D11_SAMPLER_DESC {
        Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
        AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
        AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
        AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
        ComparisonFunc: D3D11_COMPARISON_ALWAYS,
        MaxLOD: f32::MAX,
        ..Default::default()
    };
    let mut sampler = None;
    unsafe {
        device
            .CreateSamplerState(&desc, Some(&mut sampler))
            .map_err(|e| e.to_string())?;
    }
    sampler.ok_or_else(|| "missing sampler".to_owned())
}

unsafe fn create_premul_blend(device: &ID3D11Device) -> Result<ID3D11BlendState, String> {
    let mut desc = D3D11_BLEND_DESC::default();
    desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
        BlendEnable: true.into(),
        SrcBlend: D3D11_BLEND_ONE,
        DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
        BlendOp: D3D11_BLEND_OP_ADD,
        SrcBlendAlpha: D3D11_BLEND_ONE,
        DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
        BlendOpAlpha: D3D11_BLEND_OP_ADD,
        RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
    };
    let mut blend = None;
    unsafe {
        device
            .CreateBlendState(&desc, Some(&mut blend))
            .map_err(|e| e.to_string())?;
    }
    blend.ok_or_else(|| "missing blend state".to_owned())
}
