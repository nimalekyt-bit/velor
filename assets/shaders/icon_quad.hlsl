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
        float rad = clamp(GlowParams.x > 0.1 ? GlowParams.x : 1.0, 0.5, 1.6);
        float spd = clamp(GlowParams.y > 0.05 ? GlowParams.y : 1.0, 0.2, 2.5);
        float t = TimeSec * spd;
        float2 guv = (i.uv - 0.5) / rad + 0.5;
        float4 m2 = sample_mip_falloff(guv, 2.2);
        float4 m4 = sample_mip_falloff(guv, 3.8);
        float4 m5 = sample_mip_falloff(guv, 5.0);
        float3 iconChroma = boost_chroma(m4.rgb / max(m4.a, 0.08));

        // Glass deck reflection pool under the icon base.
        float2 floorUv = float2(i.uv.x, 1.0 - saturate((i.uv.y - 0.80) * 1.45));
        float4 floorSample = sample_mip_falloff(floorUv, 3.8);
        float2 floorD = (i.uv - float2(0.5, 0.98)) * float2(1.45 / rad, 2.5 / rad);
        float floorEllip = exp(-dot(floorD, floorD)) * smoothstep(0.62, 1.02, i.uv.y);
        float floorPool = floorEllip * (0.45 + 0.55 * floorSample.a);

        float tightRim = saturate(tight_edge_alpha(i.uv, 0.018 * rad) * 1.35 - tex.a) * (1.0 - tex.a);
        float coreFil = saturate(tight_edge_alpha(i.uv, 0.016 * (0.85 + 0.15 * rad)) * 1.45 - tex.a) * (1.0 - tex.a);

        float wave = 0.5 + 0.5 * sin(t * 2.1 - PhaseOffset + (i.uv.x * 2.6 + i.uv.y * 1.8));
        float breathe = 0.86 + 0.14 * sin(t * 1.9 - PhaseOffset);
        float idleFloor = (GlowColor2.a > 0.5 ? 0.28 : 0.0) * (0.35 + 0.65 * ActiveEnergy) * breathe;
        float energy = saturate(max(idleFloor, hoverE + ActiveEnergy * 0.26)) * GlowColor.a;

        // Keep user-picked custom colors vibrant & true without muddying them with icon chroma.
        float iconMix = GlowParams.z > 0.5 ? 0.08 : 0.36;
        float3 baseGlowCol = lerp(GlowColor.rgb, iconChroma, iconMix);
        float3 glowCol = baseGlowCol;
        float glowPower = 0.0;
        float sheen = 0.0;

        if (GlowMode < 1.5)
        {
            // SoftBloom: silky dual-stage Gaussian optical halo + subtle warm bloom.
            glowCol = lerp(baseGlowCol, GlowColor2.rgb, 0.24 * wave);
            float corona = m2.a * 0.58 + m4.a * 0.72 + m5.a * 0.44;
            glowPower = corona * 0.74 + floorPool * 0.56;
        }
        else if (GlowMode < 2.5)
        {
            // LiquidFlow: silky dual-tone caustic stream rotating around silhouette.
            float ang = atan2(i.uv.y - 0.5, i.uv.x - 0.5);
            float caustic = 0.5 + 0.5 * cos(ang * 2.0 - t * 2.4 + PhaseOffset);
            float harmonic = 0.5 + 0.5 * sin(ang * 3.0 + t * 1.7 - PhaseOffset);
            glowCol = lerp(baseGlowCol, GlowColor2.rgb, 0.55 * caustic + 0.25 * harmonic);
            float corona = (m2.a * 0.56 + m4.a * 0.64 + m5.a * 0.38) * (0.72 + 0.54 * caustic);
            glowPower = corona * 0.74 + tightRim * (0.32 + 0.52 * hoverE) + floorPool * 0.48;
            float scanPos = frac(t * 0.52 - PhaseOffset * 0.12) * 2.2 - 0.6;
            float band = exp(-pow((i.uv.x * 0.7 + i.uv.y * 0.5) - scanPos, 2.0) * 40.0);
            sheen = band * hoverE * 0.24 * tex.a;
        }
        else if (GlowMode < 3.5)
        {
            // NeonRing: razor-clean glowing perimeter ring + orbital highlight comet.
            float ang = atan2(i.uv.y - 0.5, i.uv.x - 0.5);
            float comet = pow(0.5 + 0.5 * cos(ang - t * 3.0 + PhaseOffset), 4.0);
            glowCol = lerp(baseGlowCol, GlowColor2.rgb, 0.48 * comet);
            glowCol = lerp(glowCol, float3(1.0, 1.0, 1.0), 0.42 * coreFil * (0.55 + 0.45 * comet));
            glowPower = coreFil * (0.98 + 0.38 * comet) + (m2.a * 0.68 + m4.a * 0.44) * 0.54 + floorPool * 0.42;
        }
        else if (GlowMode < 4.5)
        {
            // AuroraPrism: smooth multi-band iridescent veil shimmering around contour.
            float3 prism = 0.5 + 0.5 * cos(6.28318 * (wave * 0.68 + i.uv.x * 0.46 + float3(0.0, 0.33, 0.67)));
            glowCol = lerp(lerp(baseGlowCol, GlowColor2.rgb, wave), prism, GlowParams.z > 0.5 ? 0.34 : 0.66);
            float corona = m2.a * 0.56 + m4.a * 0.66 + m5.a * 0.40;
            glowPower = corona * 0.72 + tightRim * (0.34 + 0.46 * hoverE) + floorPool * 0.46;
            float scanPos = frac(t * 0.46 - PhaseOffset * 0.14) * 2.2 - 0.6;
            float band = exp(-pow((i.uv.x * 0.7 + i.uv.y * 0.5) - scanPos, 2.0) * 34.0);
            sheen = band * (0.08 + hoverE * 0.20) * tex.a;
        }
        else
        {
            // PulseWave: concentric expanding luminous ripple synced to animation speed.
            float d = length((i.uv - 0.5) * float2(1.0, 1.0));
            float phase = frac(t * 0.72 - PhaseOffset * 0.18);
            float ringR = 0.28 + phase * 0.48 * rad;
            float ripple = exp(-pow((d - ringR) * 7.5, 2.0)) * (1.0 - phase);
            float corePulse = 0.68 + 0.32 * sin(t * 2.8 - PhaseOffset);
            glowCol = lerp(baseGlowCol, GlowColor2.rgb, phase * 0.65);
            glowPower = (m2.a * 0.52 + m4.a * 0.58) * 0.68 * corePulse + ripple * 0.92 + tightRim * 0.42 + floorPool * 0.48;
            sheen = (0.04 + 0.14 * hoverE) * corePulse * tex.a;
        }

        // True premultiplied optical additive light outside silhouette (no chalky grey fog).
        float outside = 1.0 - tex.a;
        glowRgb = glowCol * (glowPower * energy * 0.86 * outside);
        glowA = saturate(glowPower * energy * 0.18) * outside;
        iconRgb += glowCol * (sheen + hoverE * 0.08 * tex.a);
    }

    float3 outRgb = saturate(iconRgb + glowRgb) * Opacity;
    float outAlpha = saturate(tex.a + max(shadowAlpha, glowA)) * Opacity;
    return float4(outRgb, outAlpha);
}
