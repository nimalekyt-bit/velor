use super::*;
impl PanelRenderEngine {
    pub fn composite_icons(&self, req: &RenderFrameRequest<'_>) {
        let context = req.context;
        // SAFETY: D2D finished its draw on this backbuffer. Restore the D3D
        // bindings explicitly before compositing original icon texels.
        unsafe {
            context.OMSetRenderTargets(Some(&[Some(req.rtv.clone())]), None);
            context.RSSetViewports(Some(&[
                windows::Win32::Graphics::Direct3D11::D3D11_VIEWPORT {
                    Width: req.width as f32,
                    Height: req.height as f32,
                    MaxDepth: 1.,
                    ..Default::default()
                },
            ]));
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.OMSetBlendState(&self.premul_blend, None, u32::MAX);
            self.draw_icons_pass(context, req.frame, req.icons);
        }
    }
}
