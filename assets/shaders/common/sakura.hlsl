// ---------- MODE 4: MOONLIT SAKURA SEA (REAL SPRITE ATLAS + LIVE WATER, CLOUDS & MUSIC) ----------
// Samples clean high-res moonlit sakura sea plate (register t1) and composites real 4x4
// premultiplied cherry blossom & petal atlas sprites (register t3):
//   - Organic pendulum sway on loose outer tips only (trunks & edges stay anchored & crisp!)
//   - Layered drifting sky cloud wisps lit warmly behind the full moon
//   - Cinematic Mie moon corona + faint 22-degree ice halo breathing with bass
//   - C-infinity multi-ripple capillary water clicks & smooth additive lake cursor wake
//   - Floating real sakura petals on water + 4 depth layers of falling petals & click bursts

float3 sak_sample_plate(float2 uv)
{
    float2 sUv = 0.024 + 0.952 * saturate(uv);
    float crop = min(1.0, 1.77778 / max(VirtualAspect, 0.5));
    sUv.y = 0.50 + (sUv.y - 0.50) * crop;
    return SakuraBackdrop.SampleLevel(LinearClamp, sUv, 0).rgb;
}

float4 sak_sample_atlas_cell(float2 localUv, int cellIdx)
{
    if (abs(localUv.x) > 0.46 || abs(localUv.y) > 0.46) return 0.0;
    float col = (float)(cellIdx & 3);
    float row = (float)((cellIdx >> 2) & 3);
    float2 atlasUv = (float2(col, row) + localUv + 0.5) * 0.25;
    return SakuraPetals.SampleLevel(LinearClamp, atlasUv, 0);
}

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

float3 sak_blend_petal(float3 bg, float4 sp, float3 lightTint, float alphaScale)
{
    float a = saturate(sp.a * alphaScale);
    if (a < 0.003) return bg;
    float3 rgb = sp.rgb * lightTint * alphaScale;
    return bg * (1.0 - a) + rgb;
}

float3 sak_water_petals(float3 bg, float2 wPos, float2 waterShift, float t, float shore,
                        float vUvY, float scale, float seed, float thresh, float minSz, float maxSz,
                        float2 moonWorld, float hiBoost)
{
    float waterY = vUvY - shore;
    if (waterY < 0.008) return bg;
    float2 drift = float2(0.018 * t, 0.0);
    float2 p = wPos + waterShift * 2.2 - drift;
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
    q.y *= 1.85;
    float sz = lerp(minSz, maxSz, r2) * lerp(0.55, 1.35, depth);
    float ang = rnd * 6.28318 + sin(t * 0.7 + r2 * 9.0) * 0.22;
    int cell = 4 + (int)floor(frac(r3 * 13.7) * 12.0);
    float4 sprite = sak_sample_sprite(q, sz, ang, 1.0, cell, 0.012);
    if (sprite.a < 0.005) return bg;

    float nearAxis = exp2(-abs(wPos.x - moonWorld.x) * 4.2);
    float3 tint = lerp(float3(0.86, 0.62, 0.78), float3(1.16, 0.92, 0.90), nearAxis * 0.78 + hiBoost * 0.22);
    float fade = smoothstep(0.008, 0.045, waterY);
    float4 refl = sak_sample_sprite(q - float2(0.0, sz * 0.42), sz, ang + 0.1, 0.95, cell, 0.032);
    bg = sak_blend_petal(bg, refl, float3(0.45, 0.22, 0.36), 0.28 * fade);
    return sak_blend_petal(bg, sprite, tint, lerp(0.68, 0.96, depth) * fade);
}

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
    float2 localWind = clamp(windShift * scale * 0.35, -0.18, 0.18);
    float2 q = gv - float2((r2 - 0.5) * 0.36 + flutter * 0.12,
                           (r3 - 0.5) * 0.36 + driftX * 0.08) + localWind;

    float ang = t * (0.68 + r2 * 1.35) * (r3 > 0.5 ? 1.0 : -1.0) + rnd * 6.28318;
    float pitch = sin(t * (1.42 + r3 * 1.55) + r2 * 12.0);
    float squeeze = lerp(0.42, 1.0, abs(pitch));
    float sz = lerp(minSz, maxSz, r2);

    int cell = (allowBlossoms && r4 > 0.84)
        ? (int)floor(frac(r4 * 31.7) * 4.0)
        : 4 + (int)floor(frac(r4 * 23.3) * 12.0);

    float4 sprite = sak_sample_sprite(q, sz, ang, squeeze, cell, blurAmt);
    if (sprite.a < 0.004) return bg;

    float nearMoon = exp2(-dot(wPos - moonWorld, wPos - moonWorld) * 4.0);
    float sheen = pow(saturate(1.0 - abs(pitch - 0.30) * 3.0), 3.0) * (0.20 + 0.55 * hiBoost);
    float3 shadowTint = float3(0.84, 0.58, 0.76);
    float3 moonTint   = float3(1.22, 0.98, 0.94);
    float3 tint = lerp(shadowTint, moonTint, saturate(nearMoon * 0.78 + sheen + abs(pitch) * 0.24));
    return sak_blend_petal(bg, sprite, tint, alphaMul);
}

float3 sak_click_fx(float3 bg, float2 wPos, float shore, float2 moonWorld, out float airGlow)
{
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
        float rawDist = max(length(rel), 1e-4);
        float env = min(1.35, Interactive) * smoothstep(0.0, 0.04, age) * ss_down(1.35, 2.4, age);

        float kickR = 0.04 + 0.38 * (1.0 - exp2(-age * 2.5));
        float wave = exp2(-pow((rawDist - kickR) * 18.0, 2.0)) * exp2(-age * 2.0);
        airGlow += (wave * 0.24 + exp2(-rawDist * 16.0) * exp2(-age * 4.2) * 0.22) * env;

        if (rawDist > 0.62) continue;
        [unroll] for (int k = 0; k < 10; ++k)
        {
            float fk = (float)k;
            float seed = ev.x * 13.7 + ev.y * 7.3 + fk * 2.3999632;
            float rnd = hash21(float2(fk, seed));
            float rnd2 = hash21(float2(seed, fk + 5.7));
            float ang = fk * 0.6283185 + (rnd - 0.5) * 0.95 + (rnd2 - 0.5) * 0.45;
            float spd = (0.11 + 0.30 * rnd * rnd2) * lerp(1.0, 0.72, isWaterClick);
            float2 vel = float2(cos(ang) + 0.22 * (rnd2 - 0.3), sin(ang) * lerp(0.84, 0.48, isWaterClick) - lerp(0.14, 0.28, isWaterClick)) * spd;
            float drag = 1.0 - exp2(-age * (1.8 + rnd * 1.4));
            float2 pos = vel * drag * 0.56 + float2(sin(age * (3.1 + rnd * 2.4) + fk) * 0.022 + age * 0.025, age * age * lerp(0.032, 0.088, isWaterClick));
            float2 q = rel - pos;
            float sz = (0.044 + 0.030 * rnd) * (1.0 - age * 0.16);
            if (dot(q, q) > sz * sz * 0.36) continue;
            float spin = age * (2.6 + rnd * 3.8) + fk * 1.9;
            float squeeze = lerp(0.40, 1.0, abs(sin(age * (3.2 + rnd2 * 2.2) + fk * 1.7)));
            int cell = (k == 0) ? 0 : 4 + ((k * 3 + (int)(rnd * 12.0)) % 12);
            float4 sp = sak_sample_sprite(q, sz, spin, squeeze, cell, 0.008);
            float nearMoon = exp2(-dot(wPos - moonWorld, wPos - moonWorld) * 4.2);
            float3 tint = lerp(float3(1.04, 0.78, 0.90), float3(1.22, 1.00, 0.96), nearMoon * 0.65);
            bg = sak_blend_petal(bg, sp, tint, env * 0.95);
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

    // Cursor wind & smooth lake bow-wake field.
    float2 delta = wPos - to_world(CursorUv);
    float2 cVel = CursorVel * float2(VirtualAspect, 1.0);
    float v2 = dot(cVel, cVel);
    float speed = sqrt(v2 / (0.12 + v2));
    cVel *= rsqrt(1.0 + v2 * 1.6);
    float cursorField = exp2(-dot(delta, delta) * 13.0) * Interactive;
    float2 swirl = float2(-delta.y, delta.x) * (0.14 * speed + 0.08);
    float2 windBase = (delta * 0.16 - cVel * 0.15 + swirl) * cursorField;

    // Smooth C-infinity additive water wake & bow ripple when cursor moves over the lake!
    float2 fingerWake = 0.0;
    float fingerShimmer = 0.0;
    if (waterMask > 0.02 && CursorUv.y > shore - 0.03)
    {
        float2 cw = float2(delta.x, delta.y * 2.55);
        float cD = sqrt(dot(cw, cw) + 0.0002);
        float cEnv = exp2(-dot(cw, cw) * 28.0) * Interactive * (0.18 + 0.82 * speed);
        float cWave = sin(cD * 44.0 - speed * 3.0) * cEnv;
        fingerWake += (cw / cD) * cWave * 0.011;
        fingerShimmer += saturate(cWave) * 0.30;
    }
    [branch] if (Interactive > 0.005 && Finger[0].w > 0.5)
    {
        float wAcc = 0.0;
        float2 wakeSum = 0.0;
        float shimSum = 0.0;
        [loop] for (int f = 0; f < 10; ++f)
        {
            float4 a = Finger[f];
            if (a.w < 0.5) break;
            float4 b = Finger[f + 1];
            float2 pa = to_world(a.xy);
            float2 pb = (b.w > 0.5) ? to_world(b.xy) : pa;
            float2 ab = pb - pa;
            float ab2 = dot(ab, ab);
            float segT = ab2 > 1e-6 ? saturate(dot(wPos - pa, ab) / ab2) : 0.0;
            float2 fd = wPos - (pa + ab * segT);
            float segAge = lerp(a.z, b.z, segT * b.w);
            float ageFade = ss_down(0.45, 1.45, segAge) * exp2(-segAge * 1.48) * Interactive;
            float fk = exp2(-dot(fd, fd) * 24.0) * ageFade;
            windBase += fd * fk * 0.14;
            if (waterMask > 0.04 && a.y > shore - 0.03)
            {
                float2 wfd = float2(fd.x, fd.y * 2.55);
                float fDist = sqrt(dot(wfd, wfd) + 0.0002);
                float env = exp2(-fDist * fDist * 48.0) * ageFade;
                float ring = sin(fDist * 46.0 - segAge * 6.0) * env;
                wakeSum += (wfd / fDist) * ring * 0.012;
                shimSum += saturate(ring) * 0.34;
                wAcc += env;
            }
            if (b.w < 0.5) break;
        }
        float norm = 1.0 / (1.0 + wAcc * 1.8);
        fingerWake += wakeSum * norm;
        fingerShimmer += shimSum * norm;
    }

    // Smooth C-infinity multi-ring capillary water clicks refracting the moon reflection!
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
            if (age > 2.5) continue;
            float2 c = to_world(ev.xy);
            float2 rel = wPos - c;
            float isWaterClick = smoothstep(shore - 0.04, shore + 0.02, ev.y);
            float env = min(1.35, Interactive) * smoothstep(0.0, 0.055, age) * ss_down(1.40, 2.5, age);
            if (isWaterClick > 0.05)
            {
                float2 wRel = float2(rel.x, rel.y * 2.55);
                float dist = sqrt(dot(wRel, wRel) + 0.00015);
                float wob = (noise2(wPos * 14.0 + float2(t * 0.3, -t * 0.2)) - 0.5) * 0.014;
                float rad = 0.02 + 0.34 * (1.0 - exp2(-age * 1.85));
                float dR = dist + wob - rad;
                float pkt = exp2(-dR * dR * 185.0) * exp2(-age * 1.32);
                float trail = exp2(-(dR + 0.055) * (dR + 0.055) * 130.0) * exp2(-age * 1.75) * 0.45;
                float crest = (sin(dR * 42.0) * pkt + sin(dR * 28.0 - 0.9) * trail) * env * isWaterClick;
                waterRip += (wRel / dist) * crest * 0.020;
                waterGlow += saturate(crest) * 0.46;
            }
            float rawDist = max(length(rel), 1e-4);
            float kickR = 0.04 + 0.34 * (1.0 - exp2(-age * 2.6));
            float wave = exp2(-pow((rawDist - kickR) * 20.0, 2.0)) * exp2(-age * 2.2);
            branchKick += (rel / rawDist) * wave * env * 0.012;
        }
    }

    float edgeLockX = smoothstep(0.0, 0.11, vUv.x) * smoothstep(1.0, 0.89, vUv.x);
    float edgeLockY = smoothstep(0.0, 0.08, vUv.y);
    float edgeLock = edgeLockX * edgeLockY;

    // Natural pendulum sway ONLY on loose outer blossom tips — trunks & borders stay 100% solid!
    float2 moonD = (vUv - moonUv) * float2(VirtualAspect, 1.0);
    float moonR = length(moonD);
    float avoidMoon = smoothstep(0.18, 0.30, moonR);
    float canopyZone = smoothstep(shore - 0.02, 0.14, vUv.y) * avoidMoon;
    float tipX = smoothstep(0.06, 0.24, vUv.x) * smoothstep(0.94, 0.76, vUv.x);
    float tips = tipX * smoothstep(0.02, 0.16, vUv.y);
    float gust = 0.72 + 0.28 * sin(t * 0.27) + 0.42 * energy.x;
    float swayX = sin(t * 0.44) * 0.0022 + sin(t * 0.19 + 1.2) * 0.0011;
    float swayY = cos(t * 0.37 + 0.6) * 0.0009;
    float2 branchShift = (float2(swayX, swayY) * gust + branchKick * 0.42 + windBase * 0.008)
                       * canopyZone * tips * edgeLock;

    // Live perspective lake waves + sparse subtle glints near moon reflection path.
    float2 waveUv = float2(wPos.x * 16.0, log(1.0 + waterY * 14.0) * 68.0 - t * 0.78);
    float w1 = noise2(waveUv) - 0.5;
    float w2 = noise2(waveUv * float2(2.8, 1.9) + float2(t * 0.36, -t * 1.45)) - 0.5;
    float swell = sin(waveUv.y * 0.75 + waveUv.x * 0.55 + w1 * 2.0 + t * 1.35) * (1.0 + 0.35 * energy.x);
    float waveComb = w1 * 0.55 + w2 * 0.35 + swell * 0.14;

    float2 bg1 = float2(wPos.x * 4.4, waterY * 14.0);
    float s1 = hash21(floor(bg1) + 7.1);
    float p1 = frac(t * 0.46 + s1);
    float d1 = length((frac(bg1) - 0.5) * float2(1.0, 2.1));
    float ring1 = exp2(-pow((d1 - p1 * 0.46) * 28.0, 2.0)) * (1.0 - p1) * smoothstep(0.72, 0.96, s1);
    float bubbles = ring1 * 0.55;

    float edgeSoftX = smoothstep(0.0, 0.06, vUv.x) * smoothstep(1.0, 0.94, vUv.x);
    float2 waterShift = (float2(waveComb * (0.0068 + waterY * 0.025) * edgeLockX, (w2 * 0.0040 + bubbles * 0.0055) * (0.45 + waterY * 2.5))
                        + (waterRip + fingerWake) * edgeSoftX) * waterMask;

    float2 uv = vUv - par * float2(0.011, 0.007) * edgeLock + branchShift + waterShift;
    float3 col = sak_sample_plate(uv);

    // Richer twilight mood so moon craters & pink blossoms pop like cinema photography!
    col = pow(max(col, 0.0), 1.14) * 0.94;

    // Drifting layered atmospheric clouds lit warmly behind the full moon & horizon!
    float skyMask = 1.0 - waterMask;
    if (skyMask > 0.01)
    {
        float2 cUv1 = float2(wPos.x * 1.45 - t * 0.016, vUv.y * 2.8 + 0.5);
        float2 cUv2 = float2(wPos.x * 2.65 - t * 0.028 + 4.3, vUv.y * 3.6 - 0.4);
        float cloud1 = smoothstep(0.40, 0.86, fbm3(cUv1));
        float cloud2 = smoothstep(0.46, 0.88, fbm3(cUv2));
        float cloudBand = smoothstep(0.08, 0.34, vUv.y) * smoothstep(shore + 0.01, shore - 0.14, vUv.y);
        float nearMoonLight = exp2(-moonR * moonR * 3.8);
        float3 cloudRim = lerp(float3(0.56, 0.32, 0.58), float3(1.00, 0.78, 0.78), nearMoonLight * (0.78 + 0.22 * energy.y));
        col += cloudRim * (cloud1 * 0.085 + cloud2 * 0.055) * cloudBand * skyMask * (1.0 + 0.35 * energy.x);
    }

    // Multi-scale cinematic Mie moon corona + dreamy 22-degree ice halo breathing with bass!
    float moonPulse = 1.0 + 0.05 * sin(t * 0.65) + 0.22 * energy.x + 0.14 * energy.w;
    float tightCorona = exp2(-moonR * moonR * 12.0) * 0.075;
    float wideScatter = exp2(-moonR * moonR * 2.4) * 0.042;
    float iceHalo = exp2(-pow((moonR - 0.255) * 24.0, 2.0)) * 0.016;
    col += (float3(1.00, 0.86, 0.80) * tightCorona
          + float3(0.92, 0.58, 0.74) * wideScatter
          + float3(1.00, 0.78, 0.88) * iceHalo) * moonPulse * (0.65 + 0.45 * Bloom) * (1.0 - waterMask * 0.85);

    // Subtle canopy blush responding softly to mid frequencies.
    col += float3(1.00, 0.48, 0.72) * canopyZone * energy.y * 0.035;

    // Delicate atmospheric mist hugging the horizon between lake & distant glowing sky.
    float shoreMist = exp2(-pow((vUv.y - shore) * 11.5, 2.0));
    float mistDrift = 0.5 + 0.5 * sin(wPos.x * 2.6 - t * 0.14);
    col = lerp(col, col + float3(0.96, 0.72, 0.82) * (0.10 + 0.04 * energy.y), shoreMist * (0.45 + 0.45 * mistDrift));

    if (waterMask > 0.01)
    {
        float reflAxis = exp2(-abs(vUv.x - moonUv.x) * 3.4);
        float glint = smoothstep(0.10, 0.44, waveComb + 0.22) * reflAxis;
        float bubbleHighlight = bubbles * (0.16 + 0.84 * reflAxis) * 0.45;
        float causticLine = sin(wPos.x * 38.0 + t * 1.1 + waveComb * 5.0) * 0.5 + 0.5;
        float nearShore = exp2(-waterY * 18.0);
        // Moonlit water shimmer reacts cleanly to clicks, cursor lake wake, AND music treble!
        float3 waterTint = lerp(float3(1.00, 0.76, 0.86), float3(1.00, 0.94, 0.88), reflAxis);
        col += waterTint * (glint * (0.36 + 0.55 * energy.z + 0.30 * energy.w) + bubbleHighlight
             + (waterGlow * 1.15 + fingerShimmer * 1.05) * (0.55 + 0.75 * reflAxis))
             * waterMask * (0.80 + 0.35 * Bloom);
        col += float3(0.98, 0.76, 0.86) * causticLine * nearShore * reflAxis * (0.08 + 0.06 * energy.y) * waterMask;

        col = sak_water_petals(col, wPos, waterShift, t, shore, vUv.y, 6.2, 3.3, 0.66, 0.20, 0.36, moonWorld, energy.z);
        col = sak_water_petals(col, wPos, waterShift, t, shore, vUv.y, 4.1, 17.9, 0.74, 0.26, 0.44, moonWorld, energy.z);
    }

    // Deeper velvet bottom edge so frosted dock & white icons read cleanly over pink reflections.
    col *= 1.0 - 0.12 * ss_down(0.0, 0.18, vUv.y);
    col *= 1.0 - 0.34 * smoothstep(0.70, 1.0, vUv.y);

    // 4 depth layers of falling real atlas petals & blossoms kept clear of moon center.
    float2 petalWind = windBase * 0.60;
    col = sak_air_petal_layer(col, wPos, t, 11.5, 0.50, 3.1,  0.74, 0.24, 0.36, 0.025, 0.58, false, petalWind * 0.38, moonWorld, energy.z);
    col = sak_air_petal_layer(col, wPos, t, 7.6,  0.76, 11.7, 0.76, 0.26, 0.40, 0.008, 0.84, false, petalWind * 0.68, moonWorld, energy.z);
    col = sak_air_petal_layer(col, wPos, t, 4.8,  1.05, 31.8, 0.80, 0.27, 0.42, 0.000, 0.94, true,  petalWind * 1.00, moonWorld, energy.z + energy.w);
    float notMoonCenter = smoothstep(0.18, 0.42, moonR);
    col = lerp(col, sak_air_petal_layer(col, wPos, t, 2.5, 1.42, 51.3, 0.89, 0.32, 0.48, 0.048, 0.62, true, petalWind * 1.38, moonWorld, energy.z), notMoonCenter);

    [branch] if (anyRipple)
    {
        col = sak_click_fx(col, wPos, shore, moonWorld, airGlow);
    }
    col += float3(1.00, 0.76, 0.84) * (airGlow * 0.20 + cursorField * 0.022 * (0.3 + speed));
    col += float3(1.00, 0.82, 0.88) * (selMask * 0.08 + selBorder * 0.34);
    return col;
}
