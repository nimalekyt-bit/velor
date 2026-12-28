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
    float4 GlowParams; // x: radius (0.5..1.6), y: speed (0.2..2.5), z: custom_pure (0/1), w: dock elevation + 1 (0 for plain icons, negative for reduced motion)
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

// Keep the sampler from repeating opaque edge texels beyond a square icon.
// A wider border on coarser mips gives a smooth falloff at the silhouette.
float4 soft_sample(float2 uv, float mip, float width)
{
    float2 edge = 1.0 - smoothstep(0.5 - width, 0.5 + width, abs(uv - 0.5));
    return IconTex.SampleLevel(LinearClamp, saturate(uv), mip) * edge.x * edge.y;
}

float soft_shadow(float2 uv, float mip, float spread)
{
    float2 d = float2(spread, spread * 0.65);
    return 0.36 * soft_sample(uv, mip, spread * 1.5).a
         + 0.16 * (soft_sample(uv + d, mip, spread * 1.5).a
                 + soft_sample(uv - d, mip, spread * 1.5).a
                 + soft_sample(uv + float2(d.x, -d.y), mip, spread * 1.5).a
                 + soft_sample(uv - float2(d.x, -d.y), mip, spread * 1.5).a);
}

float3 boost_chroma(float3 col)
{
    float luma = dot(col, float3(0.2126, 0.7152, 0.0722));
    float3 boosted = lerp(float3(luma, luma, luma), col, 1.45);
    float mx = max(max(boosted.r, boosted.g), boosted.b);
    return mx > 0.005 ? saturate(boosted / max(mx, 0.45)) : float3(0.25, 0.58, 1.0);
}

float4 ps_main(VSOut i) : SV_TARGET
{
    float4 tex = sample_zero_border(i.uv);
    float hoverE = saturate(Highlight);
    float lift = saturate(abs(GlowParams.w) - 1.0);
    bool dock = abs(GlowParams.w) >= 1.0;
    float edgePx = clamp(1.1 / max(RectSize.x, 1.0), 0.008, 0.03);
    float2 light = float2(0.38, 1.0) * edgePx;
    float above = sample_zero_border(i.uv - light).a;
    float below = sample_zero_border(i.uv + light).a;
    float bevel = clamp(below - above, -1.0, 1.0);
    float shadowAlpha = 0.0;
    if (tex.a < 0.998)
    {
        float contact = soft_shadow(i.uv - float2(0.0, 0.029), 2.0, 0.021);
        float ambient = soft_shadow(i.uv - float2(0.008, 0.074 + lift * 0.065),
                                    3.65 + 0.55 * lift, 0.066 + 0.044 * lift);
        float nearA = contact * lerp(0.44, 0.20, lift);
        float farA = ambient * lerp(0.35, 0.25, lift);
        shadowAlpha = (nearA + farA * (1.0 - nearA)) * (dock ? 1.0 : 0.58);
    }

    // Light only has room to brighten the energy not already reflected.
    float diag = dot(i.uv, float2(0.66, 0.54));
    float sweep = diag - lerp(-0.25, 1.38, hoverE);
    float gloss = exp(-sweep * sweep * 25.0) * hoverE * 0.115;
    float rimLight = saturate(bevel) * (dock ? 0.27 : 0.10);
    float3 iconRgb = tex.rgb * (1.0 - saturate(-bevel) * 0.18);
    iconRgb += max(tex.a - iconRgb, 0.0) * (rimLight + gloss + 0.038 * hoverE);
    float3 glowRgb = 0.0;
    float glowA = 0.0;

    if (GlowMode > 0.5 && GlowColor.a > 0.005)
    {
        float rad = clamp(GlowParams.x > 0.1 ? GlowParams.x : 1.0, 0.5, 1.6);
        float spd = clamp(GlowParams.y > 0.05 ? GlowParams.y : 1.0, 0.2, 2.5);
        float t = GlowParams.w < 0.0 ? 0.0 : TimeSec * spd;
        float2 guv = (i.uv - 0.5) / (0.92 + 0.12 * rad) + 0.5;
        float4 m4 = soft_sample(guv, 4.2, 0.19);
        float4 mSil = soft_sample(guv, 3.2, 0.09);
        float3 iconChroma = boost_chroma(m4.rgb / max(m4.a, 0.08));

        // Sculpted silhouette-aware + soft radial glow with smooth vertical taper so it never looks like a milky square box.
        float2 cD = (i.uv - float2(0.5, 0.52)) / (0.58 * rad);
        float cLen = length(cD);
        float radialMask = 1.0 - smoothstep(0.54, 0.98, length((i.uv - 0.5) / 0.92));
        float edgeTaper = smoothstep(-0.38, 0.02, i.uv.y) * (1.0 - smoothstep(0.98, 1.38, i.uv.y));
        float softHalo = (exp(-cLen * cLen * 1.12) * 0.78 + m4.a * 0.40 + mSil.a * 0.28) * radialMask * edgeTaper;
        float coreHalo = exp(-cLen * cLen * 6.8) * radialMask * edgeTaper;

        // Sleek elliptical ambient reflection pool resting cleanly beneath the icon on the dock glass.
        float2 floorD = (i.uv - float2(0.5, 0.99 + 0.08 * lift)) * float2(2.8 / rad, 7.0 / rad);
        float floorPool = exp(-dot(floorD, floorD)) * smoothstep(0.62, 0.96, i.uv.y) * radialMask * edgeTaper;

        float fillet = saturate(max(max(above, below), mSil.a) - tex.a);
        float tightRim = fillet * 0.50;
        float coreFil = fillet * 1.12;

        float wave = 0.5 + 0.5 * sin(t * 2.1 - PhaseOffset + (i.uv.x * 2.6 + i.uv.y * 1.8));
        float breathe = 0.86 + 0.14 * sin(t * 1.9 - PhaseOffset);
        float idleFloor = GlowColor2.a * (0.035 + 0.24 * ActiveEnergy) * breathe;
        float energy = saturate(idleFloor + hoverE * (1.0 - idleFloor)) * GlowColor.a;

        // Keep user-picked custom colors rich & pure; avoid washing them out.
        float iconMix = GlowParams.z > 0.5 ? 0.0 : 0.21;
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
            float delta = diag - scanPos;
            float band = exp(-delta * delta * 40.0);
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
            float delta = diag - scanPos;
            float band = exp(-delta * delta * 34.0);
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

        // The luminous pool widens as the icon rises, with a falloff
        // that stays inside the quad even at maximum radius.
        float outside = radialMask * edgeTaper;
        float2 spill = (i.uv - float2(0.5, 1.05 + 0.045 * lift)) * float2(3.0, 6.4);
        glowPower += (0.18 + 0.28 * lift) * exp(-dot(spill, spill));
        glowA = (1.0 - exp(-glowPower * energy * 1.10)) * outside;
        glowRgb = saturate(glowCol) * glowA;
        iconRgb += max(tex.a - iconRgb, 0.0) * glowCol * (sheen * 0.55 + hoverE * 0.035);
    }

    // Source-over composition in premultiplied space. Keep the contact
    // shadow between the luminous glass and the original app artwork.
    float reveal = (1.0 - tex.a) * (1.0 - shadowAlpha);
    float3 rgb = min(iconRgb, tex.a) + glowRgb * reveal;
    float alpha = tex.a + shadowAlpha * (1.0 - tex.a) + glowA * reveal;
    return float4(rgb, alpha) * saturate(Opacity);
}
