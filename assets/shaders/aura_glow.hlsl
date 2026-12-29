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
    float3 bg = saturate(lerp(float3(l, l, l), rawBg, 1.42));

    float2 toCursor = CursorPos - px;
    float cursorGlow = exp(-dot(toCursor, toCursor) / 16000.0);
    float wave = 0.5 + 0.35 * sin(i.uv.x * 4.8 + TimeSec * 0.85) + 0.15 * cos(i.uv.y * 3.2 - i.uv.x * 2.4 + TimeSec * 0.55);
    float innerSheen = saturate(0.5 - local.y / max(PanelHalfSize.y * 2.0, 1.0));

    float3 aura = lerp(TintColor.rgb, AccentColor.rgb, 0.20 * wave + 0.42 * cursorGlow);
    aura += RimColor.rgb * (innerSheen * 0.075 * SpecularStrength);
    float3 body = lerp(aura, lerp(bg, aura, saturate(TintColor.a + 0.18 * cursorGlow)), hasLiveBg);

    float2 n2 = sdfSquircleNormal(local, PanelHalfSize, CornerRadius, SquirclePower);
    float topLight = saturate(-n2.y * 0.78 + 0.25);
    float rimMask = smoothstep(-1.75, -0.25, d) * (1.0 - smoothstep(-0.25, 0.80, d));
    float3 rimCol = lerp(RimColor.rgb, AccentColor.rgb, saturate(wave * 1.1));
    body = lerp(body, rimCol, saturate(rimMask * RimColor.a * (0.48 + 0.55 * topLight + 0.42 * cursorGlow)));
    body += resonanceTint(light, d);
    body = saturate(applyDither(body * DimFactor, px));

    float outerDark = smoothstep(-0.2, 0.9, d) * (1.0 - smoothstep(0.9, 2.0, d)) * 0.22 * DimFactor;
    float bodyAlpha = lerp(saturate(TintColor.a + 0.24 + rimMask * 0.42), 1.0, hasLiveBg);
    float alpha = saturate(max(aa * bodyAlpha, max(shadow, outerDark)));
    return float4(body * aa * bodyAlpha, alpha);
}
