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
    float2 pad = RectSize * 0.42;
    float2 px = (RectPos - pad) + corner * (RectSize + pad * 2.0);
    float2 ndc = (px / SurfaceSize) * float2(2.0, -2.0) + float2(-1.0, 1.0);
    VSOut o;
    o.pos = float4(ndc, 0.0, 1.0);
    o.uv = corner * 1.84 - 0.42;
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
    float3 iconRgb = tex.rgb * (1.0 + hoverE * 0.13) + float3(0.95, 0.98, 1.0) * (hoverE * topEdge * 0.16 * tex.a);
    float3 glowRgb = float3(0.0, 0.0, 0.0);
    float glowA = 0.0;

    if (GlowMode > 0.5 && GlowColor.a > 0.005)
    {
        float4 m2 = sample_mip_falloff(i.uv, 2.2);
        float4 m4 = sample_mip_falloff(i.uv, 3.8);
        float4 m5 = sample_mip_falloff(i.uv, 5.0);
        float3 iconChroma = boost_chroma(m4.rgb / max(m4.a, 0.08));

        // Glass deck reflection pool under the icon base.
        float2 floorUv = float2(i.uv.x, 1.0 - saturate((i.uv.y - 0.80) * 1.45));
        float4 floorSample = sample_mip_falloff(floorUv, 3.8);
        float2 floorD = (i.uv - float2(0.5, 0.98)) * float2(1.45, 2.5);
        float floorEllip = exp(-dot(floorD, floorD)) * smoothstep(0.62, 1.02, i.uv.y);
        float floorPool = floorEllip * (0.45 + 0.55 * floorSample.a);

        float tightRim = saturate(tight_edge_alpha(i.uv, 0.018) * 1.35 - tex.a) * (1.0 - tex.a);
        float coreFil = saturate(tight_edge_alpha(i.uv, 0.016) * 1.42 - tex.a) * (1.0 - tex.a);

        float wave = 0.5 + 0.5 * sin(TimeSec * 2.1 - PhaseOffset + (i.uv.x * 2.6 + i.uv.y * 1.8));
        float breathe = 0.88 + 0.12 * sin(TimeSec * 1.9 - PhaseOffset);
        float idleFloor = (GlowColor2.a > 0.5 ? 0.24 : 0.0) * (0.35 + 0.65 * ActiveEnergy) * breathe;
        float energy = saturate(max(idleFloor, hoverE + ActiveEnergy * 0.24)) * GlowColor.a;

        float3 baseGlowCol = lerp(GlowColor.rgb, iconChroma, 0.42);
        float3 glowCol = baseGlowCol;
        float glowPower = 0.0;
        float sheen = 0.0;

        if (GlowMode < 1.5)
        {
            glowCol = lerp(baseGlowCol, GlowColor2.rgb, 0.26 * wave);
            float corona = m2.a * 0.55 + m4.a * 0.65 + m5.a * 0.40;
            glowPower = corona * 0.68 + floorPool * 0.52;
        }
        else if (GlowMode < 2.5)
        {
            float ang = atan2(i.uv.y - 0.5, i.uv.x - 0.5);
            float caustic = 0.5 + 0.5 * cos(ang * 2.0 - TimeSec * 2.4 + PhaseOffset);
            glowCol = lerp(baseGlowCol, GlowColor2.rgb, 0.65 * caustic + 0.25 * wave);
            float corona = (m2.a * 0.52 + m4.a * 0.58 + m5.a * 0.34) * (0.72 + 0.52 * caustic);
            glowPower = corona * 0.70 + tightRim * (0.28 + 0.48 * hoverE) + floorPool * 0.44;
            float scanPos = frac(TimeSec * 0.55 - PhaseOffset * 0.12) * 2.2 - 0.6;
            float band = exp(-pow((i.uv.x * 0.7 + i.uv.y * 0.5) - scanPos, 2.0) * 42.0);
            sheen = band * hoverE * 0.22 * tex.a;
        }
        else if (GlowMode < 3.5)
        {
            glowCol = lerp(baseGlowCol, GlowColor2.rgb, 0.45 * wave);
            glowCol = lerp(glowCol, float3(1.0, 1.0, 1.0), 0.45 * coreFil);
            glowPower = coreFil * 0.96 + (m2.a * 0.65 + m4.a * 0.40) * 0.52 + floorPool * 0.38;
        }
        else
        {
            float3 prism = 0.5 + 0.5 * cos(6.28318 * (wave * 0.65 + i.uv.x * 0.45 + float3(0.0, 0.33, 0.67)));
            glowCol = lerp(lerp(baseGlowCol, GlowColor2.rgb, wave), prism, 0.62);
            float corona = m2.a * 0.54 + m4.a * 0.62 + m5.a * 0.36;
            glowPower = corona * 0.68 + tightRim * (0.30 + 0.42 * hoverE) + floorPool * 0.44;
            float scanPos = frac(TimeSec * 0.45 - PhaseOffset * 0.14) * 2.2 - 0.6;
            float band = exp(-pow((i.uv.x * 0.7 + i.uv.y * 0.5) - scanPos, 2.0) * 36.0);
            sheen = band * (0.07 + hoverE * 0.18) * tex.a;
        }

        // True premultiplied optical additive light outside silhouette (no chalky grey fog).
        float outside = 1.0 - tex.a;
        glowRgb = glowCol * (glowPower * energy * 0.80 * outside);
        glowA = saturate(glowPower * energy * 0.16) * outside;
        iconRgb += glowCol * (sheen + hoverE * 0.06 * tex.a);
    }

    float3 outRgb = saturate(iconRgb + glowRgb) * Opacity;
    float outAlpha = saturate(tex.a + max(shadowAlpha, glowA)) * Opacity;
    return float4(outRgb, outAlpha);
}
