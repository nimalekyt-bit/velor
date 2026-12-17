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

float4 main(PSIn i) : SV_TARGET
{
    float2 px = i.uv * SurfaceSize;
    float2 local = px - PanelCenter;
    float d = sdSquircleBox(local, PanelHalfSize, CornerRadius, SquirclePower);

    float aa = 1.0 - smoothstep(-0.75, 0.75, d);
    float shadow = exp(-max(d, 0.0) * 0.12) * 0.34 * step(0.0, d);

    float rimWidth = max(CornerRadius * 1.15, 16.0);
    float edgeT = saturate(1.0 + d / rimWidth);
    float lensCurve = pow(max(edgeT, 1.0e-5), 2.2);
    float2 n2 = sdfSquircleNormal(local, PanelHalfSize, CornerRadius, SquirclePower);

    float hasLiveBg = step(0.0, BackgroundLuma);
    float bendStrength = max(RefractionIor - 1.0, 0.0) * 28.0 * lensCurve;
    float2 offsetUv = (-n2 * bendStrength) / max(SurfaceSize, 1.0);
    float2 caUv = (-n2 * (ChromaticAberration * lensCurve * 120.0)) / max(SurfaceSize, 1.0);

    float r = SharpBg.Sample(LinearClamp, saturate(i.uv + offsetUv + caUv)).r;
    float g = SharpBg.Sample(LinearClamp, saturate(i.uv + offsetUv)).g;
    float b = SharpBg.Sample(LinearClamp, saturate(i.uv + offsetUv - caUv)).b;
    float3 refractedSharp = float3(r, g, b);
    float3 blurred = BlurredBg.Sample(LinearClamp, saturate(i.uv + offsetUv * 0.65)).rgb;

    float3 glassBg = lerp(blurred, refractedSharp, 0.38 + 0.42 * lensCurve);
    float adaptiveTintAlpha = clamp(TintColor.a + (max(BackgroundLuma, 0.0) - 0.5) * 0.12, 0.24, 0.76);
    float3 liveBody = lerp(glassBg, TintColor.rgb, adaptiveTintAlpha);
    float3 fallbackBody = lerp(TintColor.rgb, AccentColor.rgb, 0.08 * lensCurve);
    float3 body = lerp(fallbackBody, liveBody, hasLiveBg);

    float2 toCursor = CursorPos - px;
    float cursorProximity = exp(-dot(toCursor, toCursor) / 18000.0);
    float fresnel = pow(max(edgeT, 1.0e-5), 3.0) * (0.45 + 0.55 * cursorProximity) * SpecularStrength;
    float borderLine = smoothstep(-2.2, -0.3, d) * (1.0 - smoothstep(-0.3, 1.0, d));

    body += RimColor.rgb * (fresnel * 0.32 + borderLine * RimColor.a * 0.75);
    body = saturate(applyDither(body * DimFactor, px));

    float glassAlpha = lerp(saturate(TintColor.a + 0.22 + borderLine * 0.45), 1.0, hasLiveBg);
    float alpha = saturate(max(aa * glassAlpha, shadow));
    return float4(body * aa * glassAlpha, alpha);
}
