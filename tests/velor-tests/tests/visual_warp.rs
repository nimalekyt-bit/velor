use config::ThemeConfig;
use render_engine::GpuDevice;
use render_engine::materials::{
    MaterialFrameParams, MaterialUniforms, PanelRenderEngine, RenderFrameRequest,
};
use std::path::PathBuf;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};

#[test]
fn headless_warp_renders_valid_pixels_for_materials() {
    let gpu = GpuDevice::create_warp(false).expect("WARP device");
    let shader_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
        .join("shaders");
    let mut engine = PanelRenderEngine::new(&gpu.device, Some(&shader_dir)).expect("render engine");

    let width = 640_u32;
    let height = 96_u32;
    let (rt_tex, rtv, staging) = create_warp_targets(&gpu, width, height);

    for theme_id in ["liquid_glass_dark", "macos_frosted", "hypr_minimal"] {
        let alpha = render_and_sample_center(
            &gpu,
            &mut engine,
            &rt_tex,
            &rtv,
            &staging,
            width,
            height,
            theme_id,
        );
        assert!(
            alpha > 20,
            "{theme_id} rendered transparent center alpha={alpha}"
        );
    }
}

fn create_warp_targets(
    gpu: &GpuDevice,
    width: u32,
    height: u32,
) -> (
    windows::Win32::Graphics::Direct3D11::ID3D11Texture2D,
    windows::Win32::Graphics::Direct3D11::ID3D11RenderTargetView,
    windows::Win32::Graphics::Direct3D11::ID3D11Texture2D,
) {
    let rt_desc = D3D11_TEXTURE2D_DESC {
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
        BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
        ..Default::default()
    };
    let staging_desc = D3D11_TEXTURE2D_DESC {
        Usage: D3D11_USAGE_STAGING,
        BindFlags: 0,
        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
        ..rt_desc
    };

    unsafe {
        let mut rt_tex = None;
        gpu.device
            .CreateTexture2D(&rt_desc, None, Some(&mut rt_tex))
            .expect("rt tex");
        let rt_tex = rt_tex.unwrap();
        let mut rtv = None;
        gpu.device
            .CreateRenderTargetView(&rt_tex, None, Some(&mut rtv))
            .expect("rtv");
        let mut staging = None;
        gpu.device
            .CreateTexture2D(&staging_desc, None, Some(&mut staging))
            .expect("staging tex");
        (rt_tex, rtv.unwrap(), staging.unwrap())
    }
}

#[allow(clippy::too_many_arguments)]
fn render_and_sample_center(
    gpu: &GpuDevice,
    engine: &mut PanelRenderEngine,
    rt_tex: &windows::Win32::Graphics::Direct3D11::ID3D11Texture2D,
    rtv: &windows::Win32::Graphics::Direct3D11::ID3D11RenderTargetView,
    staging: &windows::Win32::Graphics::Direct3D11::ID3D11Texture2D,
    width: u32,
    height: u32,
    theme_id: &str,
) -> u8 {
    let theme = ThemeConfig::builtin(theme_id).expect("theme");
    let uniforms = MaterialUniforms {
        surface_size: [width as f32, height as f32],
        panel_center: [width as f32 * 0.5, height as f32 * 0.5],
        panel_half_size: [260.0, 34.0],
        cursor_pos: [width as f32 * 0.5, height as f32 * 0.5],
        tint_color: theme.tint_color,
        rim_color: theme.rim_color,
        accent_color: theme.accent_color,
        corner_radius: theme.corner_radius,
        squircle_power: theme.squircle_power,
        refraction_ior: theme.refraction_ior,
        chromatic_aberration: theme.chromatic_aberration,
        specular_strength: theme.specular_strength,
        background_luma: -1.0,
        dim_factor: 1.0,
        time_sec: 0.1,
        resonance: Default::default(),
    };
    let frame_params = MaterialFrameParams { theme, uniforms };
    engine.render_frame(&RenderFrameRequest {
        device: &gpu.device,
        context: &gpu.context,
        rtv,
        width,
        height,
        bg_srv: None,
        bg_generation: 0,
        frame: &frame_params,
        icons: &[],
        indicators: &[],
    });

    unsafe {
        gpu.context.CopyResource(staging, rt_tex);
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        gpu.context
            .Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
            .expect("map");
        let row = std::slice::from_raw_parts(
            mapped.pData.cast::<u8>(),
            (mapped.RowPitch * height) as usize,
        );
        let center_offset = ((height / 2) * mapped.RowPitch + (width / 2) * 4) as usize;
        let alpha = row[center_offset + 3];
        gpu.context.Unmap(staging, 0);
        alpha
    }
}

#[path = "visual_warp/pill.rs"]
mod pill;

#[path = "visual_warp/dock.rs"]
mod dock;

#[path = "visual_warp/wallpaper.rs"]
mod wallpaper;

fn read_pixels(
    gpu: &GpuDevice,
    texture: &windows::Win32::Graphics::Direct3D11::ID3D11Texture2D,
    staging: &windows::Win32::Graphics::Direct3D11::ID3D11Texture2D,
    w: u32,
    h: u32,
) -> Vec<u8> {
    // SAFETY: staging is a W by H BGRA texture. Copy only the used pixels of each row.
    unsafe {
        gpu.context.CopyResource(staging, texture);
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        gpu.context
            .Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
            .unwrap();
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            pixels.extend_from_slice(std::slice::from_raw_parts(
                mapped
                    .pData
                    .cast::<u8>()
                    .add((y * mapped.RowPitch) as usize),
                (w * 4) as usize,
            ));
        }
        gpu.context.Unmap(staging, 0);
        pixels
    }
}
