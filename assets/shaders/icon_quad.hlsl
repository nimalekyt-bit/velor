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
    float4 GlowParams; // x: radius (0.5..1.6), y: speed (0.2..2.5), z: custom_pure (0/1), w: reserved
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
    float2 pad = RectSize * 0.56;
    float2 px = (RectPos - pad) + corner * (RectSize + pad * 2.0);
    float2 ndc = (px / SurfaceSize) * float2(2.0, -2.0) + float2(-1.0, 1.0);
    VSOut o;
    o.pos = float4(ndc, 0.0, 1.0);
    o.uv = corner * 2.12 - 0.56;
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

float4 sample_mip_falloff(float2 uv, float mip)
{
    float2 edge = smoothstep(-0.34, 0.04, uv) * (1.0 - smoothstep(0.96, 1.34, uv));
    float mask = edge.x * edge.y;
    if (mask <= 0.001)
    {
        return float4(0.0, 0.0, 0.0, 0.0);
    }
    return IconTex.SampleLevel(LinearClamp, clamp(uv, 0.02, 0.98), mip) * mask;
}

float3 boost_chroma(float3 col)
{
    float luma = dot(col, float3(0.2126, 0.7152, 0.0722));
    float3 boosted = lerp(float3(luma, luma, luma), col, 1.45);
    float mx = max(max(boosted.r, boosted.g), boosted.b);
    return mx > 0.005 ? saturate(boosted / max(mx, 0.45)) : float3(0.25, 0.58, 1.0);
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
    float s0 = sample_zero_border(i.uv - float2(0.0, 0.042)).a;
    float s1 = sample_zero_border(i.uv - float2(0.020, 0.050)).a;
    float s2 = sample_zero_border(i.uv - float2(-0.020, 0.050)).a;
    float s3 = sample_zero_border(i.uv - float2(0.0, 0.072)).a;
    float s4 = sample_zero_border(i.uv - float2(0.036, 0.068)).a;
    float s5 = sample_zero_border(i.uv - float2(-0.036, 0.068)).a;
    float shadowMask = s0 * 0.28 + s1 * 0.18 + s2 * 0.18 + s3 * 0.18 + s4 * 0.09 + s5 * 0.09;
    float shadowAlpha = shadowMask * 0.30 * (1.0 - tex.a);

    float hoverE = saturate(Highlight);
    float topEdge = saturate((0.55 - i.uv.y) * 1.4) * saturate(1.0 - tight_edge_alpha(i.uv - float2(0.0, 0.015), 0.014));
    float diag = i.uv.x * 0.68 + i.uv.y * 0.52;
    float sheenBand = exp(-pow(diag - (0.15 + hoverE * 0.52), 2.0) * 32.0) * hoverE * 0.22 * tex.a;
    float3 iconRgb = tex.rgb * (1.0 + hoverE * 0.14)
        + float3(0.96, 0.98, 1.0) * (hoverE * topEdge * 0.18 * tex.a + sheenBand);
    float3 glowRgb = float3(0.0, 0.0, 0.0);
    float glowA = 0.0;

    if (GlowMode > 0.5 && GlowColor.a > 0.005)
    {
        float rad = clamp(GlowParams.x > 0.1 ? GlowParams.x : 1.0, 0.5, 1.6);
        float spd = clamp(GlowParams.y > 0.05 ? GlowParams.y : 1.0, 0.2, 2.5);
        float t = TimeSec * spd;
        float2 guv = (i.uv - 0.5) / rad + 0.5;
        float4 m4 = sample_mip_falloff(guv, 3.8);
        float4 mSil = sample_mip_falloff(guv, 2.8);
        float3 iconChroma = boost_chroma(m4.rgb / max(m4.a, 0.08));

        // Sculpted silhouette-aware + soft radial glow with smooth vertical taper so it never looks like a milky square box.
        float2 cD = (i.uv - float2(0.5, 0.52)) / (0.58 * rad);
        float cLen = length(cD);
        float radialMask = 1.0 - smoothstep(0.54, 0.98, length((i.uv - 0.5) / 0.92));
        float edgeTaper = smoothstep(-0.38, 0.02, i.uv.y) * (1.0 - smoothstep(0.98, 1.38, i.uv.y));
        float softHalo = (exp(-cLen * cLen * 3.1) * 0.52 + saturate(mSil.a) * 0.58) * radialMask * edgeTaper;
        float coreHalo = exp(-cLen * cLen * 6.8) * radialMask * edgeTaper;

        // Sleek elliptical ambient reflection pool resting cleanly beneath the icon on the dock glass.
        float2 floorD = (i.uv - float2(0.5, 0.93)) * float2(1.65 / rad, 4.2 / rad);
        float floorPool = exp(-dot(floorD, floorD)) * smoothstep(0.62, 0.96, i.uv.y) * radialMask * edgeTaper;

        float tightRim = saturate(tight_edge_alpha(i.uv, 0.014 * rad) * 1.18 - tex.a) * (1.0 - tex.a) * 0.58;
        float coreFil = saturate(tight_edge_alpha(i.uv, 0.015 * (0.9 + 0.1 * rad)) * 1.35 - tex.a) * (1.0 - tex.a);

        float wave = 0.5 + 0.5 * sin(t * 2.1 - PhaseOffset + (i.uv.x * 2.6 + i.uv.y * 1.8));
        float breathe = 0.86 + 0.14 * sin(t * 1.9 - PhaseOffset);
        float idleFloor = (GlowColor2.a > 0.5 ? 0.22 : 0.0) * (0.35 + 0.65 * ActiveEnergy) * breathe;
        float energy = saturate(max(idleFloor, hoverE + ActiveEnergy * 0.26)) * GlowColor.a;

        // Keep user-picked custom colors rich & pure; avoid washing them out.
        float iconMix = GlowParams.z > 0.5 ? 0.05 : 0.38;
        float3 baseGlowCol = lerp(GlowColor.rgb, iconChroma, iconMix);
        float3 glowCol = baseGlowCol;
        float glowPower = 0.0;
        float sheen = 0.0;

        if (GlowMode < 1.5)
        {
            glowCol = lerp(baseGlowCol, GlowColor2.rgb, 0.26 * wave);
            glowPower = softHalo * 0.62 + coreHalo * 0.36 + floorPool * 0.44;
        }
        else if (GlowMode < 2.5)
        {
            float ang = atan2(i.uv.y - 0.5, i.uv.x - 0.5);
            float caustic = 0.5 + 0.5 * cos(ang * 2.0 - t * 2.4 + PhaseOffset);
            float harmonic = 0.5 + 0.5 * sin(ang * 3.0 + t * 1.7 - PhaseOffset);
            glowCol = lerp(baseGlowCol, GlowColor2.rgb, 0.58 * caustic + 0.24 * harmonic);
            glowPower = (softHalo * 0.58 + coreHalo * 0.34) * (0.72 + 0.48 * caustic) + tightRim * (0.35 + hoverE * 0.65) + floorPool * 0.40;
            float scanPos = frac(t * 0.52 - PhaseOffset * 0.12) * 2.2 - 0.6;
            float band = exp(-pow((i.uv.x * 0.7 + i.uv.y * 0.5) - scanPos, 2.0) * 40.0);
            sheen = band * hoverE * 0.22 * tex.a;
        }
        else if (GlowMode < 3.5)
        {
            float ang = atan2(i.uv.y - 0.5, i.uv.x - 0.5);
            float comet = pow(0.5 + 0.5 * cos(ang - t * 3.0 + PhaseOffset), 4.0);
            glowCol = lerp(baseGlowCol, GlowColor2.rgb, 0.52 * comet);
            glowCol = lerp(glowCol, float3(1.0, 1.0, 1.0), 0.32 * coreFil * (0.55 + 0.45 * comet));
            glowPower = coreFil * (0.85 + 0.42 * comet) + softHalo * 0.38 + floorPool * 0.30;
        }
        else if (GlowMode < 4.5)
        {
            float3 prism = 0.5 + 0.5 * cos(6.28318 * (wave * 0.68 + i.uv.x * 0.46 + float3(0.0, 0.33, 0.67)));
            glowCol = lerp(lerp(baseGlowCol, GlowColor2.rgb, wave), prism, GlowParams.z > 0.5 ? 0.32 : 0.72);
            glowPower = softHalo * 0.64 + coreHalo * 0.32 + tightRim * (0.28 + hoverE * 0.52) + floorPool * 0.36;
            float scanPos = frac(t * 0.46 - PhaseOffset * 0.14) * 2.2 - 0.6;
            float band = exp(-pow((i.uv.x * 0.7 + i.uv.y * 0.5) - scanPos, 2.0) * 34.0);
            sheen = band * (0.08 + hoverE * 0.20) * tex.a;
        }
        else
        {
            float d = length(i.uv - 0.5);
            float phase = frac(t * 0.72 - PhaseOffset * 0.18);
            float ringR = 0.28 + phase * 0.40 * rad;
            float ripple = exp(-pow((d - ringR) * 10.5, 2.0)) * (1.0 - phase) * radialMask * edgeTaper;
            float corePulse = 0.68 + 0.32 * sin(t * 2.8 - PhaseOffset);
            glowCol = lerp(baseGlowCol, GlowColor2.rgb, phase * 0.65);
            glowPower = softHalo * 0.46 * corePulse + ripple * 0.92 + floorPool * 0.34;
            sheen = (0.04 + 0.14 * hoverE) * corePulse * tex.a;
        }

        // Rich saturated premultiplied optical glow without milky haze bleeding outside the icon.
        float outside = (1.0 - tex.a) * radialMask * edgeTaper;
        glowRgb = glowCol * (glowPower * energy * 0.72 * outside);
        glowA = saturate(glowPower * energy * 0.28) * outside;
        iconRgb += glowCol * (sheen + hoverE * 0.08 * tex.a);
    }

    float3 outRgb = saturate(iconRgb + glowRgb) * Opacity;
    float outAlpha = saturate(tex.a + max(shadowAlpha, glowA)) * Opacity;
    return float4(outRgb, outAlpha);
}
