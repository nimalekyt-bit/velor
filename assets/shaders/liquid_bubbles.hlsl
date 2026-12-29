#include "common/sdf.hlsl"
#include "common/color_space.hlsl"

Texture2D SharpBg   : register(t0);
Texture2D BlurredBg : register(t1);
SamplerState LinearClamp : register(s0);

cbuffer BubbleParams : register(b0)
{
    float2 SurfaceSize;
    float Count;
    float Alpha;
    float4 TintColor;
    float4 RimColor;
    float TimeSec;
    float HasLiveBg;
    float2 CursorPx;
    float4 Rects[16];      // (cx, cy, half_w, half_h) in px
    float4 Sound;
    float4 SoundGlass;
    float4 RadiiFlags[16]; // (corner_radius_px, is_white_active, hover_amount, 0)
};

struct PSIn
{
    float4 pos : SV_POSITION;
    float2 uv  : TEXCOORD0;
};

float eval_bubble_sd(float2 px, float4 rect, float r)
{
    return sdRoundBox(px - rect.xy, rect.zw, r);
}

float2 bubble_normal(float2 px, float4 rect, float r)
{
    float2 ex = float2(1.0, 0.0);
    float2 ey = float2(0.0, 1.0);
    float gx = eval_bubble_sd(px + ex, rect, r) - eval_bubble_sd(px - ex, rect, r);
    float gy = eval_bubble_sd(px + ey, rect, r) - eval_bubble_sd(px - ey, rect, r);
    float len = max(length(float2(gx, gy)), 1.0e-5);
    return float2(gx, gy) / len;
}

float4 main(PSIn i) : SV_TARGET
{
    float2 px = i.uv * SurfaceSize;
    float bestD = 1.0e5;
    float shadow = 0.0;
    float4 bestRect = float4(0.0, 0.0, 1.0, 1.0);
    float bestR = 16.0;
    float bestWhite = 0.0;
    float bestHover = 0.0;

    int count = clamp(int(Count + 0.5), 0, 16);
    [loop]
    for (int k = 0; k < 16; ++k)
    {
        if (k >= count)
        {
            break;
        }
        float d = eval_bubble_sd(px, Rects[k], RadiiFlags[k].x);
        float dSh = eval_bubble_sd(px - float2(0.0, 7.0), Rects[k], RadiiFlags[k].x);
        float shMask = exp(-max(dSh, 0.0) * 0.10) * (1.0 - smoothstep(4.0, 24.0, d)) * 0.36;
        shadow = max(shadow, shMask * step(0.0, d));
        if (d < bestD)
        {
            bestD = d;
            bestRect = Rects[k];
            bestR = RadiiFlags[k].x;
            bestWhite = RadiiFlags[k].y;
            bestHover = RadiiFlags[k].z;
        }
    }

    if (bestD > 1.5)
    {
        return float4(0.0, 0.0, 0.0, shadow * Alpha);
    }

    float aa = 1.0 - smoothstep(-0.85, 0.85, bestD);
    float2 n2 = bubble_normal(px, bestRect, bestR);
    float topLeft = saturate(-n2.x * 0.55 - n2.y * 0.85);
    float botRight = saturate(n2.x * 0.45 + n2.y * 0.70);
    float rimLine = smoothstep(-1.90, -0.25, bestD) * (1.0 - smoothstep(-0.25, 0.75, bestD));

    float2 cDelta = px - CursorPx;
    float cursorGlow = exp(-dot(cDelta, cDelta) / (2.0 * 92.0 * 92.0)) * (0.06 + bestHover * 0.26);

    if (bestWhite > 0.5)
    {
        float3 whiteBody = lerp(float3(0.95, 0.97, 1.0), float3(1.0, 1.0, 1.0), topLeft);
        whiteBody += float3(0.08, 0.16, 0.28) * (rimLine * 0.45) + float3(0.04, 0.06, 0.08) * cursorGlow;
        whiteBody = saturate(applyDither(whiteBody, px));
        float outA = saturate(max(aa * 0.97, shadow)) * Alpha;
        return float4(whiteBody * aa * 0.97 * Alpha, outA);
    }

    float rimW = max(bestR * 0.92, 18.0);
    float edgeT = saturate(1.0 + bestD / rimW);
    float lens = pow(max(edgeT, 1.0e-5), 2.15);

    float2 bend = (-n2 * 28.0 * lens) / max(SurfaceSize, 1.0);
    float2 ca = (-n2 * 2.6 * lens) / max(SurfaceSize, 1.0);
    float r = SharpBg.Sample(LinearClamp, saturate(i.uv + bend + ca)).r;
    float g = SharpBg.Sample(LinearClamp, saturate(i.uv + bend)).g;
    float b = SharpBg.Sample(LinearClamp, saturate(i.uv + bend - ca)).b;
    float3 sharp = float3(r, g, b);

    float3 rawBlur = BlurredBg.Sample(LinearClamp, saturate(i.uv + bend * 0.65)).rgb;
    float l = luminanceRec709(rawBlur);
    float3 blur = saturate(lerp(float3(l, l, l), rawBlur, 1.58));

    float3 glass = lerp(blur, sharp, 0.16 + 0.60 * lens);
    float3 liveBody = lerp(glass, TintColor.rgb, TintColor.a);
    float3 body = lerp(TintColor.rgb, liveBody, HasLiveBg);

    float innerShadow = smoothstep(-7.5, -0.5, bestD) * 0.06;
    body = saturate(body - float3(innerShadow, innerShadow, innerShadow));
    float domeSheen = saturate(0.45 - (px.y - bestRect.y) / max(bestRect.w * 2.0, 1.0));
    body += RimColor.rgb * (domeSheen * 0.07 + cursorGlow);
    float arcSpec = rimLine * (0.24 + 0.92 * topLeft + 0.48 * botRight) * RimColor.a * (1.0 + bestHover * 0.45);
    body += RimColor.rgb * (lens * 0.16 * (0.35 + 0.65 * topLeft) + arcSpec);
    // Frequency-dependent reflections travel along the perimeter only.
    // The inner face stays clear for text, icons and artwork.
    float2 uv = (px - bestRect.xy) / max(bestRect.zw, 1.0);
    float bass = saturate(0.5 + 0.5 * uv.y);
    float mid = saturate(0.5 + 0.5 * uv.x);
    float ray = uv.x - 0.55 * uv.y - (Sound.x - Sound.y) * 0.87;
    ray -= SoundGlass.w * 0.78;
    float flare = exp2(-ray * ray * 13.0);
    float3 wash = float3(0.25,0.52,1.0) * (Sound.x * bass)
                + float3(0.16,0.94,0.81) * (Sound.y * mid)
                + float3(0.85,0.44,1.0) * (Sound.z * (1.0 - bass));
    float3 reflection=lerp(SoundGlass.rgb,SoundGlass.brg,mid*0.37);
    wash=lerp(wash,reflection*(Sound.x*bass+Sound.y*mid+Sound.z*(1.0-bass)),0.74);
    body += reflection*(0.16*flare*lens*max(Sound.x,Sound.y));
    body += wash * (0.19 * lens + 0.26 * rimLine)
          + float3(0.56,0.81,1.0) * (0.49 * Sound.w * flare * lens);
    body = saturate(applyDither(body, px));

    float bodyAlpha = lerp(saturate(TintColor.a + 0.34 + rimLine * 0.42), 1.0, HasLiveBg);
    float outAlpha = saturate(max(aa * bodyAlpha, shadow)) * Alpha;
    return float4(body * aa * bodyAlpha * Alpha, outAlpha);
}
