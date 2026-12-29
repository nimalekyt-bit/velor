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
    float dShadow = sdSquircleBox(local - float2(0.0, 6.0), PanelHalfSize, CornerRadius, SquirclePower);

    float aa = 1.0 - smoothstep(-0.85, 0.85, d);
    float shadowFalloff = exp(-max(dShadow, 0.0) * 0.12) * (1.0 - smoothstep(5.0, 19.0, d));
    float shadow = shadowFalloff * 0.42 * step(0.0, d) * DimFactor;

    float2 n2 = sdfSquircleNormal(local, PanelHalfSize, CornerRadius, SquirclePower);
    float topLight = saturate(-n2.y * 0.78 + 0.28);
    float innerSheen = saturate(0.5 - local.y / max(PanelHalfSize.y * 2.0, 1.0));

    float2 toCursor = CursorPos - px;
    float cursorGlow = exp(-dot(toCursor, toCursor) / 14000.0);

    float3 baseCol = TintColor.rgb + RimColor.rgb * (innerSheen * 0.065 * (0.4 + SpecularStrength));
    baseCol += AccentColor.rgb * (cursorGlow * 0.065 * (0.35 + SpecularStrength));

    float rimMask = smoothstep(-1.6, -0.25, d) * (1.0 - smoothstep(-0.25, 0.75, d));
    float rimIntensity = RimColor.a * (0.38 + 0.65 * topLight + 0.45 * cursorGlow);
    float3 col = lerp(baseCol, RimColor.rgb, saturate(rimMask * rimIntensity));
    col += resonanceTint(light, d);
    col = saturate(applyDither(col * DimFactor, px));

    float bodyAlpha = TintColor.a;
    float alpha = saturate(max(aa * bodyAlpha, shadow));
    return float4(col * aa * bodyAlpha, alpha);
}
