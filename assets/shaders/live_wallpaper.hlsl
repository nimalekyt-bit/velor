#include "common/color_space.hlsl"

cbuffer LiveWallpaperParams : register(b0)
{
    float2 SurfaceSize;
    float2 CursorUv;      // Continuous virtual-desktop UV [0..1] across ALL monitors
    float2 CursorVel;     // Smoothed virtual-desktop UV velocity
    float DragActive;     // 0..1 smooth selection fade
    float VirtualAspect;  // Total virtual width / height (e.g. 3.556 for dual 1080p)
    float4 MonitorRect;   // (u0, v0, u_span, v_span) slice of the virtual canvas
    float4 DragRect;      // (min_u, min_v, max_u, max_v) in virtual UV
    float4 Ripples[4];    // (u, v, age_sec, active)
    float4 PrimaryColor;
    float4 AccentColor;
    float4 BaseColor;
    float TimeSec;
    float AudioLevel;
    float Mode;           // 0: LiquidMesh, 1: AuroraWave, 2: GlassRain, 3: StarParallax
    float Speed;
};

struct PSIn
{
    float4 pos : SV_POSITION;
    float2 uv  : TEXCOORD0;
};

float hash21(float2 p)
{
    p = frac(p * float2(127.1, 311.7));
    p += dot(p, p + 34.23);
    return frac(p.x * p.y);
}

float ss_down(float lo, float hi, float x)
{
    return 1.0 - smoothstep(lo, hi, x);
}

float noise2(float2 p)
{
    float2 i = floor(p);
    float2 f = frac(p);
    f = f * f * (3.0 - 2.0 * f);
    return lerp(
        lerp(hash21(i), hash21(i + float2(1.0, 0.0)), f.x),
        lerp(hash21(i + float2(0.0, 1.0)), hash21(i + float2(1.0, 1.0)), f.x),
        f.y
    );
}

float fbm5(float2 p)
{
    float v = 0.0;
    float a = 0.52;
    float2x2 rot = float2x2(0.80, -0.60, 0.60, 0.80);
    for (int k = 0; k < 5; ++k)
    {
        v += a * noise2(p);
        p = mul(rot, p) * 2.03 + float2(1.7, 9.2);
        a *= 0.48;
    }
    return v;
}

float2 to_world(float2 uv)
{
    return (uv - 0.5) * float2(VirtualAspect, 1.0);
}

// Smooth signed distance to the active desktop drag-selection box (in virtual UV).
float drag_box_mask(float2 vUv, out float borderGlow)
{
    borderGlow = 0.0;
    if (DragActive < 0.005)
    {
        return 0.0;
    }
    float2 ctr = (DragRect.xy + DragRect.zw) * 0.5;
    float2 halfS = max((DragRect.zw - DragRect.xy) * 0.5, float2(0.001, 0.001));
    float2 d = abs(vUv - ctr) - halfS;
    float2 dWorld = d * float2(VirtualAspect, 1.0);
    float sd = length(max(dWorld, 0.0)) + min(max(dWorld.x, dWorld.y), 0.0);
    float inside = ss_down(-0.003, 0.008, sd) * DragActive;
    borderGlow = exp(-abs(sd) * 92.0) * DragActive * 0.65;
    return inside;
}

// Accumulates expanding physical click ripples in virtual space (seamless across monitors!).
void eval_ripples(float2 vUv, float speedMul, out float2 disp, out float ringGlow)
{
    disp = float2(0.0, 0.0);
    ringGlow = 0.0;
    for (int i = 0; i < 4; ++i)
    {
        if (Ripples[i].w < 0.5)
        {
            continue;
        }
        float age = Ripples[i].z;
        float2 delta = (vUv - Ripples[i].xy) * float2(VirtualAspect, 1.0);
        float dist = max(length(delta), 1e-4);
        float r = age * (0.42 * speedMul);
        float fade = exp(-age * 1.45) * smoothstep(0.0, 0.05, age);
        float wave = sin((dist - r) * 34.0) * exp(-pow((dist - r) * 7.5, 2.0)) * fade;
        float halo = exp(-pow((dist - r) * 9.5, 2.0)) * fade;
        disp += (delta / dist) * wave * 0.042;
        ringGlow += halo;
    }
}

float3 star_layer(float2 wPos, float scale, float t, float seed, float boost)
{
    float2 st = wPos * scale;
    float2 id = floor(st);
    float2 gv = frac(st) - 0.5;
    float r = hash21(id + seed);
    float r2 = hash21(id * 1.37 + seed + 19.3);
    float2 off = (float2(r, r2) - 0.5) * 0.72;
    float d = length(gv - off);
    float exists = smoothstep(0.915, 0.925, r);
    float tw = 0.70 + 0.30 * sin(t * (1.2 + r2 * 2.8) + r * 62.8);
    float core = exp(-d * d * 240.0);
    float halo = exp(-d * 18.0) * smoothstep(0.972, 0.995, r) * 0.55;
    float3 tempCol = lerp(float3(0.76, 0.86, 1.0), float3(1.0, 0.93, 0.82), r2);
    return tempCol * ((core * 1.15 + halo * (1.0 + boost)) * exists * tw * (1.0 + boost * 0.85));
}

float3 scene_liquid_mesh(float2 vUv, float2 wPos, float t, float audio, float2 ripDisp, float ripGlow, float selMask, float selBorder)
{
    float2 cDelta = (vUv - CursorUv) * float2(VirtualAspect, 1.0);
    float cDist = length(cDelta);
    float speed = length(CursorVel);
    // Strong organic cursor swirl + velocity-driven fluid wake across both monitors!
    float cInfluence = exp(-cDist * cDist * 4.5);
    float2 velPush = -CursorVel * float2(VirtualAspect, 1.0) * cInfluence * 0.24;
    float2 swirl = float2(-cDelta.y, cDelta.x) * cInfluence * (0.14 + min(speed, 1.8) * 0.22);
    float2 pull = normalize(cDelta + 1e-4) * sin(cDist * 16.0 - t * 3.6) * exp(-cDist * 3.0) * 0.045;

    float2 wp = wPos * 0.95 + velPush + swirl + pull + ripDisp * 2.6;
    float2 q = float2(fbm5(wp + float2(0.0, t * 0.14)), fbm5(wp + float2(5.2, 1.3 - t * 0.12)));
    float2 r = float2(
        fbm5(wp + 2.4 * q + float2(1.7, 9.2) + t * 0.09),
        fbm5(wp + 2.4 * q + float2(8.3, 2.8) - t * 0.08)
    );
    float f = saturate(fbm5(wp + 2.2 * r));

    float3 deep = BaseColor.rgb * 0.34 + float3(0.02, 0.04, 0.12);
    float3 mid = lerp(PrimaryColor.rgb * 0.90, float3(0.08, 0.40, 0.90), 0.42);
    float3 hi = lerp(AccentColor.rgb * 0.98, float3(0.76, 0.36, 0.95), 0.38);
    float3 crest = float3(0.88, 0.96, 1.0);

    float3 col = lerp(deep, mid, smoothstep(0.12, 0.62, f));
    col = lerp(col, hi, smoothstep(0.38, 0.86, q.x * 0.65 + r.y * 0.55) * (0.76 + audio * 0.25));

    float ridge = pow(saturate(1.0 - abs(f - 0.54) * 4.5), 2.8);
    col += crest * (ridge * (0.28 + audio * 0.34));
    float ridge2 = pow(saturate(1.0 - abs(r.x - 0.48) * 5.2), 3.0);
    col += lerp(PrimaryColor.rgb, crest, 0.55) * (ridge2 * 0.22);

    // Interactive cursor aura + wake glow + click shockwave + drag-selection highlight!
    float cGlow = exp(-cDist * cDist * 8.0) * (0.26 + min(speed, 1.5) * 0.24 + audio * 0.18);
    col += lerp(AccentColor.rgb, float3(0.95, 0.99, 1.0), 0.48) * cGlow;
    col += lerp(float3(0.65, 0.92, 1.0), AccentColor.rgb, 0.35) * (ripGlow * 0.65);
    col += lerp(PrimaryColor.rgb, float3(1.0, 1.0, 1.0), 0.40) * (selMask * 0.16 + selBorder * 0.46);
    return col;
}

float3 scene_aurora_wave(float2 vUv, float2 wPos, float t, float audio, float2 ripDisp, float ripGlow, float selMask, float selBorder)
{
    float2 cDelta = (vUv - CursorUv) * float2(VirtualAspect, 1.0);
    float cDist = length(cDelta);
    float2 par = (CursorUv - 0.5) * float2(0.16, 0.06);

    // Sleek pure Arctic twilight sky (NO goofy cartoon mountains!).
    float3 skyTop = float3(0.008, 0.014, 0.042);
    float3 skyMid = float3(0.012, 0.042, 0.092);
    float3 skyLow = float3(0.018, 0.088, 0.118);
    float3 col = lerp(skyTop, skyMid, smoothstep(0.0, 0.52, vUv.y));
    col = lerp(col, skyLow, smoothstep(0.45, 1.0, vUv.y));

    // Distant delicate stars across the whole panoramic sky.
    col += star_layer(wPos - par * 0.18, 36.0, t, 3.1, ripGlow * 0.5) * ss_down(0.0, 0.92, vUv.y) * 0.85;
    col += star_layer(wPos - par * 0.10, 68.0, t, 17.7, ripGlow * 0.4) * ss_down(0.0, 0.85, vUv.y) * 0.48;

    // 4 soaring panoramic aurora silk curtains spanning seamlessly across BOTH monitors!
    float cPull = exp(-cDist * cDist * 3.8);
    float3 aurora = float3(0.0, 0.0, 0.0);
    for (int k = 0; k < 4; ++k)
    {
        float fk = (float)k;
        float x = wPos.x - par.x * (0.35 + fk * 0.18) + ripDisp.x * 1.4;
        float drift = t * (0.045 + fk * 0.012);
        float bend = fbm5(float2(x * 0.48 + drift, fk * 4.3 + drift * 0.15));
        float arch = sin(x * (0.55 + fk * 0.14) + drift * 1.1 + fk * 1.8) * 0.10;
        // Cursor gently pushes & brightens the aurora veil overhead.
        float cBend = -cDelta.y * cPull * 0.09;
        float baseY = 0.40 + fk * 0.105 + arch + (bend - 0.5) * 0.24 + cBend;
        float h = baseY - vUv.y;
        float lowerEdge = smoothstep(-0.065, 0.055, h);
        float upward = exp(-max(h, 0.0) * (2.5 + fk * 0.35));
        float rayWarp = fbm5(float2(x * 2.4 + bend * 2.2 - drift * 0.6, vUv.y * 0.65 + fk * 3.1));
        float fineRay = pow(smoothstep(0.18, 0.88, fbm5(float2(x * 5.8 + rayWarp * 2.0 - drift * 0.8, vUv.y * 0.30 + fk))), 1.3);
        float curtain = lowerEdge * upward * (0.30 + 0.92 * fineRay);

        float3 cLow = lerp(float3(0.08, 1.00, 0.62), float3(0.10, 0.86, 1.00), saturate(fk * 0.28 + 0.22 * sin(x * 0.8)));
        float3 cMid = lerp(float3(0.10, 0.62, 0.98), float3(0.48, 0.34, 1.00), saturate(fk * 0.24 + 0.25));
        float3 cTop = lerp(float3(0.56, 0.20, 0.96), float3(0.96, 0.28, 0.72), saturate(0.20 + fk * 0.20));
        float3 rCol = lerp(cLow, lerp(cMid, cTop, smoothstep(0.16, 0.44, max(h, 0.0))), smoothstep(0.02, 0.22, max(h, 0.0)));
        aurora += rCol * (curtain * (0.44 + cPull * 0.36 + audio * 0.30) * (1.0 - fk * 0.12));
    }
    col += aurora;

    // Subtle soft atmospheric horizon shimmer glow (no weird flat cut or cartoon peaks!).
    float lowShimmer = fbm5(float2(wPos.x * 1.4 - t * 0.08, vUv.y * 3.2)) * exp(-pow((vUv.y - 0.92) * 3.4, 2.0));
    col += lerp(float3(0.06, 0.56, 0.62), float3(0.24, 0.28, 0.68), vUv.x) * (lowShimmer * 0.28);

    // Interactive click flare & selection aurora shimmer.
    col += lerp(float3(0.16, 1.00, 0.74), float3(0.72, 0.46, 1.00), 0.38) * (ripGlow * 0.55);
    col += float3(0.20, 0.96, 0.78) * (selMask * 0.14 + selBorder * 0.40);
    return col;
}

float3 evening_bokeh_bg(float2 vUv, float2 wPos, float t, float audio)
{
    // Moody, cozy rainy-evening atmospheric bokeh wash (rich velvet depth, never flat black).
    float3 top = float3(0.022, 0.036, 0.082);
    float3 mid = float3(0.048, 0.044, 0.092);
    float3 low = float3(0.118, 0.062, 0.088);
    float3 col = lerp(top, mid, smoothstep(0.0, 0.55, vUv.y));
    col = lerp(col, low, smoothstep(0.50, 1.0, vUv.y));

    for (int i = 0; i < 18; ++i)
    {
        float fi = (float)i;
        float r1 = hash21(float2(fi * 3.7, 1.9));
        float r2 = hash21(float2(fi * 6.3, 8.1));
        float r3 = hash21(float2(fi * 2.9, 13.7));
        float2 center = float2((r1 - 0.5) * VirtualAspect * 0.96, 0.02 + (r2 - 0.5) * 0.78);
        center.x += sin(t * 0.08 + fi * 1.3) * 0.06;
        float rad = 0.16 + r3 * 0.28;
        float d = length(wPos - center) / rad;
        float soft = exp(-d * d * 2.0) * 0.85 + ss_down(0.45, 1.0, d) * 0.15;
        float3 lCol = r3 < 0.40
            ? lerp(float3(1.00, 0.62, 0.24), float3(1.00, 0.82, 0.44), r1)
            : (r3 < 0.72 ? lerp(float3(0.18, 0.72, 1.00), float3(0.20, 0.92, 0.86), r2) : float3(0.95, 0.36, 0.66));
        col += lCol * (soft * (0.20 + 0.14 * r2 + audio * 0.06));
    }
    return col;
}

float2 calm_rain_drops(float2 wPos, float cols, float rows, float t, float seed, float2 cWorld, out float dropMask, out float trailMask)
{
    float2 st = float2(wPos.x + VirtualAspect * 0.5, wPos.y + 0.5) * float2(cols / VirtualAspect, rows);
    float colId = floor(st.x);
    // Calm, gentle drizzle pace (3x slower than before, varied per column!).
    float speed = 0.055 + hash21(float2(colId, seed)) * 0.095;
    st.y -= t * speed;
    float2 id = floor(st);
    float n = hash21(id + seed * 19.3);
    float n2 = hash21(id * 2.7 + seed * 7.9);
    // Sparse, calm, breathable spacing (~30% cells have a droplet!).
    float active = step(0.68, n);
    float2 gv = frac(st) - 0.5;
    float cellW = VirtualAspect / cols;
    float cellH = 1.0 / rows;
    float xSway = sin(st.y * 1.6 + n * 14.0) * 0.045;
    float yShift = t * speed * cellH;
    float2 dropUv = (id + 0.5 + float2((n2 - 0.5) * 0.26 + xSway, (hash21(id * 3.1 + seed) - 0.5) * 0.08)) * float2(cellW, cellH) - float2(VirtualAspect * 0.5, 0.5 - yShift);

    // Clamp push displacement strictly inside cell bounds so NO drop ever clips flat!
    float2 toDrop = dropUv - cWorld;
    float cd = length(toDrop);
    float2 rawPush = (cd < 0.28 && cd > 1e-4) ? (toDrop / cd) * ((0.28 - cd) * 0.26) : float2(0.0, 0.0);
    float2 push = clamp(rawPush, float2(-cellW * 0.14, -cellH * 0.08), float2(cellW * 0.14, cellH * 0.08));

    float2 lp = (wPos - (dropUv + push));
    float wBase = 0.020 + 0.011 * n2;
    float hStretch = lp.y < 0.0 ? 0.82 : 1.12;
    float wPinch = wBase * (lp.y < 0.0 ? saturate(1.0 + lp.y * 8.5) : 1.0);
    float dDrop = length(float2(lp.x / max(wPinch, 0.005), lp.y * hStretch / 0.036));
    dropMask = ss_down(0.62, 1.0, dDrop) * active;

    // Gentle delicate trail of tiny water beads behind sliding drop.
    float behind = smoothstep(0.012, 0.028, -lp.y) * ss_down(0.055, 0.092, -lp.y) * active;
    float bY = frac(lp.y * 26.0 + n * 5.0) - 0.5;
    float bRnd = hash21(float2(floor(lp.y * 26.0) + colId * 7.0, seed));
    float dBead = length(float2((lp.x + (bRnd - 0.5) * 0.008) / 0.009, bY * 0.42));
    trailMask = ss_down(0.55, 1.0, dBead) * step(0.45, bRnd) * behind * (1.0 - dropMask);

    float2 dNorm = float2(lp.x / max(wPinch, 0.005), lp.y * hStretch / 0.036);
    return (-dNorm * 0.020 * dropMask) + (-float2(lp.x, bY * 0.01) * 0.12 * trailMask);
}

float3 scene_glass_rain(float2 vUv, float2 wPos, float t, float audio, float2 ripDisp, float ripGlow, float selMask, float selBorder)
{
    float2 cWorld = to_world(CursorUv);
    float cDist = length(wPos - cWorld);

    float d1, tr1, d2, tr2;
    float2 r1 = calm_rain_drops(wPos, 11.0, 3.2, t, 1.7, cWorld, d1, tr1);
    float2 r2 = calm_rain_drops(wPos + float2(0.18, 0.11), 17.0, 4.8, t * 0.78, 9.3, cWorld, d2, tr2);

    float dropMask = saturate(max(d1, d2 * 0.85));
    float trailMask = saturate(max(tr1, tr2 * 0.75));
    float wet = saturate(dropMask + trailMask * 0.78);
    float2 refr = r1 + r2 * 0.65 + ripDisp * 0.28;

    // Cursor wipes clear mist + selection box wipes a crystal-clear glass pane!
    float clearSpot = exp(-cDist * cDist * 14.0);
    float clearTotal = saturate(clearSpot * 0.78 + selMask * 0.88 + ripGlow * 0.45);

    float3 bg = evening_bokeh_bg(vUv, wPos, t, audio);
    float3 fogged = lerp(bg, bg * 0.88 + float3(0.022, 0.030, 0.052), 0.34 * (1.0 - clearTotal));
    float3 refracted = evening_bokeh_bg(saturate(vUv + refr), to_world(saturate(vUv + refr)), t, audio) * 1.24;

    float3 col = lerp(fogged, refracted, saturate(wet * 0.94 + clearTotal * 0.65));
    // Soft glossy glass catchlight + luminous tap ripple (no dark center holes).
    float spec = saturate(refr.y * 44.0 + refr.x * 26.0) * dropMask * 0.56;
    float rim = smoothstep(0.003, 0.016, length(refr)) * wet * 0.16;
    col += float3(0.86, 0.94, 1.0) * (spec + rim + ripGlow * 0.26);
    col += float3(0.68, 0.88, 1.0) * (selBorder * 0.30);
    return col;
}

float3 scene_star_parallax(float2 vUv, float2 wPos, float t, float audio, float2 ripDisp, float ripGlow, float selMask, float selBorder)
{
    float2 cDelta = (vUv - CursorUv) * float2(VirtualAspect, 1.0);
    float cDist = length(cDelta);
    float2 par = (CursorUv - 0.5) * float2(0.18, 0.08);
    // Subtle gravitational lensing around cursor + shockwave ripple!
    float grav = exp(-cDist * cDist * 18.0) * 0.042;
    float2 lens = (cDelta / max(cDist, 1e-4)) * grav + ripDisp * 1.6;
    float2 sp = wPos - par * 0.35 + lens;

    float2x2 tilt = float2x2(0.92, -0.39, 0.39, 0.92);
    float2 gp = mul(tilt, sp);
    float drift = t * 0.022;
    float2 q = float2(
        fbm5(gp * 0.95 + float2(drift, 1.2)),
        fbm5(gp * 0.95 + float2(4.7, -drift * 0.8))
    );
    float neb = fbm5(gp * 1.25 + 1.8 * q + float2(2.3, 6.1));
    float dust = fbm5(gp * 2.2 - 1.2 * q + float2(8.4, 3.3));
    float band = exp(-gp.y * gp.y * 5.2);

    float3 col = float3(0.006, 0.009, 0.022);
    float3 outerCloud = lerp(float3(0.10, 0.14, 0.38), PrimaryColor.rgb * 0.58, 0.44);
    float3 warmCore = lerp(float3(0.46, 0.20, 0.62), AccentColor.rgb * 0.82, 0.48);
    float3 cyanGas = float3(0.08, 0.44, 0.66);

    col += outerCloud * pow(saturate(neb), 1.55) * band * 0.78;
    col += warmCore * pow(saturate(q.x * band * 1.15), 2.1) * (0.72 + audio * 0.26);
    col += cyanGas * pow(saturate(q.y * band), 2.4) * (0.50 + audio * 0.22);
    col *= (1.0 - smoothstep(0.46, 0.78, dust) * band * 0.60);

    col += star_layer(wPos - par * 0.08 + lens * 0.4, 24.0, t, 5.3, ripGlow * 1.2 + selMask * 0.5) * 0.95;
    col += star_layer(wPos - par * 0.18 + lens * 0.7, 46.0, t, 19.7, ripGlow * 1.0 + selMask * 0.4) * 0.72;
    col += star_layer(wPos - par * 0.30 + lens, 78.0, t, 41.9, ripGlow * 0.8) * 0.48;

    col += lerp(PrimaryColor.rgb, AccentColor.rgb, 0.5) * (ripGlow * 0.45);
    col += lerp(PrimaryColor.rgb, float3(0.95, 0.98, 1.0), 0.35) * (selMask * 0.10 + selBorder * 0.34);
    return col;
}

float4 main(PSIn i) : SV_TARGET
{
    // Map local monitor UV onto the ONE continuous panoramic virtual desktop canvas!
    float2 vUv = MonitorRect.xy + i.uv * MonitorRect.zw;
    float2 wPos = to_world(vUv);
    float spd = max(Speed, 0.1);
    float t = TimeSec * spd;
    float a = saturate(AudioLevel);

    float2 ripDisp;
    float ripGlow;
    eval_ripples(vUv, spd, ripDisp, ripGlow);
    float selBorder;
    float selMask = drag_box_mask(vUv, selBorder);

    float3 col;
    if (Mode < 0.5)
    {
        col = scene_liquid_mesh(vUv, wPos, t, a, ripDisp, ripGlow, selMask, selBorder);
    }
    else if (Mode < 1.5)
    {
        col = scene_aurora_wave(vUv, wPos, t, a, ripDisp, ripGlow, selMask, selBorder);
    }
    else if (Mode < 2.5)
    {
        col = scene_glass_rain(vUv, wPos, t, a, ripDisp, ripGlow, selMask, selBorder);
    }
    else
    {
        col = scene_star_parallax(vUv, wPos, t, a, ripDisp, ripGlow, selMask, selBorder);
    }

    float vig = 1.0 - smoothstep(0.65, 1.85, length((i.uv - 0.5) * float2(1.4, 1.0)));
    col *= (0.84 + 0.16 * vig);
    col = saturate(applyDither(col, i.uv * SurfaceSize));
    return float4(col, 1.0);
}
