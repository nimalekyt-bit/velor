pub mod aura_glow;
pub mod custom_hlsl;
pub mod d3d_helpers;
pub mod flat_minimal;
pub mod frosted_glass;
pub mod liquid_bubbles;
pub mod liquid_glass;
pub mod live_wallpaper;
pub mod native_backdrop;

pub use self::liquid_bubbles::{LiquidBubblesRequest, LiquidBubblesUniforms, MAX_GLASS_BUBBLES};

use config::ThemeConfig;
use core_types::MaterialKind;
use diagnostics::GpuScope;
use std::path::Path;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_VIEWPORT, ID3D11BlendState, ID3D11Buffer, ID3D11Device, ID3D11DeviceContext,
    ID3D11PixelShader, ID3D11RenderTargetView, ID3D11SamplerState, ID3D11ShaderResourceView,
    ID3D11VertexShader,
};

use self::d3d_helpers::{
    create_dynamic_cb, create_linear_sampler, create_premul_blend, create_ps, create_vs, update_cb,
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
    pub resonance: [[f32; 4]; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct IconQuadUniforms {
    pub surface_size: [f32; 2],
    pub rect_pos: [f32; 2],
    pub rect_size: [f32; 2],
    pub opacity: f32,
    pub highlight: f32,
    pub glow_color: [f32; 4],
    pub glow_color2: [f32; 4],
    pub glow_mode: f32,
    pub time_sec: f32,
    pub phase_offset: f32,
    pub active_energy: f32,
    pub glow_params: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct IndicatorUniforms {
    pub surface_size: [f32; 2],
    pub rect_pos: [f32; 2],
    pub rect_size: [f32; 2],
    pub _pad: [f32; 2],
    pub color: [f32; 4],
}

#[derive(Debug, Clone)]
pub struct IconDrawItem<'a> {
    pub rect_pos: [f32; 2],
    pub rect_size: [f32; 2],
    pub highlight: f32,
    pub opacity: f32,
    pub glow_color: [f32; 4],
    pub glow_color2: [f32; 4],
    pub glow_mode: f32,
    pub phase_offset: f32,
    pub active_energy: f32,
    pub glow_params: [f32; 4],
    pub srv: &'a ID3D11ShaderResourceView,
}

impl<'a> IconDrawItem<'a> {
    #[must_use]
    pub const fn plain(
        rect_pos: [f32; 2],
        rect_size: [f32; 2],
        highlight: f32,
        opacity: f32,
        srv: &'a ID3D11ShaderResourceView,
    ) -> Self {
        Self {
            rect_pos,
            rect_size,
            highlight,
            opacity,
            glow_color: [0.0; 4],
            glow_color2: [0.0; 4],
            glow_mode: 0.0,
            phase_offset: 0.0,
            active_energy: 0.0,
            glow_params: [1.0, 1.0, 0.0, 0.0],
            srv,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct IndicatorDrawItem {
    pub rect_pos: [f32; 2],
    pub rect_size: [f32; 2],
    pub color: [f32; 4],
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
    pub bg_generation: u64,
    pub frame: &'a MaterialFrameParams,
    pub icons: &'a [IconDrawItem<'a>],
    pub indicators: &'a [IndicatorDrawItem],
}

pub struct PanelRenderEngine {
    fullscreen_vs: ID3D11VertexShader,
    icon_vs: ID3D11VertexShader,
    icon_ps: ID3D11PixelShader,
    indicator_vs: ID3D11VertexShader,
    indicator_ps: ID3D11PixelShader,
    flat_ps: ID3D11PixelShader,
    frosted_ps: ID3D11PixelShader,
    liquid_ps: ID3D11PixelShader,
    aura_ps: ID3D11PixelShader,
    bubbles_ps: ID3D11PixelShader,
    blur_pass: KawaseBlurPass,
    custom_ps: Option<ID3D11PixelShader>,
    pub last_shader_error: Option<String>,
    material_cb: ID3D11Buffer,
    bubbles_cb: ID3D11Buffer,
    quad_cb: ID3D11Buffer,
    indicator_cb: ID3D11Buffer,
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
        let ind_vs_bytes = compile_or_embedded(
            shader_dir,
            "indicator.hlsl",
            include_str!("../../../../assets/shaders/indicator.hlsl"),
            "vs_main",
            "vs_5_0",
        )?;
        let ind_ps_bytes = compile_or_embedded(
            shader_dir,
            "indicator.hlsl",
            include_str!("../../../../assets/shaders/indicator.hlsl"),
            "ps_main",
            "ps_5_0",
        )?;

        let flat_ps_bytes = flat_minimal::compile_ps(shader_dir)?;
        let frosted_ps_bytes = frosted_glass::compile_ps(shader_dir)?;
        let liquid_ps_bytes = liquid_glass::compile_ps(shader_dir)?;
        let aura_ps_bytes = aura_glow::compile_ps(shader_dir)?;
        let bubbles_ps_bytes = liquid_bubbles::compile_ps(shader_dir)?;
        let blur_pass = KawaseBlurPass::new(device, shader_dir)?;

        unsafe {
            Ok(Self {
                fullscreen_vs: create_vs(device, &vs_bytes)?,
                icon_vs: create_vs(device, &icon_vs_bytes)?,
                icon_ps: create_ps(device, &icon_ps_bytes)?,
                indicator_vs: create_vs(device, &ind_vs_bytes)?,
                indicator_ps: create_ps(device, &ind_ps_bytes)?,
                flat_ps: create_ps(device, &flat_ps_bytes)?,
                frosted_ps: create_ps(device, &frosted_ps_bytes)?,
                liquid_ps: create_ps(device, &liquid_ps_bytes)?,
                aura_ps: create_ps(device, &aura_ps_bytes)?,
                bubbles_ps: create_ps(device, &bubbles_ps_bytes)?,
                blur_pass,
                custom_ps: None,
                last_shader_error: None,
                material_cb: create_dynamic_cb(device, std::mem::size_of::<MaterialUniforms>())?,
                bubbles_cb: create_dynamic_cb(
                    device,
                    std::mem::size_of::<LiquidBubblesUniforms>(),
                )?,
                quad_cb: create_dynamic_cb(device, std::mem::size_of::<IconQuadUniforms>())?,
                indicator_cb: create_dynamic_cb(device, std::mem::size_of::<IndicatorUniforms>())?,
                sampler: create_linear_sampler(device)?,
                premul_blend: create_premul_blend(device)?,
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
            MaterialKind::LiquidGlass
                | MaterialKind::FrostedGlass
                | MaterialKind::NativeBackdrop
                | MaterialKind::AuraGlow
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
                    generation: req.bg_generation,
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

            if req.frame.uniforms.dim_factor > 0.001 {
                self.draw_material_pass(context, req.bg_srv, blurred_srv.as_ref(), req.frame);
            }
            if !req.icons.is_empty() {
                self.draw_icons_pass(context, req.frame, req.icons);
            }
            if !req.indicators.is_empty() {
                self.draw_indicators_pass(context, req.frame, req.indicators);
            }
        }
    }

    pub fn render_liquid_bubbles(
        &mut self,
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
        req: &LiquidBubblesRequest<'_>,
    ) {
        let clear_rgba = [0.0_f32, 0.0, 0.0, 0.0];
        let viewport = D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: req.width.max(1) as f32,
            Height: req.height.max(1) as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        let blurred_srv = req.bg_srv.and_then(|src| {
            self.blur_pass
                .blur_to_srv(&BlurInput {
                    device,
                    context,
                    fullscreen_vs: &self.fullscreen_vs,
                    sampler: &self.sampler,
                    src_srv: src,
                    width: req.width,
                    height: req.height,
                    generation: req.bg_generation,
                })
                .cloned()
        });
        unsafe {
            context.OMSetRenderTargets(Some(&[Some(req.rtv.clone())]), None);
            context.ClearRenderTargetView(req.rtv, &clear_rgba);
            context.RSSetViewports(Some(&[viewport]));
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.OMSetBlendState(&self.premul_blend, None, u32::MAX);
            context.VSSetShader(&self.fullscreen_vs, None);
            liquid_bubbles::draw_bubbles(
                context,
                &self.bubbles_ps,
                &self.bubbles_cb,
                &self.sampler,
                req.bg_srv,
                blurred_srv.as_ref(),
                &req.uniforms,
            );
            if !req.icons.is_empty() {
                self.draw_icons_with_params(
                    context,
                    req.uniforms.surface_size,
                    req.uniforms.alpha,
                    req.uniforms.time_sec,
                    req.icons,
                );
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
                MaterialKind::FlatMinimal => &self.flat_ps,
                MaterialKind::FrostedGlass | MaterialKind::NativeBackdrop => &self.frosted_ps,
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
        unsafe {
            self.draw_icons_with_params(
                context,
                frame.uniforms.surface_size,
                frame.uniforms.dim_factor,
                frame.uniforms.time_sec,
                icons,
            );
        }
    }

    unsafe fn draw_icons_with_params(
        &self,
        context: &ID3D11DeviceContext,
        surface_size: [f32; 2],
        dim_factor: f32,
        time_sec: f32,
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
                    surface_size,
                    rect_pos: icon.rect_pos,
                    rect_size: icon.rect_size,
                    opacity: dim_factor * icon.opacity,
                    highlight: icon.highlight,
                    glow_color: icon.glow_color,
                    glow_color2: icon.glow_color2,
                    glow_mode: icon.glow_mode,
                    time_sec,
                    phase_offset: icon.phase_offset,
                    active_energy: icon.active_energy,
                    glow_params: icon.glow_params,
                };
                update_cb(context, &self.quad_cb, &q);
                context.PSSetShaderResources(0, Some(&[Some(icon.srv.clone())]));
                context.Draw(6, 0);
            }
            let null_srv: [Option<ID3D11ShaderResourceView>; 1] = [None];
            context.PSSetShaderResources(0, Some(&null_srv));
        }
    }

    unsafe fn draw_indicators_pass(
        &self,
        context: &ID3D11DeviceContext,
        frame: &MaterialFrameParams,
        indicators: &[IndicatorDrawItem],
    ) {
        let _ind_scope = GpuScope::begin(context, "Velor::IndicatorsPass");
        unsafe {
            context.VSSetShader(&self.indicator_vs, None);
            context.PSSetShader(&self.indicator_ps, None);
            context.VSSetConstantBuffers(0, Some(&[Some(self.indicator_cb.clone())]));
            context.PSSetConstantBuffers(0, Some(&[Some(self.indicator_cb.clone())]));
            for ind in indicators {
                let u = IndicatorUniforms {
                    surface_size: frame.uniforms.surface_size,
                    rect_pos: ind.rect_pos,
                    rect_size: ind.rect_size,
                    _pad: [0.0, 0.0],
                    color: [
                        ind.color[0],
                        ind.color[1],
                        ind.color[2],
                        ind.color[3] * frame.uniforms.dim_factor,
                    ],
                };
                update_cb(context, &self.indicator_cb, &u);
                context.Draw(6, 0);
            }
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
        .replace(
            "#include \"common/resonance.hlsl\"",
            include_str!("../../../../assets/shaders/common/resonance.hlsl"),
        )
        .replace("#include \"common/color_space.hlsl\"", color)
}

mod composite;
