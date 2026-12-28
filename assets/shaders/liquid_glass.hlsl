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
    float shadowCore = exp(-max(dShadow, 0.0) * 0.24) * 0.28;
    float shadowSoft = exp(-max(dShadow, 0.0) * 0.095) * (1.0 - smoothstep(6.0, 23.0, d)) * 0.34;
    float shadow = max(shadowCore, shadowSoft) * step(0.0, d) * DimFactor;

    float rimWidth = max(CornerRadius * 1.35, 24.0);
    float edgeT = saturate(1.0 + d / rimWidth);
    float lensCurve = pow(max(edgeT, 1.0e-5), 2.25);
    float2 n2 = sdfSquircleNormal(local, PanelHalfSize, CornerRadius, SquirclePower);

    float hasLiveBg = step(0.0, BackgroundLuma);
    float bendStrength = max(RefractionIor - 1.0, 0.0) * 38.0 * lensCurve;
    float2 offsetUv = (-n2 * bendStrength) / max(SurfaceSize, 1.0);
    float2 caUv = (-n2 * (ChromaticAberration * lensCurve * 175.0)) / max(SurfaceSize, 1.0);

    float r = SharpBg.Sample(LinearClamp, saturate(i.uv + offsetUv + caUv)).r;
    float g = SharpBg.Sample(LinearClamp, saturate(i.uv + offsetUv)).g;
    float b = SharpBg.Sample(LinearClamp, saturate(i.uv + offsetUv - caUv)).b;
    float3 refractedSharp = float3(r, g, b);
    float3 blurred = boostVibrancy(BlurredBg.Sample(LinearClamp, saturate(i.uv + offsetUv * 0.7)).rgb, 1.52);

    // Core uses creamy vibrant blur; curved bezel reveals crisp refracted edges.
    float3 glassBg = lerp(blurred, refractedSharp, 0.14 + 0.66 * lensCurve);
    float adaptiveTintAlpha = clamp(TintColor.a * 0.82 + (max(BackgroundLuma, 0.0) - 0.5) * 0.09, 0.13, 0.48);
    float3 liveBody = lerp(glassBg, TintColor.rgb, adaptiveTintAlpha);
    float3 fallbackBody = lerp(TintColor.rgb, AccentColor.rgb, 0.16 * lensCurve);
    float3 body = lerp(fallbackBody, liveBody, hasLiveBg);

    // Subtle internal thickness shadow near bottom rim for real 3D slab depth.
    float innerDepth = smoothstep(-10.0, -1.0, d) * saturate(n2.y * 0.7 + 0.3) * 0.075;
    body = saturate(body - float3(innerDepth, innerDepth, innerDepth));

    // Studio directional lighting: delicate 1px upper specular catchlight, soft sides & bottom bounce.
    float topLight = saturate(-n2.y * 0.88 + 0.24);
    float bottomBounce = saturate(n2.y) * 0.24;
    float innerSheen = saturate(0.55 - local.y / max(PanelHalfSize.y * 2.0, 1.0));
    body += RimColor.rgb * (innerSheen * 0.062 * SpecularStrength);

    float2 toCursor = CursorPos - px;
    float cursorProximity = exp(-dot(toCursor, toCursor) / 20000.0);
    float cursorSweep = exp(-pow(toCursor.x / max(PanelHalfSize.x * 0.45, 40.0), 2.0)) * cursorProximity;
    body += AccentColor.rgb * (cursorProximity * 0.075 * SpecularStrength);
    float fresnel = pow(max(edgeT, 1.0e-5), 3.1) * (0.30 + 0.78 * cursorProximity) * SpecularStrength;
    float borderLine = smoothstep(-1.55, -0.22, d) * (1.0 - smoothstep(-0.22, 0.65, d));
    float causticWave = 0.5 + 0.5 * sin(i.uv.x * 4.8 - TimeSec * 0.9 + cursorProximity * 1.6);

    body += RimColor.rgb * (fresnel * (0.18 + 0.28 * topLight)
        + borderLine * RimColor.a * (0.20 + 0.88 * topLight + bottomBounce) * 0.68
        + borderLine * topLight * (causticWave * 0.18 + cursorSweep * 0.42) * SpecularStrength);
    body = saturate(applyDither(body * DimFactor, px));

    // Delicate 1px outer dark hairline separates the glass capsule cleanly on light and dark backdrops.
    float outerDark = smoothstep(-0.2, 0.9, d) * (1.0 - smoothstep(0.9, 2.0, d)) * 0.28 * DimFactor;
    float glassAlpha = lerp(saturate(TintColor.a + 0.28 + borderLine * 0.45), 1.0, hasLiveBg);
    float bgAlpha = max(shadow, outerDark);
    float alpha = saturate(max(aa * glassAlpha, bgAlpha));
    return float4(body * aa * glassAlpha, alpha);
}
