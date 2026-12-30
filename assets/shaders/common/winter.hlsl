// ---------- MODE 5: WINTER MIST (NORDIC FROSTED FOREST + FLOWING FOG & NATURAL SNOW) ----------
// Samples the native 1920x1080 frosted spruce forest plate (register t2), adds subtle
// overcast Nordic grading, drifting volumetric FBM mist parted by the cursor, and
// 4 seamless, non-clipping depth layers of natural calm-air snowfall:
//   1) Distant fine powder dust (crisp 1-2 px specks behind the mist)
//   2) Far-mid snow flecks (2-4 px irregular organic tufts)
//   3) Mid-near tumbling flakes (3-6 px whole flakes, 3x3 seamless gather)
//   4) Ultra-sparse soft foreground bokeh puffs (out-of-focus camera depth)
// Cursor turbulence warps the continuous sample space gently BEFORE the cell lookup,
// so flakes gracefully part and swirl while remaining 100% whole and unbroken.

float3 win_sample_plate(float2 uv)
{
    float2 sUv = 0.020 + 0.960 * saturate(uv);
    float crop = min(1.0, 1.77778 / max(VirtualAspect, 0.5));
    sUv.y = 0.50 + (sUv.y - 0.50) * crop;
    return WinterBackdrop.SampleLevel(LinearClamp, sUv, 0).rgb;
}

// Irregular organic snow tuft mask: crisp feathered powder core with subtle natural edges
// (never a hard Gaussian polka dot and never a cartoony asterisk).
float win_tuft_mask(float2 q, float size, float softEdge, float seedA, float seedB, float spin)
{
    float cs = cos(spin), sn = sin(spin);
    float2 rq = float2(q.x * cs - q.y * sn, q.x * sn + q.y * cs);
    // Slight natural tumble aspect (stays tuft-shaped, never rain-streaked).
    float2 eq = float2(rq.x * 1.12, rq.y * 0.94);
    float r = length(eq);
    float maxR = size * (1.35 + softEdge * 2.2);
    if (r > maxR) return 0.0;
    float a = atan2(eq.y, eq.x);
    float shape = 1.0 + 0.09 * sin(a * 3.0 + seedA * 6.28318)
                      + 0.06 * cos(a * 5.0 - seedB * 6.28318);
    float nr = r / max(size * shape, 1e-5);
    float edge = 1.0 - smoothstep(max(0.18, 0.72 - softEdge), 1.18 + softEdge * 1.6, nr);
    float core = exp2(-nr * nr * lerp(1.9, 0.9, saturate(softEdge)));
    return saturate(edge * (0.58 + 0.42 * core));
}

// Crisp single-cell powder layer for distant 1-2 px specks. Centers stay strictly inside
// [-0.36, 0.36] so tiny flakes can never clip at cell boundaries.
float3 win_powder_layer(float2 wPos, float t, float scale, float fallSpd, float windSpd,
                        float seed, float thresh, float minSz, float maxSz, float alphaMul,
                        float bgLum, float treble)
{
    float2 p = wPos - float2(windSpd, fallSpd) * t;
    float2 sp = p * scale;
    float2 id = floor(sp);
    float2 gv = frac(sp) - 0.5;
    float rnd = hash21(id + seed);
    if (rnd < thresh - saturate(Detail - 0.85) * 0.08) return 0.0;

    float r2 = hash21(id + seed + 13.7);
    float r3 = hash21(id + seed + 37.9);
    float r4 = hash21(id + seed + 71.3);
    float sway = sin(t * (0.65 + r2 * 0.75) + r3 * 6.28318) * 0.10;
    float bob  = cos(t * (0.48 + r3 * 0.52) + r4 * 6.28318) * 0.05;
    float2 off = float2((r2 - 0.5) * 0.42 + sway, (r3 - 0.5) * 0.44 + bob);
    float2 q = gv - off;
    float sz = lerp(minSz, maxSz, r4);
    float d2 = dot(q, q);
    if (d2 > sz * sz * 5.0) return 0.0;
    float nr = sqrt(d2) / max(sz, 1e-5);
    float m = 1.0 - smoothstep(0.28, 1.45, nr);
    if (m < 0.004) return 0.0;

    // Real snow reads clearly against dark pines and blends softly into bright overcast fog.
    float contrastGain = lerp(1.18, 0.46, smoothstep(0.30, 0.72, bgLum));
    float twinkle = 0.84 + 0.16 * sin(t * (1.8 + r3 * 2.1) + r4 * 25.0);
    float3 col = lerp(float3(0.76, 0.82, 0.88), float3(0.95, 0.97, 1.00), r2);
    return col * m * alphaMul * contrastGain * twinkle * (1.0 + treble * 0.20);
}

// Seamless 3x3 neighbor-gathered snow layer: flakes glide across cell boundaries completely
// whole and unbroken, even during gentle cursor wind swirls.
float3 win_flake_layer(float2 wPos, float t, float scale, float fallSpd, float windSpd,
                       float seed, float thresh, float minSz, float maxSz, float softEdge,
                       float alphaMul, float bgLum, float cursorField, float treble,
                       bool bokehMode)
{
    float2 p = wPos - float2(windSpd, fallSpd) * t;
    float2 sp = p * scale;
    float2 baseId = floor(sp);
    float2 f = frac(sp) - 0.5;
    float effThresh = thresh - saturate(Detail - 0.85) * 0.06;
    float contrastGain = lerp(1.22, bokehMode ? 0.34 : 0.48, smoothstep(0.28, 0.74, bgLum));
    float3 acc = 0.0;

    [unroll] for (int oy = -1; oy <= 1; ++oy)
    {
        [unroll] for (int ox = -1; ox <= 1; ++ox)
        {
            float2 offs = float2((float)ox, (float)oy);
            float2 id = baseId + offs;
            float rnd = hash21(id + seed);
            if (rnd < effThresh) continue;

            float r2 = hash21(id + seed + 17.3);
            float r3 = hash21(id + seed + 41.9);
            float r4 = hash21(id + seed + 83.1);
            // Independent calm-air sinusoidal flutter per flake.
            float swayFreq = bokehMode ? 0.34 : (0.55 + r2 * 0.65);
            float swayAmp  = bokehMode ? 0.14 : (0.14 + r4 * 0.12);
            float sway = sin(t * swayFreq + r3 * 6.28318) * swayAmp
                       + sin(t * (swayFreq * 1.9) + r2 * 11.0) * (swayAmp * 0.25);
            float bob  = cos(t * (0.42 + r3 * 0.48) + r4 * 6.28318) * 0.06;
            float2 center = offs + float2((r2 - 0.5) * 0.68 + sway, (r3 - 0.5) * 0.68 + bob);
            float2 q = f - center;
            float sz = lerp(minSz, maxSz, r4 * r4);
            float maxR = bokehMode ? sz * 2.1 : sz * (1.35 + softEdge * 2.2);
            float d2 = dot(q, q);
            if (d2 > maxR * maxR) continue;

            float m;
            if (bokehMode)
            {
                // Dreamy lens out-of-focus disc: smooth soft falloff, very faint, zero hard ring.
                float nr = sqrt(d2) / max(sz, 1e-5);
                m = exp2(-nr * nr * 1.55) * (1.0 - smoothstep(1.05, 1.95, nr));
            }
            else
            {
                float spin = t * (0.35 + r2 * 0.65) * (r3 > 0.5 ? 1.0 : -1.0) + rnd * 6.28318;
                m = win_tuft_mask(q, sz, softEdge, r2, r3, spin);
            }
            if (m < 0.004) continue;

            float depthShade = lerp(0.72, 1.0, r4);
            float twinkle = bokehMode ? 1.0 : (0.86 + 0.14 * sin(t * (2.0 + r3 * 2.2) + r4 * 21.0));
            float3 col = lerp(float3(0.78, 0.85, 0.91), float3(0.96, 0.98, 1.00), r2 * 0.6 + cursorField * 0.25);
            acc += col * m * alphaMul * depthShade * contrastGain * twinkle * (1.0 + treble * 0.18);
        }
    }
    return acc;
}

// Click-triggered gentle winter puff + tiny frost glints parting the mist.
float3 win_click_gust(float2 wPos, float px, out float mistPart, out float2 airShift, out float ringGlow)
{
    float3 sum = 0.0;
    mistPart = 0.0;
    airShift = 0.0;
    ringGlow = 0.0;
    if (Interactive < 0.005 || (Ripples[0].w + Ripples[1].w + Ripples[2].w + Ripples[3].w) < 0.5) return 0.0;
    [unroll] for (int i = 0; i < 4; ++i)
    {
        float4 ev = Ripples[i];
        [branch] if (ev.w < 0.5) continue;
        float age = max(0.0, ev.z);
        if (age > 2.35) continue;
        float2 c = to_world(ev.xy);
        float2 rel = wPos - c;
        float dist = max(length(rel), 1e-4);
        float env = min(1.3, Interactive) * smoothstep(0.0, 0.05, age) * ss_down(1.15, 2.35, age);

        float ringR = 0.05 + 0.34 * (1.0 - exp2(-age * 2.2));
        float wave = exp2(-abs(dist - ringR) * 24.0) * exp2(-age * 1.9);
        mistPart += (exp2(-dist * 10.0) * exp2(-age * 1.5) * 0.72 + wave * 0.35) * env;
        airShift += (rel / dist) * wave * env * 0.022;
        ringGlow += wave * 0.12 * env;

        if (dist > 0.50) continue;
        [unroll] for (int k = 0; k < 10; ++k)
        {
            float fk = (float)k;
            float seed = ev.x * 19.3 + ev.y * 11.7 + fk * 2.3999632;
            float rnd = hash21(float2(fk, seed));
            float ang = fk * 0.6283185 + (rnd - 0.5) * 0.35;
            float spd = 0.12 + 0.20 * rnd;
            float2 vel = float2(cos(ang), sin(ang) - 0.08) * spd;
            float2 pos = vel * (1.0 - exp2(-age * 2.5)) * 0.44 + float2(0.0, age * age * 0.038);
            float2 q = rel - pos;
            float d2 = dot(q, q);
            if (d2 > 0.0018) continue;
            float twinkle = 0.65 + 0.35 * sin(age * 12.0 + fk * 3.1);
            float core = exp2(-d2 / max(0.0000040, px * px * 3.2));
            float halo = exp2(-d2 * 3600.0);
            float3 scol = lerp(float3(0.80, 0.90, 1.00), float3(1.00, 1.00, 1.00), rnd);
            sum += scol * (core * 0.95 + halo * 0.18) * twinkle * env * (0.85 + 0.30 * Bloom);
        }
    }
    return sum;
}

float3 scene_winter_glow(float2 vUv, float2 wPos, float t, float audio,
                         float2 ripDisp, float ripGlow, float selMask, float selBorder)
{
    float px = MonitorRect.w / max(SurfaceSize.y, 1.0);
    float4 energy = saturate(Sound);
    float detail = saturate(Detail * 1.0);
    float2 par = (CursorUv - 0.5) * Interactive;
    float2 cursorWorld = to_world(CursorUv);

    // Gentle bounded cursor air deflection: smooth continuous warp so flakes never break or snap.
    float2 delta = wPos - cursorWorld;
    float2 cVel = CursorVel * float2(VirtualAspect, 1.0);
    float v2 = dot(cVel, cVel);
    float speed = sqrt(v2 / (0.16 + v2));
    cVel *= rsqrt(1.0 + v2 * 2.0);
    float cursorField = exp2(-dot(delta, delta) * 10.5) * Interactive;
    float2 swirl = float2(-delta.y, delta.x) * (0.045 * speed + 0.015);
    float2 rawBreeze = (delta * 0.055 - cVel * 0.042 + swirl) * cursorField;
    float breezeLen = length(rawBreeze);
    float2 breeze = rawBreeze * (min(breezeLen, 0.045) / max(breezeLen, 1e-5));

    float mistPart;
    float2 clickAir;
    float ringGlow;
    float3 burst = win_click_gust(wPos, px, mistPart, clickAir, ringGlow);

    // Anchor sway cleanly at all edges so pine forest borders never stretch or smear.
    float edgeLock = smoothstep(0.0, 0.10, vUv.x) * smoothstep(1.0, 0.90, vUv.x) * smoothstep(0.0, 0.07, vUv.y);
    float upperMask = smoothstep(0.68, 0.12, vUv.y);
    float treeSway = (sin(t * 0.75 + vUv.x * 5.2) * 0.0028 + sin(t * 1.6 + vUv.x * 9.0) * 0.0010)
                   * upperMask * (0.75 + 0.45 * energy.x) * edgeLock;
    float2 uv = vUv - par * float2(0.012, 0.007) * edgeLock + float2(treeSway, 0.0) + clickAir * 0.45 * edgeLock;
    float3 col = win_sample_plate(uv);

    // Preserve the rich native contrast & crisp frost texture of the user's HD forest plate.
    float lum = dot(col, float3(0.2126, 0.7152, 0.0722));
    float3 deepShadow = float3(0.042, 0.080, 0.106);
    float3 midSlate   = float3(0.25,  0.33,  0.38);
    float3 mistLight  = float3(0.70,  0.76,  0.80);
    float3 graded = lerp(deepShadow, midSlate, smoothstep(0.06, 0.42, lum));
    graded = lerp(graded, mistLight, smoothstep(0.42, 0.88, lum));
    col = lerp(col * float3(0.93, 0.97, 1.01), graded, 0.22);

    // Subtle upper atmospheric glow pool filtering through the fog.
    float2 lightPool = (vUv - float2(0.46 + 0.05 * sin(t * 0.18), 0.12)) * float2(0.95, 1.45);
    float pool = exp2(-dot(lightPool, lightPool) * 2.2) * (0.16 + 0.08 * Bloom + 0.06 * energy.x);
    col += float3(0.66, 0.75, 0.80) * pool;

    // 2 layers of slowly billowing volumetric FBM mist drifting through the spruce forest.
    float fingerClear = 0.0;
    float2 fingerDust = 0.0;
    [branch] if (Interactive > 0.005 && Finger[0].w > 0.5)
    {
        [loop] for (int f = 0; f < 6; ++f)
        {
            float4 fp = Finger[f];
            if (fp.w < 0.5) break;
            float2 fd = wPos - to_world(fp.xy);
            float ageFade = ss_down(0.25, 1.35, fp.z) * exp2(-fp.z * 2.0) * Interactive;
            fingerClear += exp2(-dot(fd, fd) * 22.0) * ageFade * 0.65;
            fingerDust += float2(exp2(-dot(fd, fd) * 260.0), exp2(-dot(fd, fd) * 1600.0)) * ageFade;
        }
    }
    float clearFactor = 1.0 - saturate(cursorField * 0.46 + fingerClear + mistPart);

    float2 fogUv1 = float2(wPos.x * 1.15 - t * 0.018, vUv.y * 2.4 + 0.3);
    float2 fogUv2 = float2(wPos.x * 1.95 - t * 0.030 + 4.1, vUv.y * 3.1 - 0.8);
    float f1 = fbm5(fogUv1);
    float f2 = fbm3(fogUv2);
    float mistBandUpper = smoothstep(0.68, 0.10, vUv.y);
    float mistBandMid   = exp2(-pow((vUv.y - 0.48) * 3.4, 2.0));
    float mistDensity = (smoothstep(0.32, 0.82, f1) * mistBandUpper * 0.20
                       + smoothstep(0.38, 0.86, f2) * mistBandMid * 0.14) * clearFactor;
    float3 fogCol = lerp(float3(0.36, 0.45, 0.50), float3(0.74, 0.80, 0.84), mistBandUpper);
    col = lerp(col, fogCol, saturate(mistDensity));

    // Gentle dark-slate bottom & side depth so frosted dock & white icons pop cleanly.
    col = pow(max(col, 0.0), 1.04);
    col *= 1.0 - 0.26 * smoothstep(0.65, 1.0, vUv.y);
    col *= 1.0 - 0.12 * smoothstep(0.55, 1.20, length((vUv - 0.5) * float2(1.1, 1.0)));

    float bgLum = dot(col, float3(0.2126, 0.7152, 0.0722));

    // Subtle frost diamond glints on lower pine needles (treble reactive).
    float frostZone = smoothstep(0.55, 0.90, vUv.y) * smoothstep(0.24, 0.56, lum);
    if (frostZone > 0.02)
    {
        float2 gg = wPos * 120.0;
        float grnd = hash21(floor(gg) + 12.7);
        if (grnd > 0.950 - detail * 0.018)
        {
            float2 gq = frac(gg) - 0.5;
            float spk = pow(saturate(sin(t * 2.3 + grnd * 80.0 + (CursorUv.x + CursorUv.y) * 14.0)), 6.0)
                      * exp2(-dot(gq, gq) * 34.0);
            col += float3(0.84, 0.94, 1.00) * spk * frostZone * (0.55 + 0.85 * energy.z + cursorField * 0.9) * ss_down(0.003, 0.011, px);
        }
    }

    // 4 seamless depth layers of realistic calm-air winter snowfall:
    // 1) Dense distant powder dust (tiny crisp 1-2 px specks behind the mist).
    float2 farPos = wPos - breeze * 0.30 - clickAir * 0.35;
    col += win_powder_layer(farPos, t, 52.0, 0.036, 0.006, 2.3,  0.62, 0.038, 0.082, 0.32, bgLum, energy.z);
    // 2) Secondary mid-distant fine snow specks (slightly closer & brighter).
    float2 midFarPos = wPos - breeze * 0.55 - clickAir * 0.60;
    col += win_powder_layer(midFarPos, t, 34.0, 0.056, 0.009, 11.7, 0.68, 0.032, 0.072, 0.46, bgLum, energy.z);
    // 3) Seamless 3x3 organic mid-near snow tufts (2-4 px whole flakes, never clipped!).
    float2 nearPos = wPos - breeze * 0.90 - clickAir * 0.95;
    col += win_flake_layer(nearPos, t, 18.0, 0.084, 0.012, 27.4, 0.74, 0.022, 0.048, 0.32, 0.64, bgLum, cursorField, energy.z + energy.w, false);
    // 4) Ultra-sparse soft foreground camera bokeh (only 1-3 faint defocused snow puffs!).
    float2 fgPos = wPos - breeze * 1.25 - clickAir * 1.25;
    col += win_flake_layer(fgPos, t, 4.6, 0.125, 0.018, 53.9, 0.935, 0.024, 0.048, 0.68, 0.24, bgLum, cursorField, energy.z, true);

    // Subtle icy shimmer left by finger/cursor trail + click gust bursts.
    col += float3(0.82, 0.92, 1.00) * (fingerDust.x * 0.05 + fingerDust.y * 0.24);
    col += burst;
    col += float3(0.76, 0.90, 1.00) * (ringGlow + selMask * 0.07 + selBorder * 0.28);
    return col;
}
