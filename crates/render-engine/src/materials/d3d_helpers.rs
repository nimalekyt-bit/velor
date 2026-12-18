use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BLEND_DESC, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE,
    D3D11_BLEND_OP_ADD, D3D11_BUFFER_DESC, D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_COMPARISON_ALWAYS,
    D3D11_CPU_ACCESS_WRITE, D3D11_FILTER_ANISOTROPIC, D3D11_MAP_WRITE_DISCARD,
    D3D11_MAPPED_SUBRESOURCE, D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SAMPLER_DESC,
    D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_USAGE_DYNAMIC, ID3D11BlendState, ID3D11Buffer, ID3D11Device,
    ID3D11DeviceContext, ID3D11PixelShader, ID3D11SamplerState, ID3D11VertexShader,
};

pub(crate) unsafe fn create_vs(
    device: &ID3D11Device,
    bytes: &[u8],
) -> Result<ID3D11VertexShader, String> {
    let mut vs = None;
    unsafe {
        device
            .CreateVertexShader(bytes, None, Some(&mut vs))
            .map_err(|e| e.to_string())?;
    }
    vs.ok_or_else(|| "missing vertex shader".to_owned())
}

pub(crate) unsafe fn create_ps(
    device: &ID3D11Device,
    bytes: &[u8],
) -> Result<ID3D11PixelShader, String> {
    let mut ps = None;
    unsafe {
        device
            .CreatePixelShader(bytes, None, Some(&mut ps))
            .map_err(|e| e.to_string())?;
    }
    ps.ok_or_else(|| "missing pixel shader".to_owned())
}

pub(crate) unsafe fn create_dynamic_cb(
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

pub(crate) unsafe fn update_cb<T: Copy>(
    context: &ID3D11DeviceContext,
    buf: &ID3D11Buffer,
    data: &T,
) {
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

pub(crate) unsafe fn create_linear_sampler(
    device: &ID3D11Device,
) -> Result<ID3D11SamplerState, String> {
    let desc = D3D11_SAMPLER_DESC {
        Filter: D3D11_FILTER_ANISOTROPIC,
        AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
        AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
        AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
        MipLODBias: -0.25,
        MaxAnisotropy: 8,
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

pub(crate) unsafe fn create_premul_blend(
    device: &ID3D11Device,
) -> Result<ID3D11BlendState, String> {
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
