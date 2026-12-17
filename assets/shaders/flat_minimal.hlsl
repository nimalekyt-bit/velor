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
    float dShadow = sdSquircleBox(local - float2(0.0, 6.0), PanelHalfSize, CornerRadius, SquirclePower);

    float aa = 1.0 - smoothstep(-0.85, 0.85, d);
    float shadow = exp(-max(dShadow, 0.0) * 0.11) * 0.40 * step(0.0, d);

    float2 n2 = sdfSquircleNormal(local, PanelHalfSize, CornerRadius, SquirclePower);
    float topLight = saturate(-n2.y * 0.7 + 0.35);
    float3 baseCol = applyDither(TintColor.rgb * DimFactor, px);
    float rimMask = smoothstep(-1.9, -0.2, d) * (1.0 - smoothstep(-0.2, 1.1, d));
    float3 col = lerp(baseCol, RimColor.rgb, rimMask * RimColor.a * (0.5 + 0.5 * topLight));

    float alpha = saturate(max(TintColor.a * aa, shadow));
    return float4(col * aa, alpha);
}
