//! Draw onto the existing surface, never clearing the bar or rendering a
//! second fullscreen glass pass. The D3D viewport bounds work to the capsule.
use super::{
    D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, D3D11_VIEWPORT, ID3D11Buffer, ID3D11Device,
    ID3D11DeviceContext, ID3D11PixelShader, ID3D11RenderTargetView, ID3D11ShaderResourceView,
    PanelRenderEngine, create_dynamic_cb, create_ps, update_cb,
};
use crate::{
    capture_dxgi::DesktopCaptureRoi,
    glass::{Pill, unit},
};

pub(super) struct PillPass {
    shader: ID3D11PixelShader,
    cb: ID3D11Buffer,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Uniforms {
    rect: [f32; 4],
    accent: [f32; 3],
    opacity: f32,
    radius: f32,
    bass: f32,
    phase: f32,
    frost: f32,
    texel: [f32; 2],
    has_bg: f32,
    cover: f32,
}
impl PillPass {
    pub(super) fn new(device: &ID3D11Device) -> Result<Self, String> {
        let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/live_pill.main.cso"));
        // SAFETY: precompiled ps_5_0 bytecode, matching aligned b0 layout.
        unsafe {
            Ok(Self {
                shader: create_ps(device, bytes)?,
                cb: create_dynamic_cb(device, size_of::<Uniforms>())?,
            })
        }
    }
}

impl Uniforms {
    fn new(p: &Pill, bg: Option<&DesktopCaptureRoi>) -> Self {
        let [w, h] = bg.map_or([1, 1], DesktopCaptureRoi::size);
        let bass = if p.reduced || p.on_battery || p.bass < 0.015 {
            0.
        } else {
            unit(p.bass)
        };
        Self {
            rect: p.rect,
            accent: p.accent.map(unit),
            opacity: unit(p.opacity),
            radius: p.radius.max(0.).min(p.rect[2].min(p.rect[3]) * 0.5),
            bass,
            phase: if bass > 0. && p.time_sec.is_finite() {
                p.time_sec
            } else {
                0.
            },
            frost: unit(p.frost),
            texel: [1. / w as f32, 1. / h as f32],
            has_bg: if bg.is_some() { 1. } else { 0. },
            cover: 0.,
        }
    }
}
impl PanelRenderEngine {
    /// Local coordinates in physical pixels. Draw after the bar, before D2D.
    pub fn draw_pill(
        &self,
        ctx: &ID3D11DeviceContext,
        rtv: &ID3D11RenderTargetView,
        capture: Option<&DesktopCaptureRoi>,
        pill: &Pill,
    ) {
        let bg = capture.filter(|c| c.has_valid_frame);
        self.composite_pill(
            ctx,
            rtv,
            bg.map(DesktopCaptureRoi::srv),
            Uniforms::new(pill, bg),
        );
    }

    /// Draw an uploaded cover with an antialiased mask, using the same resource
    /// bindings and coordinate convention as the glass. No secondary window.
    pub fn draw_cover(
        &self,
        ctx: &ID3D11DeviceContext,
        rtv: &ID3D11RenderTargetView,
        srv: &ID3D11ShaderResourceView,
        rect: [f32; 4],
        radius: f32,
        opacity: f32,
    ) {
        let mut u = Uniforms::new(
            &Pill {
                rect,
                radius,
                opacity,
                ..Pill::default()
            },
            None,
        );
        u.cover = 1.;
        self.composite_pill(ctx, rtv, Some(srv), u);
    }

    fn composite_pill(
        &self,
        ctx: &ID3D11DeviceContext,
        rtv: &ID3D11RenderTargetView,
        texture: Option<&ID3D11ShaderResourceView>,
        u: Uniforms,
    ) {
        let [x, y, w, h] = u.rect;
        if u.opacity == 0. || w <= 0. || h <= 0. || !u.rect.into_iter().all(f32::is_finite) {
            return;
        }
        let pad = if u.cover > 0. { 1. } else { 4. };
        let view = D3D11_VIEWPORT {
            TopLeftX: (x - pad).floor(),
            TopLeftY: (y - pad).floor(),
            Width: (x + w + pad).ceil() - (x - pad).floor(),
            Height: (y + h + pad).ceil() - (y - pad).floor(),
            MaxDepth: 1.,
            ..Default::default()
        };
        // SAFETY: same-device render targets and shader input views are distinct.
        // Fullscreen VS generates its triangle from SV_VertexID in this viewport.
        unsafe {
            update_cb(ctx, &self.pill.cb, &u);
            ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            ctx.RSSetViewports(Some(&[view]));
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.OMSetBlendState(&self.premul_blend, None, u32::MAX);
            ctx.VSSetShader(&self.fullscreen_vs, None);
            ctx.PSSetShader(&self.pill.shader, None);
            ctx.PSSetConstantBuffers(0, Some(&[Some(self.pill.cb.clone())]));
            ctx.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            ctx.PSSetShaderResources(0, Some(&[texture.cloned()]));
            ctx.Draw(3, 0);
            ctx.PSSetShaderResources(0, Some(&[None]));
        }
    }
}
