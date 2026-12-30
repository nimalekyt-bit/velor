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
    float4 Orb;
    float4 Effect;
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

// Local primitives keep this optical treatment isolated from the twelve themes.
float sdCircle(float2 p, float radius) { return length(p) - radius; }
float smin(float a, float b, float k)
{
    float h = saturate(0.5 + 0.5 * (b - a) / max(k, 0.001));
    return lerp(b, a, h) - k * h * (1.0 - h);
}
float3 activityColor(float mode)
{
    if (mode > 3.5 && mode < 4.5) return float3(0.34,0.71,1.0);
    if (mode > 2.5 && mode < 3.5) return float3(0.24,0.90,0.74);
    if (mode > 1.5 && mode < 2.5) return float3(1.0,0.28,0.39);
    return Accent;
}
float4 main(float4 pos : SV_POSITION) : SV_TARGET
{
    float2 halfSize = Rect.zw * 0.5;
    float2 p = pos.xy - Rect.xy - halfSize;
    float sdPill = sdRoundBox(p, halfSize, Radius);
    float sd = sdPill;
    [branch] if (Orb.z > 0.0 && Effect.w > 0.0)
        sd = smin(sdPill, sdCircle(pos.xy - Orb.xy, Orb.z), Orb.w);
    float mask = 1.0 - smoothstep(-0.85, 0.65, sd);
    [branch] if (Cover > 0.5 && Cover < 1.5)
    {
        float2 uv = (pos.xy - Rect.xy) / Rect.zw;
        float4 art = Image.Sample(ClampLinear, uv);
        float a = art.a * mask * Opacity;
        return float4(art.rgb * a, a);
    }
    // The derivative follows the smooth union, including its thin liquid bridge.
    float2 gradient = float2(ddx(sd),ddy(sd));
    float2 normal = gradient * rsqrt(max(dot(gradient,gradient),0.0001));
    float edge = smoothstep(-2.4,0.2,sd);
    float lip = 1.0 - smoothstep(0.12,0.95,abs(sd + 0.55));
    float2 q = p / max(halfSize,1.0);
    float top = saturate(0.5 - 0.5 * q.y);
    // Deep macOS obsidian hardware-island body so it pops cleanly on both light & dark bars.
    float3 body = Cover > 1.5 ? float3(0.022,0.027,0.042) : float3(0.011,0.013,0.020);
    [branch] if (HasBg > 0.5)
        body += glass(pos.xy,-normal,edge*edge) * (Cover > 1.5 ? 1.15 : 0.42);
    float fromArt = saturate(0.5 - 0.5*q.x);
    body += Accent * (0.022 + 0.088*fromArt*fromArt*(1.0 - 0.35*saturate(q.x)) + 0.020*edge);
    body += float3(0.022,0.026,0.036)*top*top;
    float highlight = saturate(dot(normal,float2(-0.42,-0.90)));
    float3 rim = lerp(float3(0.90,0.94,1.0),Accent,0.24);
    body += lip*(0.065+0.19*highlight)*rim;
    float3 stateColor = activityColor(Effect.x);
    float activityMask = Orb.z > 0.0 ? saturate(1.0-length(pos.xy-Orb.xy)/(Orb.z*2.4)) : 1.0;
    // Zero amplitude means no phase, sine or moving highlight math is evaluated.
    [branch] if (Bass > 0.0 && Phase > 0.0 && sd > -3.8)
    {
        float sweep = sin(q.x*4.8-Phase*2.6+normal.y*1.6);
        float focus = saturate(0.45+0.55*sweep);
        float streak = 1.0-smoothstep(0.12,1.05,abs(sd+0.95+sweep*Bass*0.26));
        body += lerp(Accent,float3(0.86,0.95,1.0),0.50)*(0.38*Bass*streak*focus*focus);
    }
    [branch] if (Effect.y > 0.0 && Phase > 0.0 && sd > -3.0)
    {
        float statePhase = (Effect.x > 3.5 && Effect.x < 4.5) ? Effect.z*6.2831853 : Phase*3.2;
        float sweep = sin(normal.x*2.2-normal.y*1.5-statePhase);
        float breath = 0.68+0.32*sin(Phase*2.4);
        float glint = saturate(sweep*0.5+0.5);
        body += lip*stateColor*Effect.y*(0.12+0.24*glint)*breath*activityMask;
    }
    float haloWidth = max(1.6,Radius*0.18);
    float haloA = exp(-max(sd,0.0)/haloWidth) * (1.0-mask) * (0.04+0.09*Effect.y);
    float alpha = mask*(0.94+0.055*edge);
    // Expanded cards use a single clean Kawase-blurred obsidian frame without a double lip.
    [branch] if (Cover > 1.5)
        alpha = mask * 0.985;
    float shadow = 0.0;
    [branch] if (Cover > 1.5)
        shadow = 0.24*exp(-max(sd,0.0)/max(2.5,Radius*0.36))*(1.0-mask);
    float3 color = saturate(body)*alpha + lerp(Accent,stateColor,activityMask)*haloA;
    return float4(color,saturate(alpha+haloA+shadow))*Opacity;
}
