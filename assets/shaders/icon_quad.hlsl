Texture2D IconTex : register(t0);
SamplerState LinearClamp : register(s0);

cbuffer QuadUniforms : register(b0)
{
    float2 SurfaceSize;
    float2 RectPos;
    float2 RectSize;
    float Opacity;
    float Highlight;
    float4 GlowColor;
    float4 GlowColor2;
    float GlowMode;
    float TimeSec;
    float PhaseOffset;
    float ActiveEnergy;
};

struct VSOut
{
    float4 pos : SV_POSITION;
    float2 uv  : TEXCOORD0;
};

VSOut vs_main(uint vid : SV_VertexID)
{
    float2 corner = float2((vid == 1 || vid == 2 || vid == 4) ? 1.0 : 0.0,
                           (vid == 2 || vid == 4 || vid == 5) ? 1.0 : 0.0);
    float2 pad = RectSize * 0.28;
    float2 px = (RectPos - pad) + corner * (RectSize + pad * 2.0);
    float2 ndc = (px / SurfaceSize) * float2(2.0, -2.0) + float2(-1.0, 1.0);
    VSOut o;
    o.pos = float4(ndc, 0.0, 1.0);
    o.uv = corner * 1.56 - 0.28;
    return o;
}

float4 sample_zero_border(float2 uv)
{
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0)
    {
        return float4(0.0, 0.0, 0.0, 0.0);
    }
    return IconTex.Sample(LinearClamp, uv);
}

float tight_edge_alpha(float2 uv, float r)
{
    float d = r * 0.7071;
    float sum =
        sample_zero_border(uv + float2( r,  0)).a +
        sample_zero_border(uv + float2(-r,  0)).a +
        sample_zero_border(uv + float2( 0,  r)).a +
        sample_zero_border(uv + float2( 0, -r)).a +
        sample_zero_border(uv + float2( d,  d)).a +
        sample_zero_border(uv + float2(-d,  d)).a +
        sample_zero_border(uv + float2( d, -d)).a +
        sample_zero_border(uv + float2(-d, -d)).a;
    return sum * 0.125;
}

float4 ps_main(VSOut i) : SV_TARGET
{
    float4 tex = sample_zero_border(i.uv);

    // Directional grounded contact shadow beneath icon silhouette.
    float s0 = sample_zero_border(i.uv - float2(0.0, 0.045)).a;
    float s1 = sample_zero_border(i.uv - float2(0.022, 0.052)).a;
    float s2 = sample_zero_border(i.uv - float2(-0.022, 0.052)).a;
    float s3 = sample_zero_border(i.uv - float2(0.0, 0.072)).a;
    float s4 = sample_zero_border(i.uv - float2(0.036, 0.068)).a;
    float s5 = sample_zero_border(i.uv - float2(-0.036, 0.068)).a;
    float shadowMask = s0 * 0.28 + s1 * 0.18 + s2 * 0.18 + s3 * 0.18 + s4 * 0.09 + s5 * 0.09;
    float shadowAlpha = shadowMask * 0.28 * (1.0 - tex.a);

    float hoverE = saturate(Highlight);
    float3 iconRgb = tex.rgb * (1.0 + hoverE * 0.13);
    float3 glowRgb = float3(0.0, 0.0, 0.0);
    float glowA = 0.0;

    if (GlowMode > 0.5 && GlowColor.a > 0.005)
    {
        // Smooth analytical volumetric underglow + ambient halo (zero banding or box clip).
        float2 centerD = (i.uv - float2(0.5, 0.56)) * 2.0;
        float r2 = dot(centerD, centerD);
        float smoothEnv = 1.0 - smoothstep(0.62, 1.38, sqrt(r2));
        float radialGlow = exp(-r2 * 2.55) * smoothEnv;
        float2 floorD = (i.uv - float2(0.5, 0.86)) * float2(1.6, 2.8);
        float underPool = exp(-dot(floorD, floorD)) * smoothEnv;
        float tightRim = saturate(tight_edge_alpha(i.uv, 0.022) * 1.35 - tex.a) * (1.0 - tex.a);

        float wave = 0.5 + 0.5 * sin(TimeSec * 2.1 - PhaseOffset + (i.uv.x * 2.6 + i.uv.y * 1.8));
        float breathe = 0.88 + 0.12 * sin(TimeSec * 1.9 - PhaseOffset);
        float idleFloor = (GlowColor2.a > 0.5 ? 0.22 : 0.0) * (0.35 + 0.65 * ActiveEnergy) * breathe;
        float energy = saturate(max(idleFloor, hoverE + ActiveEnergy * 0.22)) * GlowColor.a;

        float3 glowCol = GlowColor.rgb;
        float glowPower = 0.0;
        float sheen = 0.0;

        if (GlowMode < 1.5)
        {
            glowCol = lerp(GlowColor.rgb, GlowColor2.rgb, 0.28 * wave);
            glowPower = radialGlow * 0.52 + underPool * 0.48;
        }
        else if (GlowMode < 2.5)
        {
            glowCol = lerp(GlowColor.rgb, GlowColor2.rgb, wave);
            glowPower = radialGlow * 0.48 + underPool * 0.44 + tightRim * (0.22 + 0.45 * hoverE);
            float scanPos = frac(TimeSec * 0.55 - PhaseOffset * 0.12) * 2.2 - 0.6;
            float band = exp(-pow((i.uv.x * 0.7 + i.uv.y * 0.5) - scanPos, 2.0) * 42.0);
            sheen = band * hoverE * 0.20 * tex.a;
        }
        else if (GlowMode < 3.5)
        {
            glowCol = lerp(GlowColor.rgb, GlowColor2.rgb, 0.55 * wave);
            glowPower = tightRim * 0.92 + radialGlow * 0.36 + underPool * 0.30;
        }
        else
        {
            float3 prism = 0.5 + 0.5 * cos(6.28318 * (wave * 0.62 + float3(0.0, 0.33, 0.67)));
            glowCol = lerp(lerp(GlowColor.rgb, GlowColor2.rgb, wave), prism, 0.55);
            glowPower = radialGlow * 0.50 + underPool * 0.45 + tightRim * (0.25 + 0.40 * hoverE);
            float scanPos = frac(TimeSec * 0.45 - PhaseOffset * 0.14) * 2.2 - 0.6;
            float band = exp(-pow((i.uv.x * 0.7 + i.uv.y * 0.5) - scanPos, 2.0) * 36.0);
            sheen = band * (0.06 + hoverE * 0.16) * tex.a;
        }

        // True premultiplied optical additive light outside silhouette (no chalky grey fog).
        float outside = 1.0 - tex.a;
        glowRgb = glowCol * (glowPower * energy * 0.72 * outside);
        glowA = saturate(glowPower * energy * 0.14) * outside;
        iconRgb += glowCol * (sheen + hoverE * 0.06 * tex.a);
    }

    float3 outRgb = saturate(iconRgb + glowRgb) * Opacity;
    float outAlpha = saturate(tex.a + max(shadowAlpha, glowA)) * Opacity;
    return float4(outRgb, outAlpha);
}
