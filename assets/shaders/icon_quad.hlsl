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
    float2 px = RectPos + corner * RectSize;
    float2 ndc = (px / SurfaceSize) * float2(2.0, -2.0) + float2(-1.0, 1.0);
    VSOut o;
    o.pos = float4(ndc, 0.0, 1.0);
    o.uv = corner;
    return o;
}

float4 ps_main(VSOut i) : SV_TARGET
{
    float4 tex = IconTex.Sample(LinearClamp, i.uv);
    float shadowAlpha = IconTex.Sample(LinearClamp, saturate(i.uv - float2(0.0, 0.055))).a * 0.34 * (1.0 - tex.a);
    float boost = 1.0 + saturate(Highlight) * 0.16;
    float3 rgb = saturate(tex.rgb * boost) * Opacity;
    float outAlpha = saturate(tex.a + shadowAlpha) * Opacity;
    return float4(rgb, outAlpha);
}
