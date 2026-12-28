#include "common/sdf.hlsl"

cbuffer IndicatorUniforms : register(b0)
{
    float2 SurfaceSize;
    float2 RectPos;
    float2 RectSize;
    float4 Color;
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
    float2 padPos = RectPos - float2(7.0, 7.0);
    float2 padSize = RectSize + float2(14.0, 14.0);
    float2 px = padPos + corner * padSize;
    float2 ndc = (px / SurfaceSize) * float2(2.0, -2.0) + float2(-1.0, 1.0);
    VSOut o;
    o.pos = float4(ndc, 0.0, 1.0);
    o.uv = px - (RectPos + RectSize * 0.5);
    return o;
}

float4 ps_main(VSOut i) : SV_TARGET
{
    float2 halfSize = RectSize * 0.5;
    float r = min(halfSize.x, halfSize.y);
    float d = sdRoundBox(i.uv, halfSize, r);
    float aa = 1.0 - smoothstep(-0.75, 0.75, d);
    float core = 1.0 - smoothstep(-1.6, -0.05, d);
    float glow = exp(-max(d, 0.0) * 0.28) * 0.72;
    float a = saturate(max(aa, glow)) * Color.a;
    float3 rgb = lerp(Color.rgb, float3(1.0, 1.0, 1.0), core * 0.56);
    return float4(rgb * a, a);
}
