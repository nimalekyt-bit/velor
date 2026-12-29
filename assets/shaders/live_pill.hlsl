#include "common/sdf.hlsl"

Texture2D Image : register(t0);
SamplerState ClampLinear : register(s0);

cbuffer PillUniforms : register(b0)
{
    float4 Rect;
    float3 Accent;
    float Opacity;
    float Radius;
    float Bass;
    float Phase;
    float Frost;
    float2 Texel;
    float HasBg;
    float Cover;
};

static const float3 Luma = float3(0.2126, 0.7152, 0.0722);

// Four refracted taps. Evaluate local texture as well as lightness so that
// white titles remain legible over a sharp alternating or bright background.
float3 glass(float2 px, float2 inward, float edge)
{
    float2 uv = (px + inward * (2.8 * edge)) * Texel;
    float2 t = Texel * float2(2.45, 1.55);
    float3 a = Image.SampleLevel(ClampLinear, uv - t, 0).rgb;
    float3 b = Image.SampleLevel(ClampLinear, uv + t, 0).rgb;
    float3 c = Image.SampleLevel(ClampLinear, uv + float2(t.x,-t.y), 0).rgb;
    float3 d = Image.SampleLevel(ClampLinear, uv + float2(-t.x,t.y), 0).rgb;
    float3 mean = (a + b + c + d) * 0.25;
    float spread = dot(max(max(a,b),max(c,d)) - min(min(a,b),min(c,d)), Luma);
    float frost = saturate(Frost + spread * 1.3 + dot(mean, Luma) * 0.76);
    return mean * lerp(0.24, 0.074, frost) * HasBg;
}

float4 main(float4 pos : SV_POSITION) : SV_TARGET
{
    float2 halfSize = Rect.zw * 0.5;
    float2 p = pos.xy - Rect.xy - halfSize;
    float sd = sdRoundBox(p, halfSize, Radius);
    float mask = 1.0 - smoothstep(-0.85, 0.65, sd);

    [branch] if (Cover > 0.5)
    {
        float2 uv = (pos.xy - Rect.xy) / Rect.zw;
        float4 art = Image.Sample(ClampLinear, uv);
        float a = art.a * mask * Opacity;
        return float4(art.rgb * a, a);
    }

    float2 rim = max(abs(p) - halfSize + Radius, 0.0) * sign(p);
    float2 normal = rim * rsqrt(max(dot(rim,rim), 0.001));
    float edge = smoothstep(-4.8, 0.2, sd);
    float lip = smoothstep(-1.64, -0.25, sd);
    float2 q = p / max(halfSize, 1.0);
    float top = saturate(0.5 - 0.5 * q.y);
    float3 body = float3(0.030,0.043,0.075);
    [branch] if (HasBg > 0.5)
        body += glass(pos.xy, -normal, edge * edge);

    float fromArt = saturate(0.5 - 0.5 * q.x);
    body += Accent * (0.036 + 0.125 * fromArt * fromArt + 0.044 * edge);
    body += float3(0.033,0.038,0.050) * top * top;
    float highlight = saturate(dot(normal, float2(-0.50,-0.86)));
    body += lip * (0.12 + 0.22 * highlight) * lerp(float3(1,1,1), Accent, 0.22);

    // Only the inset edge refracts bass light. The CPU supplies zero under
    // reduced motion, battery policy and silence; then no phase math executes.
    [branch] if (Bass > 0.0 && sd > -3.8)
    {
        float sweep = sin((q.x + normal.x * 0.27) * 4.6 - Phase * 2.4 + normal.y * 1.7);
        float focus = saturate(0.47 + 0.53 * sweep);
        float streak = 1.0 - smoothstep(0.12, 1.42, abs(sd + 1.32 + sweep * Bass * 0.58));
        body += lerp(Accent, float3(0.84,0.95,1.0), 0.48) *
                (0.47 * Bass * streak * focus * focus);
    }
    float borderShade = 0.17 * (1.0 - smoothstep(0.0,3.5,sd)) * (1.0-mask);
    float alpha = mask * (0.915 + 0.075 * edge);
    return float4(saturate(body) * alpha, alpha + borderShade) * Opacity;
}
