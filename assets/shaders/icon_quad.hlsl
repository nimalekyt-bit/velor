Texture2D IconTex : register(t0);
SamplerState LinearClamp : register(s0);

cbuffer QuadUniforms : register(b0)
{
    float2 SurfaceSize;
    float2 RectPos;
    float2 RectSize;
    float Opacity;
    float Highlight;
};

struct VSOut
{
    float4 pos : SV_POSITION;
    float2 uv  : TEXCOORD0;
};

VSOut vs_main(uint vid : SV_VertexID)
{
    float2 corner = float2((vid == 1 || vid == 2 || vid == 4) ? 1.0 : 0.0,
                           (vid == 2 || vid == 4 || vid == 5) ? 1.0 : 0.0);
    float2 pad = RectSize * 0.12;
    float2 px = (RectPos - pad) + corner * (RectSize + pad * 2.0);
    float2 ndc = (px / SurfaceSize) * float2(2.0, -2.0) + float2(-1.0, 1.0);
    VSOut o;
    o.pos = float4(ndc, 0.0, 1.0);
    o.uv = corner * 1.24 - 0.12;
    return o;
}

float4 sample_zero_border(float2 uv)
{
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0)
    {
        return float4(0.0, 0.0, 0.0, 0.0);
    }
    return IconTex.Sample(LinearClamp, uv);
}

float4 ps_main(VSOut i) : SV_TARGET
{
    float4 tex = sample_zero_border(i.uv);

    // Smooth 6-tap Gaussian-weighted contact shadow beneath icon silhouette (no edge rim halo).
    float s0 = sample_zero_border(i.uv - float2(0.0, 0.045)).a;
    float s1 = sample_zero_border(i.uv - float2(0.022, 0.052)).a;
    float s2 = sample_zero_border(i.uv - float2(-0.022, 0.052)).a;
    float s3 = sample_zero_border(i.uv - float2(0.0, 0.072)).a;
    float s4 = sample_zero_border(i.uv - float2(0.036, 0.068)).a;
    float s5 = sample_zero_border(i.uv - float2(-0.036, 0.068)).a;
    float shadowMask = s0 * 0.28 + s1 * 0.18 + s2 * 0.18 + s3 * 0.18 + s4 * 0.09 + s5 * 0.09;
    float shadowAlpha = shadowMask * 0.30 * (1.0 - tex.a);

    float boost = 1.0 + saturate(Highlight) * 0.14;
    float3 rgb = saturate(tex.rgb * boost) * Opacity;
    float outAlpha = saturate(tex.a + shadowAlpha) * Opacity;
    return float4(rgb, outAlpha);
}
