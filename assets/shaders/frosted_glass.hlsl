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
    float4 MusicEnergy;
    float4 MusicMotion;
    float4 MusicPalette;
    float4 MusicFront;
};

#include "common/resonance.hlsl"

struct PSIn
{
    float4 pos : SV_POSITION;
    float2 uv  : TEXCOORD0;
};

float4 main(PSIn i) : SV_TARGET
{
    float2 px = i.uv * SurfaceSize;
    float2 local = px - PanelCenter;
    ResonantLight light = resonate(local);
    local += light.warp;
    float d = sdSquircleBox(local, PanelHalfSize, CornerRadius, SquirclePower);
    float dShadow = sdSquircleBox(local - float2(0.0, 7.0), PanelHalfSize, CornerRadius, SquirclePower);

    float aa = 1.0 - smoothstep(-0.85, 0.85, d);
    float shadowFalloff = exp(-max(dShadow, 0.0) * 0.12) * (1.0 - smoothstep(6.0, 21.0, d));
    float shadow = shadowFalloff * 0.40 * step(0.0, d) * DimFactor;
    float hasLiveBg = step(0.0, BackgroundLuma);

    float3 rawBg = BlurredBg.Sample(LinearClamp, saturate(i.uv + light.warp / max(SurfaceSize,1.0))).rgb;
    float l = luminanceRec709(rawBg);
    float3 bg = saturate(lerp(float3(l, l, l), rawBg, 1.36));
    float3 frostedLive = lerp(bg, TintColor.rgb, TintColor.a);
    float3 frosted = lerp(TintColor.rgb, frostedLive, hasLiveBg);
    float grain = (ignNoise(px) - 0.5) * 0.014;
    frosted = saturate(frosted + grain) * DimFactor;

    float2 n2 = sdfSquircleNormal(local, PanelHalfSize, CornerRadius, SquirclePower);
    float topLight = saturate(-n2.y * 0.78 + 0.25);
    float innerSheen = saturate(0.5 - local.y / max(PanelHalfSize.y * 2.0, 1.0));
    float2 toCursor = CursorPos - px;
    float cursorSheen = exp(-dot(toCursor, toCursor) / 22000.0);
    frosted += RimColor.rgb * ((innerSheen * 0.04 + cursorSheen * 0.055) * SpecularStrength * DimFactor);

    float innerRim = smoothstep(-1.45, -0.25, d) * (1.0 - smoothstep(-0.25, 0.70, d));
    float outerDark = smoothstep(-0.2, 0.9, d) * (1.0 - smoothstep(0.9, 2.0, d)) * 0.22 * DimFactor;
    float3 col = lerp(frosted, RimColor.rgb, innerRim * RimColor.a * (0.30 + 0.70 * topLight + 0.20 * cursorSheen) * (0.55 + 0.45 * SpecularStrength));
    col += resonanceTint(light, d) * DimFactor;
    col = saturate(applyDither(col, px));

    float bodyAlpha = lerp(saturate(TintColor.a + 0.18 + innerRim * 0.35), 1.0, hasLiveBg);
    float alpha = saturate(max(aa * bodyAlpha, max(shadow, outerDark)));
    return float4(col * aa * bodyAlpha, alpha);
}
