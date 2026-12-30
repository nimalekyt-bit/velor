// ---------- MODE 4: MOONLIT SAKURA SEA (REAL SPRITE ATLAS + LIVE WATER & WIND) ----------
// Samples the user's clean high-res moonlit sakura sea plate (register t1) with NO frozen
// petals, and composites REAL photorealistic cherry blossoms & curved 3D petals from the
// 4x4 premultiplied RGBA atlas (register t3):
//   - Organic wind swaying overhanging sakura branches while keeping the moon round & steady
//   - Live multi-scale perspective lake waves, random concentric petal rings ("bubbling"),
//     real capillary ripples on click (refracting the moon reflection!), and cursor wake trails
//   - Floating real sakura petals drifting on the water with subtle mirror reflections
//   - 4 depth layers of falling real atlas petals & occasional full blossoms (with moon backlit
//     sheen, cursor wind swirl, finger breeze trail, and foreground lens-bokeh macro layer)
//   - Click-triggered bursts of real spinning atlas petals & audio-reactive moonlight glow

float3 sak_sample_plate(float2 uv)
{
    float2 sUv = 0.024 + 0.952 * saturate(uv);
    float crop = min(1.0, 1.77778 / max(VirtualAspect, 0.5));
    sUv.y = 0.50 + (sUv.y - 0.50) * crop;
    return SakuraBackdrop.SampleLevel(LinearClamp, sUv, 0).rgb;
}

// Sample a single premultiplied RGBA sprite from the 4x4 petal/blossom atlas.
float4 sak_sample_atlas_cell(float2 localUv, int cellIdx)
{
    // Safe inset inside the cell prevents any neighbor bleed under bilinear filtering.
    if (abs(localUv.x) > 0.46 || abs(localUv.y) > 0.46) return 0.0;
    float col = (float)(cellIdx & 3);
    float row = (float)((cellIdx >> 2) & 3);
    float2 atlasUv = (float2(col, row) + localUv + 0.5) * 0.25;
    return SakuraPetals.SampleLevel(LinearClamp, atlasUv, 0);
}

// Sample rotated & gently foreshortened atlas sprite; optional soft 5-tap bokeh blur for DOF.
float4 sak_sample_sprite(float2 q, float size, float ang, float squeeze, int cellIdx, float blur)
{
    float cs = cos(ang), sn = sin(ang);
    float2 rq = float2(q.x * cs - q.y * sn, q.x * sn + q.y * cs) / max(size, 1e-5);
    rq.x /= max(squeeze, 0.35);
    if (abs(rq.x) > 0.52 || abs(rq.y) > 0.52) return 0.0;
    if (blur <= 0.004) return sak_sample_atlas_cell(rq, cellIdx);
    float4 acc = sak_sample_atlas_cell(rq, cellIdx) * 0.32;
    acc += sak_sample_atlas_cell(rq + float2( blur,  0.0), cellIdx) * 0.17;
    acc += sak_sample_atlas_cell(rq + float2(-blur,  0.0), cellIdx) * 0.17;
    acc += sak_sample_atlas_cell(rq + float2( 0.0,  blur), cellIdx) * 0.17;
    acc += sak_sample_atlas_cell(rq + float2( 0.0, -blur), cellIdx) * 0.17;
    return acc;
}

// Premultiplied-alpha composite with natural lighting tint & moonlight rim translucency.
float3 sak_blend_petal(float3 bg, float4 sp, float3 lightTint, float alphaScale)
{
    float a = saturate(sp.a * alphaScale);
    if (a < 0.003) return bg;
    float3 rgb = sp.rgb * lightTint * alphaScale;
    return bg * (1.0 - a) + rgb;
}

// Floating real sakura petals bobbing gently on the moving lake surface (with soft reflections).
float3 sak_water_petals(float3 bg, float2 wPos, float2 waterShift, float t, float shore,
                        float vUvY, float scale, float seed, float thresh, float minSz, float maxSz,
                        float2 moonWorld, float hiBoost)
{
    float waterY = vUvY - shore;
    if (waterY < 0.008) return bg;
    float2 drift = float2(0.018 * t, 0.0);
    float2 p = wPos + waterShift * 2.2 - drift;
    // Perspective-foreshortened grid on the water plane.
    float depth = saturate(waterY / (1.0 - shore));
    float2 sp = float2(p.x * scale, (log(1.0 + waterY * 16.0)) * scale * 0.62);
    float2 id = floor(sp);
    float2 gv = frac(sp) - 0.5;
    float rnd = hash21(id + seed);
    if (rnd < thresh - saturate(Detail - 0.85) * 0.08) return bg;

    float r2 = hash21(id + seed + 13.7);
    float r3 = hash21(id + seed + 41.3);
    float bob = sin(t * (1.6 + r2 * 1.2) + r3 * 6.28318) * 0.08;
    float2 q = gv - float2((r2 - 0.5) * 0.36, (r3 - 0.5) * 0.28 + bob);
    // Flatten vertically to sit flat on the perspective lake surface!
    q.y *= 1.85;
    float sz = lerp(minSz, maxSz, r2) * lerp(0.55, 1.35, depth);
    float ang = rnd * 6.28318 + sin(t * 0.7 + r2 * 9.0) * 0.22;
    int cell = 4 + (int)floor(frac(r3 * 13.7) * 12.0);
    float4 sprite = sak_sample_sprite(q, sz, ang, 1.0, cell, 0.012);
    if (sprite.a < 0.005) return bg;

    // Warm moonlight glow on petals floating down the moon's reflection path.
    float nearAxis = exp2(-abs(wPos.x - moonWorld.x) * 4.2);
    float3 tint = lerp(float3(0.86, 0.62, 0.78), float3(1.12, 0.90, 0.90), nearAxis * 0.78 + hiBoost * 0.15);
    float fade = smoothstep(0.008, 0.045, waterY);
    // Soft darker mirror smudge right beneath each floating petal for physical grounding.
    float4 refl = sak_sample_sprite(q - float2(0.0, sz * 0.42), sz * float2(1.0, 1.0).x, ang + 0.1, 0.95, cell, 0.032);
    bg = sak_blend_petal(bg, refl, float3(0.45, 0.22, 0.36), 0.28 * fade);
    return sak_blend_petal(bg, sprite, tint, lerp(0.68, 0.96, depth) * fade);
}

// Single depth layer of real falling atlas petals (plus rare full 5-petal blossoms!).
float3 sak_air_petal_layer(float3 bg, float2 wPos, float t, float scale, float speedMul, float seed,
                           float thresh, float minSz, float maxSz, float blurAmt, float alphaMul,
                           bool allowBlossoms, float2 windShift, float2 moonWorld, float hiBoost)
{
    float2 drift = float2(0.068, 0.105) * speedMul * t;
    float2 p = wPos - drift;
    float2 sp = p * scale;
    float2 id = floor(sp);
    float2 gv = frac(sp) - 0.5;
    float rnd = hash21(id + seed);
    if (rnd < thresh - saturate(Detail - 0.85) * 0.09) return bg;

    float r2 = hash21(id + seed + 17.3);
    float r3 = hash21(id + seed + 41.7);
    float r4 = hash21(id + seed + 73.1);
    float flutter = sin(t * (1.28 + r2 * 1.08) + r3 * 6.28318);
    float driftX  = cos(t * (0.88 + r3 * 0.92) + r2 * 6.28318);
    // Apply cursor wind to the sprite offset (not the grid hash!) so petals never pop or slice at cell edges.
    float2 localWind = clamp(windShift * scale * 0.35, -0.18, 0.18);
    float2 q = gv - float2((r2 - 0.5) * 0.36 + flutter * 0.12,
                           (r3 - 0.5) * 0.36 + driftX * 0.08) + localWind;

    float ang = t * (0.68 + r2 * 1.35) * (r3 > 0.5 ? 1.0 : -1.0) + rnd * 6.28318;
    float pitch = sin(t * (1.42 + r3 * 1.55) + r2 * 12.0);
    float squeeze = lerp(0.42, 1.0, abs(pitch));
    float sz = lerp(minSz, maxSz, r2);

    // Choose real curved petals (cells 4..15), occasionally a full flower (cells 0..3).
    int cell = (allowBlossoms && r4 > 0.84)
        ? (int)floor(frac(r4 * 31.7) * 4.0)
        : 4 + (int)floor(frac(r4 * 23.3) * 12.0);

    float4 sprite = sak_sample_sprite(q, sz, ang, squeeze, cell, blurAmt);
    if (sprite.a < 0.004) return bg;

    // Physical lighting: backlit warm rose-peach glow near the full moon, deeper magenta in shadows.
    float nearMoon = exp2(-dot(wPos - moonWorld, wPos - moonWorld) * 4.2);
    float sheen = pow(saturate(1.0 - abs(pitch - 0.30) * 3.0), 3.0) * (0.20 + 0.45 * hiBoost);
    float3 shadowTint = float3(0.84, 0.58, 0.76);
    float3 moonTint   = float3(1.18, 0.96, 0.94);
    float3 tint = lerp(shadowTint, moonTint, saturate(nearMoon * 0.75 + sheen + abs(pitch) * 0.25));
    return sak_blend_petal(bg, sprite, tint, alphaMul);
}

// Click interaction:
//   - On the lake: multi-ring capillary water ripples refracting the moon + splash droplets & petals
//   - On the sky/branches: swirling gust of 12 real spinning atlas petals + branch kick impulse
float3 sak_click_fx(float3 bg, float2 wPos, float shore, float2 moonWorld,
                    out float2 waterRip, out float2 branchKick, out float waterGlow, out float airGlow)
{
    waterRip = 0.0;
    branchKick = 0.0;
    waterGlow = 0.0;
    airGlow = 0.0;
    if (Interactive < 0.005) return bg;

    [unroll] for (int i = 0; i < 4; ++i)
    {
        float4 ev = Ripples[i];
        [branch] if (ev.w < 0.5) continue;
        float age = max(0.0, ev.z);
        if (age > 2.4) continue;

        float2 c = to_world(ev.xy);
        float2 rel = wPos - c;
        float isWaterClick = smoothstep(shore - 0.04, shore + 0.02, ev.y);
        float2 wRel = float2(rel.x, rel.y * lerp(1.0, 2.35, isWaterClick));
        float dist = max(length(wRel), 1e-4);
        float env = min(1.35, Interactive) * smoothstep(0.0, 0.04, age) * ss_down(1.35, 2.4, age);

        if (isWaterClick > 0.05)
        {
            float rad = 0.02 + 0.32 * (1.0 - exp2(-age * 2.1));
            float phase = (dist - rad) * 68.0;
            float packet = exp2(-abs(dist - rad) * 14.0) * exp2(-age * 1.25);
            float crest = (sin(phase) + 0.42 * sin(phase * 1.8 - 1.2)) * packet * env * isWaterClick;
            waterRip += (wRel / dist) * crest * 0.020;
            waterGlow += saturate(max(crest, 0.0)) * 0.48;
        }

        float rawDist = max(length(rel), 1e-4);
        float kickR = 0.04 + 0.38 * (1.0 - exp2(-age * 2.5));
        float wave = exp2(-abs(rawDist - kickR) * 20.0) * exp2(-age * 2.0);
        branchKick += (rel / rawDist) * wave * env * 0.018;
        airGlow += (wave * 0.28 + exp2(-rawDist * 16.0) * exp2(-age * 4.2) * 0.24) * env;

        if (rawDist > 0.62) continue;
        [unroll] for (int k = 0; k < 12; ++k)
        {
            float fk = (float)k;
            float seed = ev.x * 13.7 + ev.y * 7.3 + fk * 2.3999632;
            float rnd = hash21(float2(fk, seed));
            float ang = fk * 0.5235988 + (rnd - 0.5) * 0.38;
            float spd = (0.18 + 0.26 * rnd) * lerp(1.0, 0.78, isWaterClick);
            float2 vel = float2(cos(ang), sin(ang) * lerp(0.88, 0.52, isWaterClick) - lerp(0.16, 0.36, isWaterClick)) * spd;
            float2 pos = vel * (1.0 - exp2(-age * 2.3)) * 0.54 + float2(sin(age * 4.2 + fk) * 0.018, age * age * lerp(0.036, 0.095, isWaterClick));
            float2 q = rel - pos;
            float sz = (0.048 + 0.032 * rnd) * (1.0 - age * 0.14);
            if (dot(q, q) > sz * sz * 0.36) continue;
            float spin = age * (3.4 + rnd * 3.2) + fk;
            float squeeze = lerp(0.45, 1.0, abs(sin(age * 4.0 + fk * 1.7)));
            int cell = (k == 0) ? 0 : 4 + ((k * 3 + (int)(rnd * 12.0)) % 12);
            float4 sp = sak_sample_sprite(q, sz, spin, squeeze, cell, 0.006);
            float nearMoon = exp2(-dot(wPos - moonWorld, wPos - moonWorld) * 4.2);
            float3 tint = lerp(float3(1.06, 0.80, 0.90), float3(1.24, 1.02, 0.98), nearMoon * 0.65);
            bg = sak_blend_petal(bg, sp, tint, env * 0.98);
        }
    }
    return bg;
}

float3 scene_sakura_bloom(float2 vUv, float2 wPos, float t, float audio,
                          float2 ripDisp, float ripGlow, float selMask, float selBorder)
{
    float4 energy = saturate(Sound);
    float2 par = (CursorUv - 0.5) * Interactive;

    float2 moonUv = float2(0.500, 0.382);
    float2 moonWorld = to_world(moonUv);
    float shore = 0.648;
    float waterMask = smoothstep(shore - 0.012, shore + 0.025, vUv.y);
    float waterY = max(vUv.y - shore, 0.0);

    // Cursor wind & water wake field.
    float2 delta = wPos - to_world(CursorUv);
    float2 cVel = CursorVel * float2(VirtualAspect, 1.0);
    float v2 = dot(cVel, cVel);
    float speed = sqrt(v2 / (0.12 + v2));
    cVel *= rsqrt(1.0 + v2 * 1.6);
    float cursorField = exp2(-dot(delta, delta) * 14.0) * Interactive;
    float2 swirl = float2(-delta.y, delta.x) * (0.14 * speed + 0.08);
    float2 windBase = (delta * 0.16 - cVel * 0.15 + swirl) * cursorField;

    float2 fingerWake = 0.0;
    float fingerShimmer = 0.0;
    [branch] if (Interactive > 0.005 && Finger[0].w > 0.5)
    {
        [loop] for (int f = 0; f < 8; ++f)
        {
            float4 fp = Finger[f];
            if (fp.w < 0.5) break;
            float2 fd = wPos - to_world(fp.xy);
            float fDist = length(fd * float2(1.0, lerp(1.0, 2.2, waterMask)));
            float ageFade = ss_down(0.45, 1.35, fp.z) * exp2(-fp.z * 2.2) * Interactive;
            float fk = exp2(-fDist * fDist * 30.0) * ageFade;
            windBase += fd * fk * 0.22;
            if (fp.y > shore - 0.02)
            {
                float ring = sin(fDist * 75.0 - fp.z * 9.0) * exp2(-fDist * 14.0) * ageFade;
                fingerWake += (fd / max(length(fd), 1e-4)) * ring * 0.0085;
                fingerShimmer += saturate(ring) * 0.24;
            }
        }
    }

    // 1) Pre-evaluate click ripple & branch wind vectors (petals composited after waves!).
    bool anyRipple = Interactive > 0.005 && (Ripples[0].w + Ripples[1].w + Ripples[2].w + Ripples[3].w) > 0.5;
    float2 waterRip = 0.0;
    float2 branchKick = 0.0;
    float waterGlow = 0.0;
    float airGlow = 0.0;
    [branch] if (anyRipple)
    {
        [unroll] for (int i = 0; i < 4; ++i)
        {
            float4 ev = Ripples[i];
            [branch] if (ev.w < 0.5) continue;
            float age = max(0.0, ev.z);
            if (age > 2.4) continue;
            float2 c = to_world(ev.xy);
            float2 rel = wPos - c;
            float isWaterClick = smoothstep(shore - 0.04, shore + 0.02, ev.y);
            float2 wRel = float2(rel.x, rel.y * lerp(1.0, 2.35, isWaterClick));
            float dist = max(length(wRel), 1e-4);
            float env = min(1.35, Interactive) * smoothstep(0.0, 0.04, age) * ss_down(1.35, 2.4, age);
            if (isWaterClick > 0.05)
            {
                float rad = 0.02 + 0.28 * (1.0 - exp2(-age * 2.1));
                float phase = (dist - rad) * 62.0;
                float packet = exp2(-abs(dist - rad) * 18.0) * exp2(-age * 1.45);
                float crest = sin(phase) * packet * env * isWaterClick;
                waterRip += (wRel / dist) * crest * 0.015;
                waterGlow += saturate(max(crest, 0.0)) * 0.34;
            }
            float rawDist = max(length(rel), 1e-4);
            float kickR = 0.04 + 0.34 * (1.0 - exp2(-age * 2.6));
            float wave = exp2(-abs(rawDist - kickR) * 24.0) * exp2(-age * 2.2);
            branchKick += (rel / rawDist) * wave * env * 0.012;
        }
    }

    // Anchor sway & water displacement cleanly at all frame borders to eliminate right-edge stretch smears!
    float edgeLockX = smoothstep(0.0, 0.11, vUv.x) * smoothstep(1.0, 0.89, vUv.x);
    float edgeLockY = smoothstep(0.0, 0.08, vUv.y);
    float edgeLock = edgeLockX * edgeLockY;

    // 2) Overhanging sakura branches sway noticeably in the wind while the full moon stays round & crisp!
    float2 moonD = (vUv - moonUv) * float2(VirtualAspect, 1.0);
    float avoidMoon = smoothstep(0.18, 0.30, length(moonD));
    float canopyZone = smoothstep(shore + 0.02, 0.14, vUv.y) * avoidMoon;
    float tips = saturate(smoothstep(0.44, 0.08, vUv.x) * 0.85 + smoothstep(0.55, 0.86, vUv.x));
    float gust = 0.72 + 0.38 * sin(t * 0.42) + 0.55 * energy.x;
    float swayX = sin(t * 1.05 + vUv.x * 5.2 + vUv.y * 2.9) * 0.0068
                + sin(t * 2.05 + vUv.x * 11.0 - vUv.y * 4.5) * 0.0024;
    float swayY = cos(t * 1.32 + vUv.x * 6.8 + vUv.y * 3.1) * 0.0030;
    float2 branchShift = (float2(swayX, swayY) * gust + branchKick * 0.70 + windBase * 0.015)
                       * canopyZone * (0.45 + 0.55 * tips) * edgeLock;

    // 3) Live "bubbling" lake waves + random concentric droplet rings.
    float2 waveUv = float2(wPos.x * 16.0, log(1.0 + waterY * 14.0) * 68.0 - t * 0.78);
    float w1 = noise2(waveUv) - 0.5;
    float w2 = noise2(waveUv * float2(2.8, 1.9) + float2(t * 0.36, -t * 1.45)) - 0.5;
    float swell = sin(waveUv.y * 0.75 + waveUv.x * 0.55 + w1 * 2.0 + t * 1.35);
    float waveComb = w1 * 0.55 + w2 * 0.35 + swell * 0.14;

    float2 bg1 = float2(wPos.x * 4.4, waterY * 14.0);
    float s1 = hash21(floor(bg1) + 7.1);
    float p1 = frac(t * 0.46 + s1);
    float d1 = length((frac(bg1) - 0.5) * float2(1.0, 2.1));
    float ring1 = exp2(-abs(d1 - p1 * 0.46) * 28.0) * (1.0 - p1) * smoothstep(0.52, 0.94, s1);

    float2 bg2 = float2(wPos.x * 6.8 + 3.7, waterY * 21.0 + 1.4);
    float s2 = hash21(floor(bg2) + 23.4);
    float p2 = frac(t * 0.58 + s2);
    float d2 = length((frac(bg2) - 0.5) * float2(1.0, 2.2));
    float ring2 = exp2(-abs(d2 - p2 * 0.44) * 32.0) * (1.0 - p2) * smoothstep(0.58, 0.96, s2);
    float bubbles = ring1 + ring2 * 0.85;

    float edgeSoftX = smoothstep(0.0, 0.06, vUv.x) * smoothstep(1.0, 0.94, vUv.x);
    float2 waterShift = (float2(waveComb * (0.0068 + waterY * 0.025) * edgeLockX, (w2 * 0.0040 + bubbles * 0.0065) * (0.45 + waterY * 2.5))
                        + (waterRip + fingerWake) * edgeSoftX) * waterMask;

    float2 uv = vUv - par * float2(0.011, 0.007) * edgeLock + branchShift + waterShift;
    float3 col = sak_sample_plate(uv);

    // Subtle moonlight breathing & shimmering water glints.
    float moonPulse = 1.0 + 0.05 * sin(t * 0.85) + 0.12 * energy.x + 0.08 * energy.w;
    float moonHalo = exp2(-dot(moonD, moonD) * 9.5) * (0.055 + 0.045 * Bloom) * moonPulse;
    col = pow(max(col, 0.0), 1.04) * 1.02;
    col += float3(1.00, 0.74, 0.72) * moonHalo * (1.0 - waterMask * 0.85);

    if (waterMask > 0.01)
    {
        float reflAxis = exp2(-abs(vUv.x - moonUv.x) * 3.8);
        float glint = smoothstep(0.14, 0.46, waveComb + 0.22) * reflAxis;
        float bubbleHighlight = bubbles * (0.38 + 0.52 * reflAxis);
        col += float3(1.00, 0.86, 0.84) * (glint * (0.30 + 0.36 * energy.z) + bubbleHighlight + waterGlow + fingerShimmer)
             * waterMask * (0.76 + 0.35 * Bloom);

        // 4) Real photorealistic floating petals bobbing on the moving lake surface!
        col = sak_water_petals(col, wPos, waterShift, t, shore, vUv.y, 6.2, 3.3, 0.66, 0.20, 0.36, moonWorld, energy.z);
        col = sak_water_petals(col, wPos, waterShift, t, shore, vUv.y, 4.1, 17.9, 0.74, 0.26, 0.44, moonWorld, energy.z);
    }

    // Subtle edge depth so frosted dock & desktop icons stay super crisp.
    col *= 1.0 - 0.10 * ss_down(0.0, 0.18, vUv.y);
    col *= 1.0 - 0.18 * smoothstep(0.78, 1.0, vUv.y);

    // 5) 4 depth layers of REAL photorealistic falling blossoms & curved 3D petals!
    float2 petalWind = windBase * 0.60;
    col = sak_air_petal_layer(col, wPos, t, 11.5, 0.50, 3.1,  0.74, 0.26, 0.38, 0.025, 0.62, false, petalWind * 0.38, moonWorld, energy.z);
    col = sak_air_petal_layer(col, wPos, t, 7.6,  0.76, 11.7, 0.76, 0.28, 0.44, 0.008, 0.88, false, petalWind * 0.68, moonWorld, energy.z);
    col = sak_air_petal_layer(col, wPos, t, 4.8,  1.05, 29.4, 0.79, 0.30, 0.48, 0.000, 0.96, true,  petalWind * 1.00, moonWorld, energy.z + energy.w);
    // Rare dreamy lens-bokeh foreground macro petals drifting past the camera!
    col = sak_air_petal_layer(col, wPos, t, 2.5,  1.42, 47.9, 0.88, 0.34, 0.54, 0.045, 0.68, true,  petalWind * 1.38, moonWorld, energy.z);

    // 6) Click petal burst (real spinning atlas petals!) + soft cursor breeze glow.
    [branch] if (anyRipple)
    {
        float2 unusedW, unusedB;
        float unusedWG;
        col = sak_click_fx(col, wPos, shore, moonWorld, unusedW, unusedB, unusedWG, airGlow);
    }
    col += float3(1.00, 0.76, 0.84) * (airGlow * 0.22 + cursorField * 0.024 * (0.3 + speed));
    col += float3(1.00, 0.82, 0.88) * (selMask * 0.08 + selBorder * 0.34);
    return col;
}
