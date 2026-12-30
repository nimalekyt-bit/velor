// ---------- MODE 1 PHOTO COMPOSITOR: LIVING ICELANDIC AURORA FJORD ----------
// Samples real snow-dusted basalt peaks & calm mirror fjord lake (register t4):
//   - Noise-free analytical 33-point mountain skyline curve traced from aurora_bg.jpg
//   - Three-layer atmospheric curtains: razor-bright oxygen-green lower ionization rim
//     fading smoothly into teal/violet solar-wind rays + faint high violet corona arc
//   - Subtle twinkling stars peeking realistically through transparent gaps in the aurora
//   - Dynamic snowy-ridge light bounce strictly catching bright snow & upper slopes
//   - True vertically-mirrored reflection rippling across moving lake water
//   - Smooth C-infinity Sky substorm ripple & organic Lake capillary refraction (NO dartboard!)

static const float kAurSky[33] = {
    0.397, 0.419, 0.439, 0.448, 0.507, 0.554, 0.593, 0.607,
    0.604, 0.601, 0.639, 0.664, 0.659, 0.643, 0.687, 0.705,
    0.716, 0.687, 0.646, 0.648, 0.624, 0.640, 0.665, 0.663,
    0.644, 0.669, 0.669, 0.647, 0.624, 0.616, 0.595, 0.569,
    0.548
};

float aur_skyline_y(float x)
{
    float f = saturate(x) * 32.0;
    int i0 = (int)floor(f);
    int i1 = min(i0 + 1, 32);
    return lerp(kAurSky[i0], kAurSky[i1], frac(f));
}

float3 aur_eval_curtain(float wx, float vy, float t, float2 cursorGust, float substorm, float rayBoost, float4 energy)
{
    // Two counter-drifting organic folds so the sky visibly dances in real time!
    float f1 = fbm3(float2(wx * 1.15 - t * 0.068 + cursorGust.x * 1.2, vy * 1.65 + t * 0.032));
    float f2 = fbm3(float2(wx * 2.10 + t * 0.052 + 4.3, vy * 1.25 - t * 0.041));
    float fold = sin(wx * 1.85 + t * 0.19 + f1 * 2.6 + substorm * 1.6) * 0.085
               + cos(wx * 3.10 - t * 0.14 + f2 * 2.1) * 0.045;
    float baseY = 0.43 + fold + cursorGust.y * 0.045 - substorm * 0.025 - energy.y * 0.018;

    // Vertical height above the crisp luminous oxygen-green lower rim.
    float hUp = baseY - vy;
    float below = smoothstep(-0.028, 0.015, hUp);
    float above = exp2(-max(0.0, hUp) * lerp(3.8, 2.5, saturate(rayBoost)));
    float lowerRim = exp2(-pow(hUp * 26.0, 2.0));

    // Aperiodic organic vertical solar-wind rays (multi-scale noise, ZERO repeating sine sausages!).
    float rayX = wx * 12.5 + f1 * 2.8 + (vy - baseY) * 1.45;
    float rayBroad = noise2(float2(rayX * 0.58 - t * 0.16, vy * 0.45 + 1.7));
    float rayFine  = noise2(float2(rayX * 1.65 + t * 0.11, vy * 0.65 - 3.2));
    float rayMicro = noise2(float2(rayX * 3.40 - t * 0.24, vy * 0.90 + 8.4));
    float rays = lerp(0.16, 1.42, smoothstep(0.22, 0.80, rayBroad * 0.50 + rayFine * 0.34 + rayMicro * 0.16));
    float foldPinch = smoothstep(0.20, 0.86, f1 * 0.62 + f2 * 0.52);
    float density = foldPinch * below * above * rays;
    float rimGlow = foldPinch * lowerRim * lerp(0.35, 1.15, rayBroad) * 0.42;

    // Secondary thinner higher arc drifting gently in opposite direction.
    float fold2 = cos(wx * 1.45 - t * 0.15 + f2 * 2.2 - substorm * 1.1) * 0.070;
    float baseY2 = 0.27 + fold2;
    float hUp2 = baseY2 - vy;
    float rays2 = lerp(0.22, 1.22, smoothstep(0.26, 0.82, noise2(float2(wx * 9.5 + t * 0.22 + 9.1, vy * 0.55)) * 0.65 + noise2(float2(wx * 21.0 - t * 0.14, vy * 0.8)) * 0.35));
    float density2 = smoothstep(-0.04, 0.025, hUp2) * exp2(-max(0.0, hUp2) * 4.8)
                   * smoothstep(0.28, 0.84, f2) * rays2 * 0.58;

    // Faint third distant violet corona veil high overhead for cinematic 3D atmospheric depth.
    float f3 = fbm3(float2(wx * 0.85 + t * 0.026 + 7.2, vy * 1.4 - t * 0.018));
    float corona = exp2(-pow((vy - 0.16 - 0.04 * sin(wx * 1.1 + t * 0.12)) * 6.5, 2.0))
                 * smoothstep(0.34, 0.86, f3) * 0.22;

    // Real oxygen emission gradient: intense mint-emerald lower rim -> cyan -> violet crown.
    float alt = saturate(hUp / lerp(0.32, 0.44, saturate(rayBoost)));
    float3 col1 = lerp(float3(0.06, 0.98, 0.56), float3(0.14, 0.78, 0.94), smoothstep(0.20, 0.60, alt));
    col1 = lerp(col1, float3(0.68, 0.24, 0.96), smoothstep(0.48, 0.96, alt));
    float alt2 = saturate(hUp2 / 0.24);
    float3 col2 = lerp(float3(0.12, 0.82, 0.74), float3(0.70, 0.26, 0.92), alt2);

    float musicLift = 1.0 + energy.x * 0.18 + energy.z * 0.14 * rayMicro;
    float boost = (1.0 + rayBoost * 1.15) * musicLift;
    return (col1 * (density * 1.12 + rimGlow) + col2 * density2 * 0.85 + float3(0.56, 0.22, 0.88) * corona) * boost;
}

float3 scene_aurora_photo(float2 vUv, float2 wPos, float t, float2 par, float2 delta,
                          float2 v, float speed, float gust, float chop, float fine,
                          float wake, float selMask, float selBorder, float4 energy)
{
    float cropA = min(1.0, 1.77778 / max(VirtualAspect, 0.5));
    float edgeA = smoothstep(0.0, 0.08, vUv.x) * smoothstep(1.0, 0.92, vUv.x)
                * smoothstep(0.0, 0.06, vUv.y) * smoothstep(1.0, 0.94, vUv.y);
    float shoreA = 0.818;
    float isLake = smoothstep(shoreA - 0.005, shoreA + 0.010, vUv.y);
    float lY = max(vUv.y - shoreA, 0.0);

    // Split click physics:
    //   - Lake click: organic dual expanding capillary swell bending real reflection (ZERO dartboard!)
    //   - Sky click:  smooth C-infinity magnetic substorm wave inside the curtains themselves
    float2 lakeRip = 0.0;
    float lakeCrest = 0.0;
    float substormShift = 0.0;
    float rayBoost = 0.0;
    float3 skyVeil = 0.0;
    [branch] if (Interactive > 0.005 && (Ripples[0].w + Ripples[1].w + Ripples[2].w + Ripples[3].w) > 0.5)
    {
        [unroll] for (int i = 0; i < 4; ++i)
        {
            float4 ev = Ripples[i];
            [branch] if (ev.w < 0.5) continue;
            float age = max(0.0, ev.z);
            if (age > 2.5) continue;
            float env = min(1.35, Interactive) * smoothstep(0.0, 0.07, age) * ss_down(1.35, 2.5, age);
            float2 c = to_world(ev.xy);
            float2 rel = wPos - c;
            float onWater = smoothstep(shoreA - 0.05, shoreA + 0.02, ev.y);
            if (onWater > 0.05)
            {
                float2 wRel = float2(rel.x, rel.y * 3.10);
                float dist = sqrt(dot(wRel, wRel) + 0.0001);
                float wob = (noise2(wPos * 12.0 + float2(t * 0.25, -t * 0.18)) - 0.5) * 0.024;
                float rad = 0.022 + 0.34 * (1.0 - exp2(-age * 1.65));
                float dR = dist + wob - rad;
                float pkt = exp2(-dR * dR * 210.0) * exp2(-age * 1.35);
                float trail = exp2(-(dR + 0.065) * (dR + 0.065) * 140.0) * exp2(-age * 1.75) * 0.45;
                float wave = (sin(dR * 26.0) * pkt + sin(dR * 18.0 - 0.9) * trail) * env * onWater;
                lakeRip += (wRel / dist) * wave * 0.015;
                lakeCrest += saturate(wave) * pkt;
            }
            // Sky magnetic substorm: smooth C-infinity horizontal wave inside curtain rays!
            float xDist = abs(rel.x);
            float waveX = 0.04 + 0.72 * (1.0 - exp2(-age * 1.85));
            float front = exp2(-pow((xDist - waveX) * 6.8, 2.0)) * exp2(-age * 1.05) * (1.0 - onWater) * env;
            float coreColumn = exp2(-xDist * xDist * 18.0) * exp2(-age * 1.65) * (1.0 - onWater) * env;
            float pulse = front * 0.85 + coreColumn * 0.70;
            float smoothDir = rel.x * rsqrt(rel.x * rel.x + 0.012);
            substormShift += pulse * smoothDir * 0.38;
            rayBoost += pulse;
            float altCurtain = exp2(-pow((vUv.y - 0.36) * 5.2, 2.0));
            skyVeil += lerp(float3(0.08, 0.94, 0.62), float3(0.64, 0.24, 0.96), smoothstep(0.45, 0.14, vUv.y))
                     * (front * 0.22 + coreColumn * 0.16) * altCurtain;
        }
    }

    float2 pUv = 0.018 + 0.964 * saturate(vUv - par * float2(0.010, 0.006) * edgeA);
    pUv.y = 0.50 + (pUv.y - 0.50) * cropA;
    float edgeX = smoothstep(0.0, 0.05, vUv.x) * smoothstep(1.0, 0.95, vUv.x);
    float lWave = ((chop - wake * 0.65) * (0.011 + lY * 0.032) + fine * 0.004) * edgeX;
    float shoreFeather = smoothstep(0.0, 0.048, lY);
    float2 lUv = pUv + float2(lWave + lakeRip.x * edgeX * shoreFeather, lakeRip.y * shoreFeather + fine * 0.003 * (0.5 + lY * 4.0)) * isLake;
    float3 plate = AuroraBackdrop.SampleLevel(LinearClamp, saturate(lUv), 0).rgb;

    // Animated aurora curtains stirred dynamically by cursor velocity, music & substorm clicks.
    float2 cursorGust = float2(-v.x * 0.035, -v.y * 0.025) * gust * Interactive;
    float3 aur = aur_eval_curtain(wPos.x - par.x * 0.022, vUv.y - par.y * 0.012, t, cursorGust, substormShift, rayBoost, energy);
    aur *= 1.0 + gust * (0.35 + 0.45 * speed) + energy.y * 0.26;
    aur += skyVeil * (0.75 + 0.45 * noise2(float2(wPos.x * 18.0 + t * 0.4, vUv.y * 1.4)));

    // Noise-free analytical mountain skyline mask matching the exact basalt peaks of aurora_bg.jpg!
    float skyY = aur_skyline_y(pUv.x);
    float skyPass = smoothstep(skyY + 0.009, skyY - 0.012, pUv.y);

    // Subtle twinkling high stars peeking through thin parts of the aurora veil.
    float aurLum = dot(aur, float3(0.2126, 0.7152, 0.0722));
    float3 stars = star_layer(wPos - par * 0.008, 62.0, t, 19.3, energy.z * 0.45)
                 * skyPass * (1.0 - saturate(aurLum * 0.9)) * 0.55;

    // Dynamic snowy-ridge light bounce catching bright snow streaks & upper slopes under curtains!
    float plateLum = dot(plate, float3(0.2126, 0.7152, 0.0722));
    float snowMask = smoothstep(0.06, 0.22, plateLum);
    float3 colOverhead = aur_eval_curtain(wPos.x, 0.36, t, cursorGust * 0.5, substormShift * 0.5, rayBoost * 0.65, energy);
    float3 mtnBounce = plate * (1.0 + colOverhead * lerp(0.32, 0.88, snowMask) * smoothstep(0.84, 0.38, vUv.y));
    float3 outCol = lerp(mtnBounce, plate + stars + aur * (0.85 + 0.28 * Bloom), skyPass);

    // True vertically-mirrored aurora reflection rippling optically across the real fjord lake!
    if (isLake > 0.01)
    {
        float mirrorY = shoreA - lY * 2.9;
        float3 reflAur = aur_eval_curtain(wPos.x + lWave * 2.0 + lakeRip.x * 5.6 * shoreFeather, mirrorY, t, cursorGust * 0.4, substormShift * 0.4, rayBoost * 0.55, energy);
        float sparkle = smoothstep(0.14, 0.54, chop + fine * 0.38);
        float reflFade = smoothstep(0.0, 0.032, lY) * (0.48 + 0.34 * exp2(-lY * 6.5));
        outCol += reflAur * reflFade * (0.64 + 0.56 * sparkle + 0.30 * energy.z) * isLake;
        // Delicate shimmer strictly where bright aurora light reflects — ZERO bullseye ring on dark water!
        outCol += reflAur * lakeCrest * (0.14 + 0.36 * sparkle) * shoreFeather * isLake;
        // Soft natural cursor disturbance: gently bends the mirror reflection without ANY dartboard rings!
        float2 cLakeD = float2(delta.x, delta.y * 3.1);
        float cTouch = exp2(-dot(cLakeD, cLakeD) * 32.0) * (0.14 + 0.86 * speed) * Interactive;
        float cSwirl = noise2(wPos * 22.0 - v * 2.0 + float2(t * 0.4, -t * 0.3));
        outCol += reflAur * cTouch * cSwirl * 0.38 * shoreFeather * isLake;
    }

    // Subtle calm mist clinging to the fjord waterline + occasional shooting star above peaks.
    float fMist = exp2(-pow((vUv.y - shoreA) * 24.0, 2.0));
    outCol += float3(0.05, 0.18, 0.16) * fMist * (0.40 + 0.32 * Bloom);
    outCol += shooting_star(vUv, t, 0.31) * skyPass * (0.48 + 0.25 * saturate(Detail));
    outCol += float3(0.16, 0.72, 0.62) * (selMask * 0.06 + selBorder * 0.26);
    return outCol;
}
