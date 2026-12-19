#include "common/sdf.hlsl"
#include "common/color_space.hlsl"

Texture2D SharpBg   : register(t0);
Texture2D BlurredBg : register(t1);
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

float3 boostVibrancy(float3 c, float sat)
{
    float l = luminanceRec709(c);
    return saturate(lerp(float3(l, l, l), c, sat));
}

float4 main(PSIn i) : SV_TARGET
{
    float2 px = i.uv * SurfaceSize;
    float2 local = px - PanelCenter;
    float d = sdSquircleBox(local, PanelHalfSize, CornerRadius, SquirclePower);
    float dShadow = sdSquircleBox(local - float2(0.0, 7.0), PanelHalfSize, CornerRadius, SquirclePower);

    float aa = 1.0 - smoothstep(-0.85, 0.85, d);
    float shadowFalloff = exp(-max(dShadow, 0.0) * 0.12) * (1.0 - smoothstep(6.0, 21.0, d));
    float shadow = shadowFalloff * 0.42 * step(0.0, d) * DimFactor;

    float rimWidth = max(CornerRadius * 1.25, 22.0);
    float edgeT = saturate(1.0 + d / rimWidth);
    float lensCurve = pow(max(edgeT, 1.0e-5), 2.35);
    float2 n2 = sdfSquircleNormal(local, PanelHalfSize, CornerRadius, SquirclePower);

    float hasLiveBg = step(0.0, BackgroundLuma);
    float bendStrength = max(RefractionIor - 1.0, 0.0) * 34.0 * lensCurve;
    float2 offsetUv = (-n2 * bendStrength) / max(SurfaceSize, 1.0);
    float2 caUv = (-n2 * (ChromaticAberration * lensCurve * 150.0)) / max(SurfaceSize, 1.0);

    float r = SharpBg.Sample(LinearClamp, saturate(i.uv + offsetUv + caUv)).r;
    float g = SharpBg.Sample(LinearClamp, saturate(i.uv + offsetUv)).g;
    float b = SharpBg.Sample(LinearClamp, saturate(i.uv + offsetUv - caUv)).b;
    float3 refractedSharp = float3(r, g, b);
    float3 blurred = boostVibrancy(BlurredBg.Sample(LinearClamp, saturate(i.uv + offsetUv * 0.7)).rgb, 1.46);

    // Core uses creamy vibrant blur; curved bezel reveals crisp refracted edges.
    float3 glassBg = lerp(blurred, refractedSharp, 0.14 + 0.62 * lensCurve);
    float adaptiveTintAlpha = clamp(TintColor.a * 0.85 + (max(BackgroundLuma, 0.0) - 0.5) * 0.08, 0.14, 0.48);
    float3 liveBody = lerp(glassBg, TintColor.rgb, adaptiveTintAlpha);
    float3 fallbackBody = lerp(TintColor.rgb, AccentColor.rgb, 0.12 * lensCurve);
    float3 body = lerp(fallbackBody, liveBody, hasLiveBg);

    // Studio directional lighting: delicate 1px upper specular catchlight, soft sides & bottom bounce.
    float topLight = saturate(-n2.y * 0.85 + 0.22);
    float bottomBounce = saturate(n2.y) * 0.18;
    float innerSheen = saturate(0.5 - local.y / max(PanelHalfSize.y * 2.0, 1.0));
    body += RimColor.rgb * (innerSheen * 0.048 * SpecularStrength);

    float2 toCursor = CursorPos - px;
    float cursorProximity = exp(-dot(toCursor, toCursor) / 18000.0);
    body += AccentColor.rgb * (cursorProximity * 0.055 * SpecularStrength);
    float fresnel = pow(max(edgeT, 1.0e-5), 3.4) * (0.28 + 0.72 * cursorProximity) * SpecularStrength;
    float borderLine = smoothstep(-1.45, -0.25, d) * (1.0 - smoothstep(-0.25, 0.65, d));
    float causticWave = 0.5 + 0.5 * sin(i.uv.x * 4.2 - TimeSec * 0.85 + cursorProximity * 1.4);

    body += RimColor.rgb * (fresnel * (0.16 + 0.22 * topLight) + borderLine * RimColor.a * (0.18 + 0.82 * topLight + bottomBounce) * 0.62 + borderLine * topLight * causticWave * 0.16 * SpecularStrength);
    body = saturate(applyDither(body * DimFactor, px));

    // Delicate 1px outer dark hairline separates the glass capsule cleanly on light and dark backdrops.
    float outerDark = smoothstep(-0.2, 0.9, d) * (1.0 - smoothstep(0.9, 2.0, d)) * 0.24 * DimFactor;
    float glassAlpha = lerp(saturate(TintColor.a + 0.28 + borderLine * 0.45), 1.0, hasLiveBg);
    float bgAlpha = max(shadow, outerDark);
    float alpha = saturate(max(aa * glassAlpha, bgAlpha));
    return float4(body * aa * glassAlpha, alpha);
}
