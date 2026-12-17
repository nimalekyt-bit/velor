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
    float2 pad = RectSize * 0.10;
    float2 px = (RectPos - pad) + corner * (RectSize + pad * 2.0);
    float2 ndc = (px / SurfaceSize) * float2(2.0, -2.0) + float2(-1.0, 1.0);
    VSOut o;
    o.pos = float4(ndc, 0.0, 1.0);
    o.uv = corner * 1.20 - 0.10;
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

    float s0 = sample_zero_border(i.uv - float2(0.0, 0.055)).a;
    float s1 = sample_zero_border(i.uv - float2(0.014, 0.055)).a;
    float s2 = sample_zero_border(i.uv - float2(-0.014, 0.055)).a;
    float s3 = sample_zero_border(i.uv - float2(0.0, 0.072)).a;
    float shadowMask = (s0 * 0.4 + s1 * 0.2 + s2 * 0.2 + s3 * 0.2);
    float shadowAlpha = shadowMask * 0.38 * (1.0 - tex.a);

    float aboveA = sample_zero_border(i.uv + float2(0.0, 0.018)).a;
    float topRim = saturate(tex.a - aboveA) * 0.24 * tex.a;

    float boost = 1.0 + saturate(Highlight) * 0.16;
    float3 rgb = saturate(tex.rgb * boost + topRim) * Opacity;
    float outAlpha = saturate(tex.a + shadowAlpha) * Opacity;
    return float4(rgb, outAlpha);
}
