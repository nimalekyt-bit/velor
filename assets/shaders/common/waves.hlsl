// ---------- MODE 0: FLUID LIQUID SILK (Apple Keynote / macOS Glass Aesthetic) ----------
// C-infinity domain-warped volumetric fluid heightfield with:
//   - Silky analytical finite-difference specular normals & layered studio lights
//   - Ultra-smooth Gaussian damped click waves (ZERO V-notch derivative kinks!)
//   - Calm, velocity-gated cursor swell & smooth additive capsule silk wake
//   - Subtle musical breathing across bass, mids, and treble crests

float wave_height(float2 p, float t, float2 cursorWorld, float2 vel, float speed, float force, float4 energy)
{
    float2 q = float2(
        fbm3(p * 1.15 + float2(t * 0.085, -t * 0.052)),
        fbm3(p * 1.15 + float2(-t * 0.064 + 3.7, t * 0.072 + 1.9))
    ) - 0.5;
    float2 r = float2(
        fbm3(p * 1.65 + q * 2.15 + float2(t * 0.055 + 1.2, -t * 0.048)),
        fbm3(p * 1.65 + q * 2.15 + float2(-t * 0.046 + 6.4, t * 0.060 + 2.8))
    ) - 0.5;
    float h = fbm5(p * 1.35 + r * 1.65 + float2(t * 0.032, -t * 0.024));
    // Gentle rolling diagonal silk swell breathing subtly with bass.
    h += 0.22 * sin(p.x * 2.1 + p.y * 1.4 + r.x * 2.8 + t * 0.22) * (1.0 + 0.22 * energy.x);

    // Calm, silky cursor cushion & velocity-gated bow swell (zero idle thrashing!).
    if (force > 0.004)
    {
        float2 d = p - cursorWorld;
        float dist2 = dot(d, d);
        float smoothBell = exp2(-dist2 * 8.2) * force * (0.11 + 0.07 * energy.x);
        float ahead = dot(d, vel) * exp2(-dist2 * 9.5) * force * 0.22;
        float wakeSwell = sin(sqrt(dist2 + 0.0025) * 18.0 - speed * 2.4) * exp2(-dist2 * 7.0) * force * speed * 0.055;
        h += smoothBell + ahead + wakeSwell;
    }

    // Smooth C-infinity additive ribbon wake along Finger[i]->Finger[i+1] segments
    // (ZERO Voronoi creases, ZERO dot stamps, settles gently like thick silk!).
    [branch] if (Interactive > 0.005 && Finger[0].w > 0.5)
    {
        float wakeSum = 0.0;
        float wAcc = 0.0;
        [loop] for (int f = 0; f < 10; ++f)
        {
            float4 a = Finger[f];
            if (a.w < 0.5) break;
            float4 b = Finger[f + 1];
            float2 pa = to_world(a.xy);
            float2 pb = (b.w > 0.5) ? to_world(b.xy) : pa;
            float2 ab = pb - pa;
            float ab2 = dot(ab, ab);
            float segT = ab2 > 1e-6 ? saturate(dot(p - pa, ab) / ab2) : 0.0;
            float2 fd = p - (pa + ab * segT);
            float d2 = dot(fd, fd);
            float segAge = lerp(a.z, b.z, segT * b.w);
            float life = ss_down(0.55, 1.55, segAge) * exp2(-segAge * 1.18) * Interactive;
            float cushion = exp2(-d2 * 26.0) * life;
            float trough = -exp2(-d2 * 10.5) * life * 0.35;
            wakeSum += (cushion * 0.145 + trough * 0.055);
            wAcc += cushion;
            if (b.w < 0.5) break;
        }
        h += wakeSum / (1.0 + wAcc * 1.85);
    }

    // Ultra-smooth Gaussian damped harmonic click waves (ZERO abs() V-notch kink!).
    [branch] if (Interactive > 0.005 && (Ripples[0].w + Ripples[1].w + Ripples[2].w + Ripples[3].w) > 0.5)
    {
        [loop] for (int i = 0; i < 4; ++i)
        {
            float4 ev = Ripples[i];
            [branch] if (ev.w < 0.5) continue;
            float age = max(0.0, ev.z);
            if (age > 2.6) continue;
            float2 d = p - to_world(ev.xy);
            float dist = sqrt(dot(d, d) + 0.0004);
            float rad = 0.02 + 0.46 * (1.0 - exp2(-age * 1.48));
            float dR = dist - rad;
            float env = min(1.25, Interactive) * smoothstep(0.0, 0.095, age) * ss_down(1.45, 2.6, age) * exp2(-age * 1.10);
            float packet = exp2(-dR * dR * 52.0);
            float ring = (sin(dR * 21.0) * 0.78 + sin(dR * 12.0 - 0.8) * 0.28) * packet * env;
            float centerLift = exp2(-dot(d, d) * 14.0) * smoothstep(0.0, 0.06, age) * exp2(-age * 3.4) * env;
            h += ring * 0.135 + centerLift * 0.095;
        }
    }
    return h;
}

float3 scene_fluid_waves(float2 vUv, float2 wPos, float t, float audio,
                         float2 ripDisp, float ripGlow, float selMask, float selBorder)
{
    float4 energy = saturate(Sound);
    float2 aspect = float2(VirtualAspect, 1.0);
    float2 cursorWorld = to_world(CursorUv);
    float2 delta = wPos - cursorWorld;
    float2 vel = CursorVel * aspect;
    float v2 = dot(vel, vel);
    float speed = sqrt(v2 / (0.14 + v2));
    vel *= rsqrt(1.0 + v2 * 2.2);
    float force = exp2(-dot(delta, delta) * 5.8) * Interactive;

    // Gentle camera parallax + smooth C-infinity drag/finger swirl warp.
    float2 par = (CursorUv - 0.5) * Interactive;
    float2 swirl = 0.0;
    float wakeSheen = 0.0;
    [branch] if (Interactive > 0.005 && Finger[0].w > 0.5)
    {
        float swAcc = 0.0;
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
            float d2 = dot(fd, fd);
            float segAge = lerp(a.z, b.z, segT * b.w);
            float life = ss_down(0.50, 1.55, segAge) * exp2(-segAge * 1.32) * Interactive;
            float k = exp2(-d2 * 18.0) * life;
            swirl += float2(-fd.y, fd.x) * k * 0.095;
            swAcc += k;
            wakeSheen = max(wakeSheen, exp2(-d2 * 44.0) * life);
            if (b.w < 0.5) break;
        }
        swirl /= (1.0 + swAcc * 1.25);
    }
    // Keep legacy ripDisp minimal so our smooth Gaussian fluid wave packets stay pure & silky.
    float2 p = wPos - par * 0.030 + swirl + ripDisp * 0.07;
    p.x *= rsqrt(max(1.0, VirtualAspect * 0.62));

    // Crisp finite-difference surface normals from the fluid heightfield.
    float eps = 0.0062;
    float h0 = wave_height(p, t, cursorWorld, vel, speed, force, energy);
    float hx = wave_height(p + float2(eps, 0.0), t, cursorWorld, vel, speed, force, energy);
    float hy = wave_height(p + float2(0.0, eps), t, cursorWorld, vel, speed, force, energy);
    float3 n = normalize(float3((h0 - hx) * 15.8, (h0 - hy) * 15.8, 1.0));

    // Rich harmonious Apple Pro Display palette (honors custom Waves color when toggled!).
    float3 deepCol  = float3(0.008, 0.016, 0.062);
    float3 midCol   = lerp(float3(0.04, 0.28, 0.72), PrimaryColor.rgb, 0.32);
    float3 highCol  = lerp(float3(0.32, 0.78, 1.00), AccentColor.rgb, 0.24);
    float3 silkCol  = lerp(float3(0.56, 0.32, 0.94), float3(0.76, 0.38, 0.90), energy.y * 0.45);
    float3 pearlCol = float3(1.00, 0.82, 0.72);
    if (AccentColor.a < 0.5)
    {
        float3 sel = saturate(AccentColor.rgb);
        float3 hue = sel / max(0.28, max(max(sel.r, sel.g), sel.b));
        deepCol  = sel * 0.12 + float3(0.010, 0.014, 0.026);
        midCol   = sel * 0.78 + float3(0.02, 0.03, 0.06);
        highCol  = lerp(sel, hue, 0.65);
        silkCol  = lerp(hue, hue.brg, 0.32) * 0.85;
        pearlCol = lerp(hue, float3(1.0, 0.95, 0.92), 0.72);
    }

    // Layered smooth silk color blending based on height + horizontal normal slope.
    float tBand = smoothstep(0.22, 0.86, h0);
    float ridge = saturate(0.5 + 0.5 * (n.x * 0.7 - n.y * 0.7));
    float3 col = lerp(deepCol, midCol, smoothstep(0.18, 0.62, tBand));
    col = lerp(col, silkCol, smoothstep(0.42, 0.88, 1.0 - tBand) * 0.54 * (0.5 + 0.5 * sin(p.x * 1.4 - t * 0.12)));
    col = lerp(col, highCol, smoothstep(0.48, 0.95, tBand) * (0.45 + 0.45 * ridge));

    // Dual silky studio lights + razor-crisp liquid-glass Fresnel rim sheen.
    float3 l1 = normalize(float3(-0.45 + 0.18 * sin(t * 0.18), 0.58, 0.68));
    float3 l2 = normalize(float3(0.62, -0.35 + 0.15 * cos(t * 0.15), 0.62));
    float3 view = float3(0.0, 0.0, 1.0);
    float3 hVec1 = normalize(l1 + view);
    float3 hVec2 = normalize(l2 + view);
    float spec1 = pow(saturate(dot(n, hVec1)), 30.0);
    float specSharp = pow(saturate(dot(n, hVec1)), 155.0);
    float spec2 = pow(saturate(dot(n, hVec2)), 24.0);
    float fresnel = pow(saturate(1.0 - n.z), 2.7);

    col += lerp(highCol, float3(1.0, 1.0, 1.0), 0.52) * (spec1 * 0.34 + specSharp * (0.72 + 0.42 * energy.z)) * (0.78 + 0.44 * Bloom);
    col += lerp(pearlCol, silkCol, 0.42) * spec2 * (0.28 + 0.22 * energy.y) * (0.72 + 0.38 * Bloom);
    col += lerp(highCol, pearlCol, ridge) * fresnel * (0.40 + 0.22 * audio + 0.26 * (force * speed + wakeSheen));
    // Soft iridescent catchlight glides smoothly with cursor & click wave glow.
    col += lerp(highCol, pearlCol, saturate(0.28 + 0.62 * speed)) * (force * 0.042 * (0.35 + 0.65 * speed) + wakeSheen * 0.12) * fresnel;

    // Velvet glass ambient occlusion in valleys + deeper filmic contrast under dock & icons.
    col = pow(max(col, 0.0), 1.12);
    col *= 0.76 + 0.34 * smoothstep(0.14, 0.80, h0);
    col *= 1.0 - 0.28 * smoothstep(0.48, 1.16, length((vUv - 0.5) * float2(1.12, 1.05)));
    col += highCol * (selMask * 0.06 + selBorder * 0.26);
    return col;
}
