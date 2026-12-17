#include "common/sdf.hlsl"
#include "common/color_space.hlsl"

cbuffer MaterialParams : register(b0)
{
    float2 SurfaceSize;
    float2 PanelCenter;
    float2 PanelHalfSize;
    float2 CursorPos;
    float4 TintColor;
    float4 RimColor;
    float4 AccentColor;
    float CornerRadius;
    float SquirclePower;
    float RefractionIor;
    float ChromaticAberration;
    float SpecularStrength;
    float BackgroundLuma;
    float DimFactor;
    float TimeSec;
};

struct PSIn
{
    float4 pos : SV_POSITION;
    float2 uv  : TEXCOORD0;
};

float4 main(PSIn i) : SV_TARGET
{
    float2 px = i.uv * SurfaceSize;
    float2 local = px - PanelCenter;
    float d = sdSquircleBox(local, PanelHalfSize, CornerRadius, SquirclePower);

    float aa = 1.0 - smoothstep(-0.75, 0.75, d);
    float shadow = exp(-max(d, 0.0) * 0.14) * 0.28 * step(0.0, d);

    float3 baseCol = applyDither(TintColor.rgb * DimFactor, px);
    float rimMask = smoothstep(-1.75, 0.0, d) * (1.0 - smoothstep(0.0, 1.25, d));
    float3 col = lerp(baseCol, RimColor.rgb, rimMask * RimColor.a);

    float alpha = saturate(max(TintColor.a * aa, shadow));
    float3 finalRgb = col * aa;
    return float4(finalRgb, alpha);
}
