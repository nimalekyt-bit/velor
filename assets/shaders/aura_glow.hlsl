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
    float shadow = exp(-max(d, 0.0) * 0.12) * 0.32 * step(0.0, d);
    float hasLiveBg = step(0.0, BackgroundLuma);

    float3 bg = BlurredBg.Sample(LinearClamp, i.uv).rgb;
    float2 dCursor = (px - CursorPos) / max(PanelHalfSize, 1.0);
    float cursorGlow = exp(-dot(dCursor, dCursor) * 3.8);
    float wave = 0.5 + 0.5 * sin(i.uv.x * 4.5 + TimeSec * 0.8);

    float3 aura = lerp(TintColor.rgb, AccentColor.rgb, 0.25 * wave + 0.45 * cursorGlow);
    float3 body = lerp(aura, lerp(bg, aura, saturate(TintColor.a + 0.18 * cursorGlow)), hasLiveBg);

    float rim = smoothstep(-2.0, -0.3, d) * (1.0 - smoothstep(-0.3, 1.0, d));
    body = lerp(body, lerp(RimColor.rgb, AccentColor.rgb, 0.55), rim * RimColor.a);
    body = applyDither(body * DimFactor, px);

    float bodyAlpha = lerp(saturate(TintColor.a + 0.20 + rim * 0.35), 1.0, hasLiveBg);
    float alpha = saturate(max(aa * bodyAlpha, shadow));
    return float4(body * aa * bodyAlpha, alpha);
}
