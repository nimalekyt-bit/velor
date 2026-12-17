#include "common/sdf.hlsl"
#include "common/color_space.hlsl"

Texture2D BlurredBg : register(t0);
SamplerState LinearClamp : register(s0);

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
    float shadow = exp(-max(d, 0.0) * 0.13) * 0.30 * step(0.0, d);
    float hasLiveBg = step(0.0, BackgroundLuma);

    float3 bg = BlurredBg.Sample(LinearClamp, i.uv).rgb;
    float3 frostedLive = lerp(bg, TintColor.rgb, TintColor.a);
    float3 frosted = lerp(TintColor.rgb, frostedLive, hasLiveBg);
    float grain = (ignNoise(px) - 0.5) * 0.018;
    frosted = saturate(frosted + grain) * DimFactor;

    float innerRim = smoothstep(-2.0, -0.4, d) * (1.0 - smoothstep(-0.4, 1.0, d));
    float3 col = lerp(frosted, RimColor.rgb, innerRim * RimColor.a * (0.6 + 0.4 * SpecularStrength));
    col = applyDither(col, px);

    float bodyAlpha = lerp(saturate(TintColor.a + 0.15 + innerRim * 0.3), 1.0, hasLiveBg);
    float alpha = saturate(max(aa * bodyAlpha, shadow));
    return float4(col * aa * bodyAlpha, alpha);
}
