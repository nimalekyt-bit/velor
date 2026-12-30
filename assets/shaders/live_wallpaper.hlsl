#include "common/color_space.hlsl"

Texture2D RainBackdrop : register(t0);
Texture2D SakuraBackdrop : register(t1);
Texture2D WinterBackdrop : register(t2);
Texture2D SakuraPetals : register(t3);
Texture2D AuroraBackdrop : register(t4);
Texture2D SpaceBackdrop : register(t5);
SamplerState LinearClamp : register(s0);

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
    float Mode;           // 0: LiquidMesh, 1: AuroraWave, 2: GlassRain, 3: StarParallax, 4: SakuraBloom, 5: WinterGlow
    float Speed;
    float Intensity;      // Exposure / vibrancy 0.3..2.2
    float Interactive;    // Cursor / ripple / drag influence 0..1.6
    float Bloom;          // Luminous glow boost 0..1.6
    float Detail;         // Micro-detail density (stars, droplets, ribbons) 0..1.6
    float4 Sound;         // Bass, middle, treble, transient envelope.
    float4 Finger[12];    // Virtual UV, age in seconds, valid flag. Newest first.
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

float fbm3(float2 p)
{
    float v = 0.0;
    float a = 0.54;
    float2x2 rot = float2x2(0.80, -0.60, 0.60, 0.80);
    for (int k = 0; k < 3; ++k)
    {
        v += a * noise2(p);
        p = mul(rot, p) * 2.05 + float2(2.3, 6.1);
        a *= 0.46;
    }
    return v;
}

float2 to_world(float2 uv)
{
    return (uv - 0.5) * float2(VirtualAspect, 1.0);
}

// Use the smoothed desktop velocity to approximate the last fraction of a
// second of motion. A stationary pointer has a round, bounded footprint.
float2 pointer_sweep(float2 delta, float radius, out float speed)
{
    float2 v = CursorVel * float2(VirtualAspect, 1.0);
    float v2 = dot(v, v);
    speed = sqrt(v2 / (0.15 + v2));
    float2 tail = v * rsqrt(1.0 + v2 * 0.65) * (radius * 2.85);
    float along = saturate(-dot(delta, tail) / (0.000001 + dot(tail, tail)));
    return (delta + tail * along) / (radius * (1.0 - 0.40 * along));
}

float drag_box_mask(float2 vUv, out float borderGlow, out float2 lensShift)
{
    borderGlow = 0.0;
    lensShift = 0.0;
    if (DragActive < 0.005 || Interactive < 0.005) return 0.0;
    float2 aspect = float2(VirtualAspect, 1.0);
    float2 halfS = abs(DragRect.zw - DragRect.xy) * (0.5 * aspect);
    float2 p = (vUv - (DragRect.xy + DragRect.zw) * 0.5) * aspect;
    // Round the optical edge within the actual Explorer selection. The
    // shorter side limits both the radius and the strength of tiny drags.
    float small = min(halfS.x, halfS.y);
    float radius = min(0.014, small * 0.76);
    float2 q = abs(p) - halfS + radius;
    float2 outer = max(q, 0.0);
    float len = length(outer);
    float sd = len + min(max(q.x, q.y), 0.0) - radius;
    float2 axis = q.x > q.y ? float2(1,0) : float2(0,1);
    float2 n = sign(p) * (len > 0.00001 ? outer / max(0.00001,len) : axis);
    float px = max(MonitorRect.w / max(SurfaceSize.y, 1.0), 0.00044);
    float life = saturate(Interactive) * smoothstep(0.0,1.0,DragActive)
               * smoothstep(0.0008,0.009,small);
    float inside = ss_down(-px, px, sd);
    float wall = abs(sd + 1.25*px);
    float shoulder = exp2(-wall * 155.0);
    float light = saturate(-0.47*n.x - 0.82*n.y);
    float opposite = saturate(0.70*n.x + 0.46*n.y);
    float2 mouse = (vUv - CursorUv) * aspect;
    float glint = exp2(-dot(mouse,mouse)*115.0);
    float rim = ss_down(0.25*px, 2.15*px, wall);
    borderGlow = life * (rim * (0.19 + 0.49*light + 0.31*opposite + 0.29*glint)
                         + shoulder * (0.08 + 0.15*glint));
    // Refraction changes direction outside the lip, then disappears on release.
    lensShift = n * (0.0031 * shoulder * life * (0.22 - 1.22*inside));
    return life * inside * (0.43 + shoulder*0.22 + glint*0.13);
}

void eval_ripples(float2 vUv, float speedMul, out float2 disp, out float ringGlow)
{
    disp = 0.0;
    ringGlow = 0.0;
    if (Interactive < 0.005 || Mode > 3.5) return;
    // The leading capillary crest travels faster than the trailing swell.
    // The packet spreads and loses contrast over its measured lifetime.
    float rate = lerp(0.75, 1.32, saturate((speedMul-0.1)/2.0));
    float velocity = Mode < 0.5 ? 0.40 : (Mode < 1.5 ? 0.31 : (Mode < 2.5 ? 0.24 : 0.50));
    [unroll] for (int i = 0; i < 4; ++i)
    {
        float4 eventData = Ripples[i];
        [branch] if (eventData.w < 0.5) continue;
        float age = max(0.0,eventData.z);
        float2 delta = (vUv - eventData.xy) * float2(VirtualAspect, 1.0);
        float dist = sqrt(dot(delta,delta) + 1.0e-8);
        // Rain and stars use their own impact model, independent of the
        // circular displacement used by the other two surfaces.
        if (Mode > 1.5) {
            float envelope = min(1.3,Interactive) * ss_down(1.4,2.4,age);
            float2 dir = delta/dist;
            if (Mode < 2.5) {
                // Fingertip pressure expels the mist. Surface tension then
                // gathers it into a single bead, slowly accelerating downward.
                float rad = 0.067 * (1.0-exp2(-age*24.0));
                float wall = dist - rad*(1.0+0.085*sin(dir.x*11.+dir.y*5.));
                float press = exp2(-age*3.9)*ss_down(0.0,0.029,wall)*envelope;
                float2 drop = delta - float2(0.007*sin(age*8.0),rad*0.74+age*age*0.075);
                float2 bowl = drop*float2(1.0,0.91-0.15*saturate(age));
                float bead = ss_down(0.008,0.015,length(bowl))*smoothstep(0.04,0.21,age)*envelope;
                float lobe = smoothstep(0.001,0.026,dist) * exp2(-wall*wall*2700.0);
                disp += dir*(press*(0.018*lobe-0.003)) + bowl*bead*3.6;
                ringGlow += press*(0.43+0.54*lobe)+bead;
            } else {
                // A fast, blue star flash is followed by an expanding dust cone.
                float2 q = float2(delta.x*0.91+delta.y*0.414,delta.y*0.91-delta.x*0.414);
                float spread = 0.035 + 0.31*age;
                float r = length(q*float2(0.66,1.67))/spread;
                float fan = exp2(-r*r*1.5)*envelope;
                float vortex = fan*(1.0-exp2(-age*14.0))*exp2(-age*2.2);
                float jet = pow(saturate(abs(dot(dir,float2(0.91,0.414)))),17.0);
                float diff = exp2(-abs(q.y)*410.-abs(q.x)*9.)+exp2(-abs(q.x)*640.-abs(q.y)*37.);
                float shock = exp2(-abs(r-0.69)*8.) * (0.13+0.87*jet);
                disp -= (dir*(0.048+0.097*jet)+float2(-dir.y,dir.x)*0.055)*vortex;
                ringGlow += (diff*1.33+exp2(-dist*33.0))*exp2(-age*6.7)*envelope
                          + fan*(0.25+1.46*shock)*exp2(-age*1.9);
            }
            continue;
        }
        float radius = velocity * rate * age + 0.030 * (1.0 - exp2(-age*10.0));
        float width = 0.009 + 0.016 * age;
        float front = (dist - radius) / width;
        [branch] if (front > 3.5 || front < -10.0) continue;
        float fade = smoothstep(0.0,0.055,age) * ss_down(1.36,2.4,age)
                   * exp2(-1.68*age) * min(1.35,Interactive);
        float wave = exp2(-front * front * 0.97);
        float rear = (front + 2.9) * 0.72;
        float wake = exp2(-rear*rear);
        float slope = (front*wave - 0.47*rear*wake);
        float2 dir = delta / dist;
        float directional = saturate(0.46 - 0.36*dir.y - 0.19*dir.x);
        float glint = wave * (0.21 + 0.54*directional) + wake * 0.14;
        disp += dir * slope * fade * (0.014 + width*0.16);
        ringGlow += glint * fade;
    }
    ringGlow = saturate(ringGlow);
}

// Cinema-grade shooting star / meteor: razor-sharp glowing white-blue head,
// smooth tapering ionized plasma trail (NO zebra banding!), faint cooling amber dust
// fade, and graceful high-aspect diagonal flight across multi-monitor canvases.
float3 shooting_star(float2 vUv, float t, float seed)
{
    float rate = 0.145 + 0.032 * frac(seed * 1.73);
    float cycle = t * rate + seed;
    float age = frac(cycle);
    float3 comet = 0.0;
    [branch] if (age < 0.34)
    {
        float id = floor(cycle);
        float n = hash21(float2(id, seed * 3.51));
        float m = hash21(float2(seed + 8.62, id * 1.16));
        float side = n > 0.48 ? 1.0 : -1.0;
        float aspect = max(VirtualAspect, 0.5);
        float2 origin = float2((m - 0.5) * aspect * 0.72 - side * min(aspect * 0.30, 0.54), -0.46 + n * 0.32);
        float slope = 0.24 + m * 0.34;
        float2 dir = normalize(float2(side, slope));
        float2 perp = float2(-dir.y, dir.x);
        float distTravel = age * (2.65 + 1.15 * m);
        float2 head = origin + dir * distTravel;
        float2 delta = to_world(vUv) - head;
        float back = -dot(delta, dir);
        float lat = dot(delta, perp);
        float tailLen = 0.38 + 0.18 * m;
        // Generous bounds + smooth edge feather so the coma glow NEVER clips into a hard rectangle!
        [branch] if (back >= -0.14 && back <= tailLen + 0.08 && abs(lat) <= 0.14)
        {
            float px = max(0.00045, MonitorRect.w / max(1.0, SurfaceSize.y));
            float u = saturate(back / tailLen);
            float env = smoothstep(0.0, 0.045, age) * (1.0 - smoothstep(0.18, 0.34, age));
            float boxFade = smoothstep(-0.14, -0.055, back)
                          * smoothstep(tailLen + 0.08, tailLen - 0.02, back)
                          * smoothstep(0.14, 0.065, abs(lat));
            // Smooth hairline ion core + wider soft outer plasma sheath + faint curved dust wake.
            float coreW = lerp(px * 0.92, px * 0.30, u);
            float sheathW = 0.0017 + u * 0.0052;
            float ionCore = exp2(-(lat * lat) / max(coreW * coreW * 2.1, 1e-8));
            float ionSheath = exp2(-(lat * lat) / max(sheathW * sheathW, 1e-7));
            float dustLat = lat - side * u * u * 0.0092;
            float dustW = 0.0032 + u * 0.011;
            float dustGlow = exp2(-(dustLat * dustLat) / max(dustW * dustW, 1e-7));
            // Natural continuous taper + subtle organic shimmer (zero artificial sine stripes).
            float taper = (1.0 - u) * (1.0 - u) * smoothstep(-px * 1.5, px * 2.0, back);
            float shimmer = 0.88 + 0.12 * noise2(float2(back * 28.0 - t * 6.0, seed * 7.1));
            float3 headCol = lerp(float3(0.84, 0.94, 1.00), float3(1.00, 0.96, 0.86), m);
            float3 ionCol  = lerp(float3(0.32, 0.72, 1.00), float3(0.68, 0.92, 1.00), 1.0 - u);
            float3 dustCol = float3(1.00, 0.62, 0.32);
            float3 tail = (ionCol * (ionCore * 1.05 + ionSheath * 0.44) + dustCol * dustGlow * u * 0.32) * taper * shimmer;
            float r2 = dot(delta, delta);
            float headCore = exp2(-r2 / max(px * px * 2.6, 1e-7)) * 1.75;
            float headComa = exp2(-r2 * 4400.0) * 0.56 + exp2(-r2 * 1050.0) * 0.12 + exp2(-r2 * 320.0) * 0.025;
            // Delicate feathered diffraction cross on bright bolide heads.
            float2 hq = float2(back, lat);
            float glint = (exp2(-abs(hq.y) * 950.0 - abs(hq.x) * 78.0) + exp2(-abs(hq.x) * 950.0 - abs(hq.y) * 78.0)) * 0.28;
            comet = (tail + headCol * (headCore + headComa + glint)) * env * boxFade;
        }
    }
    return comet;
}

// ---------- MODE 0: LIQUID MESH / FOLDED CRYSTAL ----------
// A projected strip stores its signed cross-section, half-width and slope.
// Work in virtual screen heights so both the glass and its refraction cross bezels.
float3 mesh_strip(float2 p, float2 phase, float4 shape, float3 band)
{
    float2 k = shape.xy;
    float2 a = shape.zw;
    float2 angle = k * p.x + phase;
    float2 s, c;
    sincos(angle, s, c);
    float center = band.x + dot(a, s);
    float slope = dot(k * a, c);
    float width = band.y + band.z * (0.5 + 0.5 * (c.x * s.y - s.x * c.y));
    return float3((p.y - center) / width, width, slope);
}

// Refraction is zero at either boundary. The middle and rear strips are
// evaluated at the actual displaced coordinates, including their edge lights.
float2 mesh_bend(float3 strip, float amount)
{
    float q = clamp(strip.x, -1.0, 1.0);
    float lens = q * (1.0 - q * q) * strip.y * amount;
    return float2(-strip.z, 1.0) * lens;
}

float3 mesh_glass(float3 behind, float3 strip, float u, float drift, float3 tint,
                  float3 pearl, float strength, float px, float detail)
{
    float q = strip.x;
    float edge = (1.0 - abs(q)) * strip.y * rsqrt(1.0 + strip.z * strip.z);
    float radius = max(0.00085, px * 0.85);
    float coverage = smoothstep(-radius, radius, edge);
    float profile = sqrt(saturate(1.0 - q * q));
    float3 normal = normalize(float3(-strip.z * q, q, profile + 0.075));
    float3 reflection = 2.0 * normal.z * normal - float3(0.0, 0.0, 1.0);
    float fresnel = 1.0 - saturate(normal.z);
    fresnel *= fresnel;

    // Two long studio lights sweep over the curved surface as it turns.
    float sweep = dot(reflection, float3(-0.37, 0.82, 0.31)) + 0.20 * sin(3.2 * u + drift);
    float broad = exp2(-7.0 * (sweep + 0.55) * (sweep + 0.55));
    float sharp = exp2(-510.0 * (sweep + 0.62) * (sweep + 0.62));
    float edgeLight = saturate(0.48 + 0.46 * cos(4.6 * u + drift + 1.75 * q));
    float travel = 0.5 + 0.5 * sin(5.1 * u - drift + strip.z);
    float3 rim = lerp(tint, pearl, 0.16 + 0.79 * travel);
    float3 body = behind * (0.39 + 0.41 * fresnel);
    body += tint * (0.085 + 0.21 * broad + 0.13 * fresnel);
    body += rim * (0.20 * broad + 0.075 * sharp) * (0.18 + 0.82 * travel);
    float edgeDist = abs(edge);
    float core = exp2(-edgeDist / radius);
    float bevel = exp2(-edgeDist * 114.0);
    float dispersion = exp2(-abs(edge - 0.0042) / (radius + 0.0012));
    float3 lines = lerp(rim, 1.0, 0.51) * (0.29 + 0.84 * edgeLight) * core;
    lines += (rim * 0.33 + tint * 0.16) * bevel;
    lines += pearl * dispersion * (0.055 + 0.15 * edgeLight) * detail;
    float echo = abs(edge - (0.012 + 0.008 * travel));
    lines += tint * exp2(-echo / (radius * 1.6)) * detail * 0.11;
    float shadow = (1.0 - coverage) * exp2(-edgeDist * 23.0);
    float3 col = lerp(behind * (1.0 - 0.48 * shadow), body, coverage * strength);
    return col + lines * strength * (0.14 + 0.86 * edgeLight)
        + rim * (0.044 * Bloom * edgeLight * exp2(-edgeDist * 34.0));
}

// Thin-film caustics cling to the curvature of the refracting sheet. Use the
// local projected width for filtering, including at thumbnail resolutions.
float3 crystal_thread(float3 strip, float u, float phase, float px, float3 tint, float detail)
{
    float twist = sin(u * 6.8 + strip.z * 1.8 + phase);
    float q = strip.x - twist * 0.13;
    float edge = smoothstep(0.02, 0.42, 1.0 - abs(strip.x));
    float optic = q * q + 0.17 * q * twist;
    float path = (q - 0.35 * sin(3.0 * u - phase)) * strip.y;
    float pool = exp2(-abs(path) * 37.0) * (0.45 + 0.42 * twist);
    float width = max(px * 1.3, 0.0011);
    float core = exp2(-abs(path) / width);
    float3 spectrum = 0.56 + 0.44 * cos(float3(0.4, 2.52, 4.44) + optic * 6.8 + twist);
    float3 film = lerp(tint, spectrum, 0.48);
    return edge * film * (pool * 0.26 + detail * (0.16 * core + 0.042 * optic));
}

float3 scene_liquid_mesh(float2 vUv, float2 wPos, float t, float audio, float2 ripDisp,
                         float ripGlow, float selMask, float selBorder)
{
    float2 aspect = float2(VirtualAspect, 1.0);
    float2 delta = (vUv - CursorUv) * aspect;
    float2 velocity = CursorVel * aspect;
    velocity *= rsqrt(1.0 + dot(velocity, velocity) * 1.8);
    float2 normal = float2(-velocity.y, velocity.x);
    float pressure = exp2(-dot(delta, delta) * 32.0) * Interactive;
    // The centre of pressure lags smoothly behind a moving fingertip.
    // Saturate velocity before bending so a fast turn stays continuous.
    // Neither is projected down a line, and both collapse smoothly at rest.
    float2 behind = delta + velocity * 0.085;
    float2 pair = float2(dot(behind, velocity), dot(behind, normal));
    float slip = exp2(-dot(behind, behind) * 23.0) * Interactive;
    float flex = sin(pair.y * 23.0 - pair.x * 7.2) * slip;
    float2 contactShift = 0.0;
    [loop] for (int f = 0; f < 6; ++f) {
        float4 q = Finger[f];
        if (q.w < 0.5) break;
        float2 radial = wPos - to_world(q.xy);
        float r = length(radial);
        float k = exp2(-dot(radial,radial)*19.0-4.6*q.z) * ss_down(0.34,0.7,q.z);
        contactShift += radial * (k * 0.048 * cos(19.0*r-7.0*q.z));
    }
    float catchLight = saturate(pressure * (0.28 + 2.25 * dot(velocity,velocity)) + abs(flex) * 0.67);
    float2 p = wPos + 1.13 * ripDisp;
    p += (0.205 * delta - 0.038 * velocity) * pressure + normal * (0.023 * flex);
    p += contactShift * Interactive;
    p.x *= rsqrt(max(1.0, VirtualAspect * 0.57));
    float px = MonitorRect.w / max(SurfaceSize.y, 1.0);
    float detail = saturate(Detail * 0.88);
    float slow = t * 0.147;
    float3 sway = sin(float3(0.83, 1.11, 0.66) * slow + float3(0.3, 2.2, 4.1));
    float2 look = (CursorUv - 0.5) * Interactive * float2(0.048, 0.031);
    float4 energy = saturate(Sound);
    // Bass inflates the foreground. Mids apply an opposing force inside the
    // lens. Sharp transients move the reflection only, never the whole image.
    float belly = 0.5 + 0.5 * sin(4.8 * p.x - slow * 2.0 + 1.3);
    float breath = energy.x * (0.008 + 0.020 * belly);
    float3 front = mesh_strip(p + look, float2(-0.88, 0.64) + sway.xy * float2(0.41, 0.34),
                             float4(2.82, 4.35, -0.154, -0.086), float3(0.267 - breath * 0.62, 0.082 + breath, 0.146));
    float2 middlePos = p + mesh_bend(front, 0.83 + energy.x * 0.18) + look * 0.44;
    middlePos.y += energy.y * (0.012 + 0.010 * sin(7.2 * middlePos.x + slow)) - flex * 0.013;
    float3 middle = mesh_strip(middlePos, float2(0.27, 1.39) + sway.yz * float2(0.37, 0.56),
                              float4(2.92, 4.18, -0.19, 0.066), float3(0.028, 0.042, 0.151));
    float2 farPos = middlePos + mesh_bend(middle, 0.71) - look * 0.46;
    float3 farSheet = mesh_strip(farPos, float2(-0.19, -1.36) + sway.zx * float2(0.56, 0.55),
                                float4(2.15, 4.72, -0.215, -0.072), float3(-0.083, 0.061, 0.098));
    float3 ice = lerp(float3(0.19, 0.71, 1.0), PrimaryColor.rgb, 0.27);
    float3 cobalt = lerp(float3(0.073, 0.17, 0.68), AccentColor.rgb, 0.29);
    float3 orchid = lerp(float3(0.58, 0.32, 0.96), AccentColor.rgb, 0.16);
    float3 opal = float3(1.0, 0.68, 0.51);
    if (AccentColor.a < 0.5)
    {
        float3 selected = saturate(AccentColor.rgb);
        // Preserve the tint, even in very dark colours. White specular
        // reflections and a complementary secondary edge supply contrast.
        float3 hue = selected / max(0.28, max(max(selected.r,selected.g),selected.b));
        ice = lerp(selected, 0.35 + 0.65 * hue, 0.53);
        cobalt = selected * 0.68 + float3(0.011, 0.015, 0.026);
        orchid = lerp(hue, hue.brg, 0.24) * 0.84 + 0.04;
        opal = lerp(hue, float3(1.0,0.95,0.92), 0.72);
    }
    float2 key = farPos - float2(0.43 + 0.16 * sway.z, -0.21);
    float2 fill = farPos - float2(-0.48, 0.27 + 0.08 * sway.x);
    float3 col = BaseColor.rgb * 0.14 + float3(0.012, 0.017, 0.047);
    col += ice * ((0.17 + 0.055 * energy.y) * exp2(-3.1 * dot(key, key)));
    col += orchid * ((0.12 + 0.045 * energy.x) * exp2(-5.4 * dot(fill, fill)));
    // Diffuse, refracted pool of light on the rear wall under the glass.
    float focalLine = farPos.y + 0.18 - 0.12 * sin(farPos.x * 3.6 + slow);
    col += lerp(orchid, ice, belly) * exp2(-abs(focalLine) * 11.0) * (0.064 + 0.046 * Bloom);
    col = mesh_glass(col, farSheet, farPos.x, slow * 0.92 + 1.2, cobalt, orchid, 0.66, px, detail);
    col = mesh_glass(col, middle, middlePos.x, -slow * 1.14, ice, opal, 1.04, px, detail);
    col += crystal_thread(middle, middlePos.x, -slow * 1.15, px, orchid, detail) * (0.85 + 1.05 * energy.y);
    col = mesh_glass(col, front, p.x, slow * 1.32 + 2.1, cobalt, ice, 1.02, px, detail);
    col += crystal_thread(front, p.x, slow * 1.33 + 2.1, px, ice, detail) * (1.02 + 0.92 * energy.x);
    // Subtle iridescent optical rim under cursor pressure (mirrors liquid mercury under glass).
    col += lerp(ice, opal, 0.45) * catchLight * 0.16;
    float caustic = exp2(-abs(abs(front.x) - 0.91) * 12.0);
    float reflection = exp2(-abs(abs(middle.x) - 0.86) * 9.0);
    float flash = 0.5 + 0.5 * cos(11.7 * p.x - slow * 7.1 + 2.3 * front.z);
    float gleam = energy.z * (0.12 + 0.28 * flash) + energy.w * 0.37 * flash * flash;
    col += (ice * caustic + opal * reflection * 0.7) *
           (catchLight * 0.88 + ripGlow * 0.38 + gleam) * (0.45 + 0.65 * Bloom);
    // Subtle velvety dark rim vignette so the sculpted glass ribbons pop like Apple Pro Display wallpaper.
    float meshVig = 1.0 - 0.22 * smoothstep(0.45, 1.15, length((vUv - 0.5) * float2(1.15, 1.05)));
    col *= meshVig;
    col += ice * (0.048 * pressure + 0.22 * ripGlow + 0.10 * selMask + 0.28 * selBorder);
    return col;
}

// ---------- MODE 1: polar light over dark glacial water ----------
// All positions refer to the same virtual canvas. The star radius follows the
// physical pixel footprint, so very faint points survive a subpixel pan.
float3 star_layer(float2 wPos, float scale, float t, float seed, float boost)
{
    // Different depth planes drift independently, rather than blinking
    // points fixed to a screen grid. Distant stars are almost stationary.
    float travel = (Mode > 2.5) ? 0.0014 + 0.12 / scale : 0.00022;
    float2 p = (wPos + float2(0.63, -0.27) * travel * t) * scale;
    float2 id = floor(p) + seed;
    float magnitude = hash21(id);
    float tint = hash21(id + float2(7.11, 13.97));
    float2 offset = float2(hash21(id + 4.29), hash21(id - 3.37));
    float2 movement = sin(t * (0.19 + tint * 0.17) + offset.yx * 21.0) * 0.053;
    float2 delta = frac(p) - (0.23 + 0.54 * offset + movement);
    float r2 = dot(delta, delta);
    float footprint = scale * MonitorRect.w / max(1.0, SurfaceSize.y);
    float radius = 0.010 + 0.023 * smoothstep(0.965, 1.0, magnitude);
    float variance = radius * radius + 0.29 * footprint * footprint;
    float coverage = sqrt(radius * radius / variance);
    float visibility = smoothstep(0.965 - Detail * 0.091, 0.987 - Detail * 0.091, magnitude);
    float flare = smoothstep(0.986, 0.999, magnitude);
    float core = exp(-r2 / variance) * coverage * (0.64 + 1.62 * flare);
    float halo = exp(-r2 * 144.0) * (0.027 + flare * 0.095);
    float2 d = abs(delta);
    float crossLight = exp(-min(d.x, d.y) / max(0.007, footprint * 0.45)) * exp(-max(d.x, d.y) * 17.0);
    float3 color = lerp(float3(0.52, 0.72, 1.0), float3(1.0, 0.79, 0.59), tint);
    float scintillation = 0.94 + 0.06 * sin(t * (0.47 + tint) + offset.x * 37.0);
    float envelope = ss_down(0.019, 0.035, r2);
    return color * ((core + halo + crossLight * flare * 0.29) * visibility * envelope * scintillation * (1.0 + boost));
}

// A curtain has an intense oxygen edge and fine rays that stretch up into a
// much more diffuse purple cap. The ray coordinates shear with height.
float3 polar_sheet(float2 p, float t, float seed, float depth)
{
    float drift = t * (0.081 - 0.026 * depth);
    float x = p.x + (p.y - 0.50) * (0.115 - p.x * 0.32) + seed;
    float bend = noise2(float2(x * 3.45 + drift, seed + drift * 0.26)) - 0.5;
    float fold = x + bend * 0.094 + 0.027 * sin(9.1 * x - 0.69 * drift);
    float arc = 0.455 + 0.137 * depth
        - 0.148 * cos(3.15 * fold + 0.72 + drift * 0.33)
        + 0.068 * sin(7.4 * fold - 0.69 * drift)
        + 0.038 * sin(14.8 * fold + 0.73 * drift)
        + bend * 0.115;
    float h = arc - p.y;
    float u = fold * 26.0 + drift * 3.4 + 0.46 * sin(fold * 35.0 + drift);
    float rays = noise2(float2(u, seed + drift * 0.35));
    float thread = noise2(float2(u * 4.3, seed - drift * 0.75));
    float strands = 0.46 + 0.70 * rays + (thread - 0.5) * (0.22 + 0.42 * saturate(Detail));
    float energy = 0.43 + 0.55 * noise2(float2(fold * 5.4 - drift * 1.3, seed * 3.7));
    float width = 0.090 + 0.114 * rays + 0.052 * energy;
    float lower = smoothstep(-0.022, 0.035, h);
    float tail = exp(-max(h, 0.0) / width);
    float body = lower * tail * tail * strands;
    float edge = exp(-abs(h) * 47.0) * (0.29 + 0.29 * rays);
    float haze = exp(-abs(h) * 8.1) * (0.105 + 0.055 * Bloom);
    float3 foot = lerp(float3(0.028, 0.83, 0.38), float3(0.035, 0.49, 0.64),
                       saturate(0.34 + bend + depth * 0.46 + 0.18 * sin(x * 5.0 + drift)));
    float3 crown = lerp(float3(0.16, 0.095, 0.64), float3(0.54, 0.105, 0.39), rays);
    float3 gradient = lerp(foot, crown, smoothstep(0.043, 0.265, h));
    return energy * ((body + haze) * gradient + edge * foot);
}

// Ridged multi-scale terrain. Low-frequency ridges use a triangular
// envelope, with smaller ravines and spurs cut into the flanks below them.
float polar_ridge(float x, float seed)
{
    float w = 2.35*x + seed;
    float peak = abs(frac(w*0.59 + 0.12*sin(3.1*w)) - 0.5);
    float a = abs(noise2(float2(w*1.46,seed)) - 0.41);
    float b = abs(noise2(float2(w*5.36,seed+3.6)) - 0.54);
    float c = abs(noise2(float2(w*16.8,seed+9.2)) - 0.51);
    float rock = noise2(float2(w*57.1,seed+11.7))-0.5;
    return 0.19*peak + 0.143*a + 0.081*b + 0.038*c + 0.012*rock;
}

float3 glacier(float x, float y, float horizon, float seed, float3 light, float px, float near)
{
    float h = max(0.0, y - horizon);
    float ridge = polar_ridge(x,seed);
    float angle = clamp((polar_ridge(x+0.004,seed)-ridge)*80.0,-1.0,1.0);
    float slope = x + h*(0.38 + 0.32*sin(11.0*x + seed));
    float2 plane = float2(slope*53.0, y*11.0);
    float stone = fbm3(plane + seed);
    float seam = abs(noise2(plane * 2.54 + 1.73) - 0.52);
    float broken = noise2(plane * float2(4.9,3.7));
    float facing = saturate(0.43 - angle * 0.43 + 1.2 * (stone - 0.51));
    float snow = smoothstep(0.026, 0.121, 0.763-y + 0.22*(stone-0.5) + 0.038*broken - seam*0.058);
    float3 blue = lerp(float3(0.008,0.014,0.034),float3(0.061,0.103,0.159),facing);
    float3 ice = lerp(float3(0.056,0.101,0.175),float3(0.28,0.41,0.53),facing);
    float3 rock = lerp(blue, ice, snow * (0.58+0.40*broken));
    rock *= 0.62 + 0.45*stone - 0.28*seam;
    rock += float3(0.056,0.099,0.106)*exp2(-h / max(0.0018,px)) * facing;
    rock += light*(0.04+0.15*snow);
    float haze = smoothstep(0.63,0.782,y);
    return lerp(rock, float3(0.043,0.084,0.121), haze*0.67) * (1.0-0.69*near);
}

// One sharp crescent among the softer, much larger curtains. Construct its
// reflection by sampling the same sky coordinate below the shoreline.
float3 glacial_moon(float2 offset, float px)
{
    float d = length(offset);
    float lit = ss_down(0.030 - px, 0.030 + px, d);
    float shade = length(offset - float2(0.012, -0.009));
    float phase = smoothstep(0.029 - px, 0.029 + px, shade);
    float halo = exp2(-d * 15.0) * (0.058 + 0.065 * Bloom);
    return float3(0.51,0.75,1.0) * (halo + lit * (0.044 + phase * 1.31));
}

#include "common/aurora.hlsl"

float3 scene_aurora_wave(float2 vUv, float2 wPos, float t, float audio, float2 ripDisp, float ripGlow, float selMask, float selBorder)
{
    float2 par = (CursorUv - 0.5) * Interactive;
    float2 delta = wPos - to_world(CursorUv);
    float4 energy = saturate(Sound);
    float px = MonitorRect.w / max(SurfaceSize.y, 1.0);
    float shore = 0.764;
    float lake = smoothstep(shore - px, shore + px, vUv.y);
    float waterY = max(vUv.y - shore, 0.0);
    float2 waterUv = float2(wPos.x * 16.0, log(1.0 + waterY * 12.0) * 88.0 - t * 0.78);
    float2 v = CursorVel * float2(VirtualAspect, 1.0);
    float speed2 = dot(v,v);
    v *= rsqrt(1.0 + speed2 * 1.72);
    float speed = sqrt(speed2 / (0.15 + speed2));
    // Short elliptical capillary waves stay on the water. Sound only modulates
    // their height, so crests retain continuous phase as the music changes.
    float dist = length(delta * float2(1.0, 2.75));
    float wake = sin(123.0 * dist - 4.0 * t) * exp2(-dist * 13.0)
                 * (0.11 + 0.89 * speed) * Interactive;
    float chop = noise2(waterUv) - 0.5 + wake * 0.65;
    float fine = noise2(waterUv * float2(2.8, 1.72) + float2(t * 0.31, t * 2.1)) - 0.5;
    float2 sky = float2(wPos.x, vUv.y) + ripDisp * (0.52 + lake);
    // Reflect the actual terrain and curtains using a perspective-compressed
    // sky angle. Near-field wavelets spread out as the view tips downward.
    sky.y -= waterY * (4.44 - waterY*2.81);
    float swell = sin(waterUv.y*0.70+waterUv.x*0.72+chop*2.1+t*1.21);
    chop += swell*0.09;
    sky += lake * float2(chop * 0.019, (chop + fine * 0.45) * (0.009 + waterY * (0.51 + energy.x * 0.18)));
    float3 col = lerp(float3(0.004, 0.008, 0.038), float3(0.025, 0.079, 0.148), smoothstep(0.1, shore, sky.y));
    float frost = exp(-abs(sky.y - 0.757) * 13.0);
    col += float3(0.092, 0.099, 0.092) * frost;
    float2 moon = sky - float2(-min(0.51, VirtualAspect * 0.28),0.292) - par * 0.006;
    float3 stars = star_layer(wPos - par * 0.008, 37.0, t, 13.5, ripGlow * 0.32 + energy.z * 0.48);
    stars += 0.63 * star_layer(wPos - par * 0.004, 81.0, t, 32.1, 0.0);
    col += stars * ss_down(0.37, 0.74, vUv.y) * smoothstep(0.030,0.034,length(moon)) * 0.68;
    col += glacial_moon(moon,px);

    // The reflection reacts to the same field as the sky. Only the lake
    // coordinates are displaced by the wind and surface waves.
    float2 q = sky - par * float2(0.024, 0.013);
    float2 skyDelta = sky - float2(to_world(CursorUv).x, CursorUv.y);
    float gust = exp2(-dot(skyDelta, skyDelta) * 18.0) * Interactive;
    float sway = sin(skyDelta.x * 16.0 - t * 0.73 + skyDelta.y * 3.1);
    q.x += gust * (0.009 * sway - 0.035 * v.x);
    q.y += gust * (0.023 + 0.014 * sway - 0.042 * v.y);
    float drift = 0.5 + 0.5 * sin(5.1 * q.x - t * 0.21);
    q.y += energy.x * (0.009 + 0.028 * drift);
    float3 aurora = polar_sheet(q, t, 0.0, 0.0);
    float3 back = polar_sheet(q + float2(0.0, 0.034 - energy.y * 0.021), t, 2.61, 0.85);
    float3 rayTint = lerp(float3(0.35, 0.92, 0.80), float3(0.68, 0.48, 1.0), 0.5 + 0.5 * sway);
    float warpX = q.x + (q.y - 0.52) * (0.16 - q.x * 0.31) + 0.037 * sin(q.x*6.1 + t*0.18);
    float beam = saturate(0.48 + 0.31 * sin(87.3 * warpX + t * 0.9) + 0.21 * sin(173.0 * warpX - t * 0.74));
    float ray = beam * beam * beam * saturate(Detail) * ss_down(0.003,0.015,px);
    float3 emission = aurora * (0.96 + 0.22 * drift + energy.x * 0.18)
                    + back * float3(0.76, 0.42, 0.92) * (1.04 + energy.y * 0.56);
    // Real Icelandic aurora vertical gradient: luminous emerald base rising into soft violet crown.
    emission += float3(0.10, 0.68, 0.44) * back * smoothstep(0.62, 0.34, q.y) * 0.18;
    emission += float3(0.42, 0.14, 0.66) * aurora * smoothstep(0.44, 0.18, q.y) * 0.22;
    emission += aurora.bgr * float3(0.25,0.04,0.43) * energy.y;
    emission *= 1.0 + rayTint * gust * (0.25 + 0.48 * speed)
              + ray * (0.25 + energy.z * 0.76 + energy.w * 0.34);
    float striation = noise2(float2(warpX*197.0+t*0.38,sky.y*1.85));
    float broad = noise2(float2(warpX*6.5-t*0.07,sky.y*1.2));
    emission *= 0.65 + 0.40*broad + 0.38*striation;
    float curtain = exp2(-abs(q.y - 0.48 + 0.18*sin(4.2*q.x+t*0.19))*8.1);
    emission += float3(0.07,0.25,0.20) * curtain * striation * broad * (0.41+0.39*energy.y);
    col += emission;
    col += float3(0.038,0.086,0.16) * exp(-abs(sky.y - 0.64) * 8.0);
    col += shooting_star(vUv, t, 0.37) * (0.10 + 0.12 * saturate(Detail));

    float x = sky.x - par.x * 0.014;
    float farEdge = 0.738 - polar_ridge(x, 8.61);
    float nearX = x * 0.84 - par.x*0.024;
    float valley = ss_down(0.09,0.84,abs(x - 0.11));
    float nearEdge = 0.779 - polar_ridge(nearX, 2.31) - 0.046 * saturate(abs(x)) + valley*0.092;
    float nearWeight = smoothstep(-px,px, sky.y - nearEdge);
    float farWeight = smoothstep(-px,px, sky.y - farEdge);
    [branch] if (farWeight>0.0 && nearWeight<1.0)
        col = lerp(col,glacier(x,sky.y,farEdge,8.61,emission,px,0.0),farWeight);
    [branch] if (nearWeight>0.0)
        col = lerp(col,glacier(nearX,sky.y,nearEdge,2.31,emission,px,1.0),nearWeight);
    // Valley mist hugs the water. The outcrops cast narrow inky silhouettes.
    float fog = exp2(-abs(sky.y-shore)*61.0) * (0.38+0.62*valley);
    col += float3(0.026,0.046,0.060)*fog;
    float spit = shore - 0.013 - saturate(abs(x)*1.4-0.45)*0.061 - 0.012*noise2(float2(x*31.0,2.5));
    float2 tree = float2(x*305.0, 11.0);
    float pines = hash21(floor(tree)) * (1.0-abs(frac(tree.x)*2.0-1.0));
    spit -= pines * 0.014 * ss_down(0.001,0.004,px);
    float bank = smoothstep(-px,px,sky.y-spit) * smoothstep(0.16,0.36,abs(x));
    col = lerp(col,float3(0.004,0.012,0.020)+0.014*fog,bank);
    float fresnel = 0.42 + 0.32*exp2(-waterY*13.0);
    float3 surface = col * (fresnel + chop*0.21) + float3(0.003, 0.010, 0.023);
    float microCrest = smoothstep(0.28,0.61, fine+chop*0.43);
    surface += (0.035 + emission*0.36) * microCrest * smoothstep(0.0,0.15,waterY);

    float glint = smoothstep(0.22,0.55,chop + fine * 0.34);
    float shaft = exp2(-abs(moon.x) / (0.012 + waterY * 0.5));
    surface += (float3(0.012, 0.044, 0.056) + float3(0.41,0.65,1.0) * shaft) * glint * (0.65 + energy.z * 0.37);
    surface += float3(0.09, 0.28, 0.34) * max(wake, 0.0) * (0.35 + Bloom * 0.65);
    uint aw, ah;
    AuroraBackdrop.GetDimensions(aw, ah);
    if (aw > 16)
    {
        return scene_aurora_photo(vUv, wPos, t, par, delta, v, speed, gust, chop, fine, wake, selMask, selBorder, energy);
    }
    col = lerp(col, surface, lake);
    col += float3(0.14, 0.62, 0.57) * (ripGlow * 0.30 + selMask * 0.08 + selBorder * 0.32);
    return col;
}

// ---------- MODE 2: PHOTOREALISTIC RAIN ON GLASS (Real Night-City Photo + Heartfelt Refraction) ----------
float rainGaussian(float2 d)
{
    return exp2(-1.442695 * dot(d, d));
}

// Light sources follow the avenues and waterfront on the supplied city plate.
// They are evaluated at the refracted coordinates, just like the photograph.
float3 rainTraffic(float2 uv, float t)
{
    float3 lights = 0.0;
    if (uv.y > 0.55 && abs(uv.x - 0.5) < 0.10)
    {
        [unroll] for (int i = 0; i < 5; ++i)
        {
            float f = (float)i;
            bool towards = (i == 0 || i == 2 || i == 4);
            float z = frac(t * (towards ? 0.083 : -0.069) + 0.235 * f + 0.031);
            float k = z / (2.15 - 1.15 * z);
            float fade = smoothstep(0.0, 0.11, z) * ss_down(0.90, 1.0, z);
            float2 center = float2(0.516 - 0.035 * k + (towards ? 1.0 : -1.0) * (0.003 + 0.009 * k), 0.613 + 0.268 * k);
            float2 delta = (uv - center) * float2(1.77778, 1.0) / (0.0031 + 0.0045 * k);
            delta.x = abs(delta.x) - 0.86;
            float core = rainGaussian(delta);
            float glow = rainGaussian(delta * 0.36);
            float reflection = rainGaussian((delta - float2(0.0, 2.4)) * float2(0.9, 0.28));
            float3 lamp = towards ? float3(0.64, 0.84, 1.0) : float3(1.0, 0.098, 0.027);
            lights += lamp * fade * (0.64 + k) * (0.47 * core + 0.12 * glow + 0.13 * reflection);
        }
    }
    if (uv.y > 0.84)
    {
        [unroll] for (int j = 0; j < 4; ++j)
        {
            float f = (float)j;
            bool right = (j < 2);
            float car = frac(t * (right ? 0.061 : -0.045) + 0.417 * f + 0.081);
            float2 d = uv - float2(car, right ? 0.895 : 0.881);
            float edgeFade = smoothstep(0.0, 0.034, min(car, 1.0 - car));
            float3 lamp = right ? float3(1.0, 0.26, 0.09) : float3(0.48, 0.84, 1.0);
            float pulse = 0.60 + 0.40 * smoothstep(-0.7, 0.2, sin(car * 57.0));
            float body = rainGaussian(d * float2(170.0, 227.0));
            float bloom = rainGaussian(d * float2(75.0, 81.0));
            float glint = rainGaussian((d - float2(0.0, 0.06)) * float2(100.0, 18.0));
            lights += lamp * edgeFade * pulse * (0.33 * body + 0.083 * bloom + 0.038 * glint);
        }
    }
    return lights;
}

float rainStreaks(float2 p, float t)
{
    p.x += p.y * 0.092;
    p.x *= 85.0;
    float speed = 0.58 + hash21(float2(floor(p.x), 4.76));
    p.y = (p.y - t * speed) * 8.1;
    float2 cell = floor(p);
    float a = hash21(cell + 23.51);
    float2 d = frac(p) - float2(0.18 + 0.64 * a, 0.5);
    return smoothstep(0.5, 1.0, a) * rainGaussian(d * float2(15.5, 8.0));
}

float3 sample_rain_photo(float2 uv, float t, float audio)
{
    return RainBackdrop.SampleLevel(LinearClamp, uv, 0).rgb * (1.0 + audio * 0.08);
}

float N13(float p)
{
    return hash21(float2(p * 127.1, p * 311.7));
}

float saw(float b, float t)
{
    return smoothstep(0.0, b, t) * ss_down(b, 1.0, t);
}

// Each lane advances at its own rate. Evaluate the head AND the tail
// in one moving cell, but keep the rivulet path and little beads fixed
// in pane space. The mask is zero at both ends of the repeating cycle.
float4 sliding_drop(float2 uv, float t)
{
    float lane = floor(uv.x * 12.0);
    float seed = N13(lane + 17.3);
    float phase = t * (0.51 + 0.37 * seed) + seed * 6.28318;
    float travel = phase - 0.77 * sin(phase);
    float row = uv.y * 2.0 + seed - travel;
    float id = floor(row + 0.84);
    float n = hash21(float2(lane, id));
    float w = uv.y * 11.0 + n * 18.0;
    float path = (n - 0.5) * 0.36 + 0.044 * sin(2.2 * w) + 0.012 * sin(6.7 * w);
    float dx = (frac(uv.x * 12.0) - 0.5 - path) / 6.0;
    float dy = row - id;
    float size = 0.027 + 0.015 * n;
    float2 bowl = float2(dx, dy * (0.90 - 0.12 * n));
    float head = ss_down(size * 0.52, size, length(bowl));
    float age = -dy;
    float wet = smoothstep(0.006, 0.044, age) * ss_down(0.23, 0.77, age);
    float width = size * (0.57 - 0.37 * saturate(age * 1.7)) * (0.89 + 0.11 * sin(w * 15.0));
    float across = dx / width;
    float film = wet * ss_down(0.54, 1.06, abs(across));
    float lip = wet * ss_down(0.0, 0.38, abs(abs(across) - 0.90));
    float beadY = uv.y * 14.0 + seed;
    float b = hash21(float2(lane, floor(beadY)) + 5.77);
    float2 bead = float2(dx + (b - 0.5) * 0.022, (frac(beadY) - 0.36 - 0.28 * b) / 7.0);
    float beadMask = wet * ss_down(0.003, 0.007 + 0.014 * b, length(bead));
    float2 normal = bead * beadMask + float2(across * (0.0017 * film + 0.0033 * lip), 0.0);
    return float4(lerp(normal, bowl, head), film, lip);
}

// Condensation beyond the wet trails.
float2 heartfelt_static_drops(float2 uv, float t)
{
    uv *= 36.0 + 10.0 * saturate(Detail);
    float2 id = floor(uv);
    float2 gv = frac(uv) - 0.5;
    float r1 = hash21(id + 11.7);
    float r2 = hash21(id * 2.13 + 3.9);
    float r3 = hash21(id * 0.77 + 29.1);
    float2 p = (float2(r1, r2) - 0.5) * 0.39;
    float d = length(gv - p);
    float fade = saw(0.025, frac(t + r3));
    float c = ss_down(0.18, 0.30, d) * frac(r3 * 10.0) * fade;
    // Also keep a rich persistent layer of tiny sparkling glass beads!
    float persist = ss_down(0.09, 0.22, d) * smoothstep(0.45, 0.92, r2) * 0.78;
    float m = max(c, persist);
    return (gv - p) * m * 0.032;
}

// Wet glass stores contact in virtual-desktop space. A maximum over the
// covered segments prevents overlapping dabs from brightening intersections.
float2 rain_contact(float2 p)
{
    float2 prev = to_world(Finger[0].xy);
    float oldAge = Finger[0].z;
    float2 startDelta = p - prev;
    float nearestSq = dot(startDelta, startDelta);
    float age = oldAge;
    // Do not create a long straight stroke when the pointer is warped across
    // the desktop. A short, curved gesture is sampled at its actual positions.
    [loop] for (int i = 1; i < 12; ++i)
    {
        float4 samplePoint = Finger[i];
        if (samplePoint.w < 0.5) break;
        float2 next = to_world(samplePoint.xy);
        float2 segment = next - prev;
        float lenSq = dot(segment, segment);
        float2 from = p - prev;
        // This bound avoids an expensive closest-point evaluation across the
        // whole desktop. It includes the feather around the wet footprint.
        [branch] if (all(abs(from - segment * 0.5) < abs(segment) * 0.5 + 0.071))
        {
            float along = lenSq > 0.055 ? 1.0 : saturate(dot(from, segment) / max(lenSq, 1e-8));
            float2 d = from - segment * along;
            float d2 = dot(d, d);
            float a = lerp(oldAge, samplePoint.z, along);
            // At crossings prefer a fresh dab to a fading, older stroke.
            float score = d2 + a * a * 0.00057;
            [flatten] if (score < nearestSq + age * age * 0.00057)
            {
                nearestSq = d2;
                age = a;
            }
        }
        prev = next;
        oldAge = samplePoint.z;
    }

    float condensation = noise2(p * 47.0 + 7.9);
    float grain = noise2(p * 221.0);
    float life = 1.0 - smoothstep(0.045, 1.40, age * (1.05 + 0.15 * grain));
    float radius = (0.028 + 0.010 * condensation + 0.003 * grain)
        * (0.78 + 0.22 * life) * (0.82 + 0.18 * Interactive);
    float d = sqrt(nearestSq) / radius;
    float core = ss_down(0.26, 1.48, d);
    float edgeBeads = ss_down(0.0, 0.48, abs(d - 1.02)) * smoothstep(0.31, 0.83, grain);
    return saturate(float2(core, edgeBeads) * (life * min(Interactive, 1.0) * Finger[0].w));
}

float3 scene_glass_rain(float2 vUv, float2 wPos, float t, float audio, float2 ripDisp, float ripGlow, float selMask, float selBorder)
{
    // A stroke clears the mist where the hand actually passed. It cannot
    // rotate about a paused cursor or stretch when the mouse accelerates.
    float2 contact = rain_contact(wPos);
    float wipe = contact.x;
    float fringe = contact.y;
    float4 energy = saturate(Sound);
    float bass = energy.x, mid = energy.y, high = energy.z, hit = energy.w;
    // Surface tension pushes water toward the lip of the wiped path.
    float2 radial = wPos - to_world(CursorUv);
    float2 velocity = CursorVel*float2(VirtualAspect,1.0);
    velocity *= rsqrt(1.0+dot(velocity,velocity));
    float nearHand = exp2(-dot(radial,radial)*194.0)*min(1.0,Interactive);
    float2 rUv = wPos + ripDisp * 0.41 + (0.22*radial-0.015*velocity)*nearHand;
    rUv.y -= (0.003*bass + 0.0012*hit) * (0.5+0.5*sin(23.0*wPos.x+3.2));
    float rainT = t * 0.22;
    float4 large = sliding_drop(rUv * 1.15, rainT);
    float4 small = sliding_drop(rUv * 1.95 + float2(3.7, 1.4), rainT * 0.72);
    small.xy *= 0.75;
    float film = max(large.z, small.z * 0.78);
    float lip = max(large.w, small.w * 0.70);
    float clearTotal = saturate(wipe + selMask * 0.42 + ripGlow * 1.06 + film * 0.84);
    float2 pushed = heartfelt_static_drops(rUv * 1.24 + 0.57, rainT * 0.28) * fringe;
    // Water pushed to the sides breaks up into irregular beads. Coordinates
    // remain fixed on the glass, even as contact recedes or changes direction.
    float2 staticOff = heartfelt_static_drops(rUv, rainT * 0.55) *
        (1.0 - 0.96 * clearTotal + fringe * 0.80);
    float blend = smoothstep(-0.006, 0.006, length(large.xy) - length(small.xy));
    float2 dropOff = lerp(small.xy, large.xy, blend) * (1.0 - 0.87 * wipe);
    // Rounded menisci flex briefly on transients. The underlying photograph
    // never moves with the beat, and a silent input leaves all normals intact.
    float2 totalOff = lerp(staticOff + pushed*1.52, dropOff * (1.34 + 0.113 * hit),
        smoothstep(0.0, 0.007, length(dropOff))) + ripDisp * 0.18;
    float wetMag = saturate(length(dropOff) * 28.0 + length(staticOff) * 18.0);
    // Silky golden-angle 12-tap disc blur for fogged glass vs crisp refraction inside droplets.
    float blurR = 0.0052 * (1.0 - saturate(wetMag * 0.96 + clearTotal * 0.92)) / max(0.55, 0.55 + 0.45 * Detail);
    // Ease refraction near the glass edge to avoid sampling a repeated row.
    float2 room = min(vUv, 1.0 - vUv);
    float2 bend = totalOff * float2(1.77778 / max(1.77778,VirtualAspect), 1.0);
    float2 sUv = 0.017 + 0.966 * (vUv + bend * smoothstep(0.0,0.085,room));
    // Compress only the vertical field of view on wide panoramas.
    float crop = min(1.0, 1.77778 / max(VirtualAspect, 0.5));
    sUv.y = 0.74 + (sUv.y - 0.74) * crop;
    float water = smoothstep(0.91,0.955,sUv.y);
    float wave = sin(sUv.y*383.0+t*3.0+7.0*sUv.x) + 0.6*sin(sUv.y*518.0-t*2.7);
    sUv.x += wave * water * (0.0028 + 0.0013 * bass);
    float3 col;
    if (blurR > 0.0006)
    {
        float2 aspectR = float2(blurR * 1.77778 / max(VirtualAspect,1.0), blurR * 1.69);
        col = sample_rain_photo(sUv, t, 0.0) * 0.14;
        float wSum = 0.14;
        [unroll]
        for (int k = 0; k < 12; k++)
        {
            float fk = (float)k;
            float ang = fk * 2.3999632 + 0.35;
            float rad = sqrt((fk + 0.5) / 12.0);
            float2 offs = float2(cos(ang), sin(ang)) * rad * aspectR;
            float wt = lerp(1.0, 0.65, rad);
            col += sample_rain_photo(saturate(sUv + offs), t, 0.0) * wt;
            wSum += wt;
        }
        col /= wSum;
        // Soft moody condensation veil without washing out deep night contrast.
        col = lerp(col, col * 0.86 + float3(0.006, 0.010, 0.018), 0.22 * (1.0 - clearTotal));
    }
    else
    {
        col = sample_rain_photo(sUv, t, 0.0);
    }

    float city = smoothstep(0.17,0.54,dot(col,float3(0.21,0.72,0.07)));
    float pane = noise2(sUv * float2(70.,40.));
    col *= 1.0 + (0.09 * sin(1.14*t+pane*20.)+0.055*sin(t*0.72+sUv.x*55.))*city + water*wave*0.13;
    // Broad warm reflections breathe with the lows. Midrange animates
    // grouped lights on the avenues instead of flashing the entire city.
    float windows = smoothstep(0.32, 0.77, pane);
    float3 warmth = float3(1.0, 0.53, 0.24);
    col *= 1.0 + warmth * bass * city * (0.12 + 0.43 * water);
    col += city * windows * mid * float3(0.045, 0.071, 0.105);
    col += rainTraffic(sUv,t) * (1.0 + 0.36 * mid + 0.21 * bass);
    col += col * (0.16 * wetMag + 0.06 * wipe);
    col += float3(0.72, 0.86, 1.0) * (lip * (0.006 + 0.045 * city) * (1.0 - wipe) + fringe * city * 0.017) * (0.42 + 0.58 * Bloom);
    col += float3(0.044,0.064,0.085)*rainStreaks(wPos+totalOff*0.4,t);
    // Crisp micro specular gleam + faint Fresnel rim on real rounded glass beads.
    float3 dropN = normalize(float3(-totalOff * 38.0, 1.0));
    float spec = pow(saturate(dot(dropN, normalize(float3(-0.45, -0.58, 0.68)))), 22.0) * saturate(wetMag);
    float rim = pow(1.0 - saturate(dropN.z), 2.4) * saturate(wetMag);
    col += float3(0.90, 0.95, 1.0) * (spec * 0.62 + rim * 0.22 + ripGlow * 0.20);
    // Treble catches only curved surfaces. Attack energy lights a scattering
    // of smaller beads through the local, refracted city luminance.
    float glint = (spec * 0.50 + rim * 0.34) * (0.34 + 0.66 * city);
    col += float3(0.53, 0.79, 1.0) * (glint * high + hit * wetMag * windows * 0.072);
    // Reflections of two moving coloured sources depend on the normals of
    // the droplets. Keep the untouched glass dark between musical accents.
    float alley = sin(8.7*wPos.x - t*0.77 + 1.1*wPos.y)*0.5+0.5;
    float3 neon = lerp(float3(0.16,0.47,1.0),float3(1.0,0.31,0.12),alley);
    float facing = saturate(0.31+dropN.x*(2.0*alley-1.0)-dropN.y*0.63);
    float detailLight = (0.17+0.83*facing) * wetMag + 0.26*lip + 0.25*fringe;
    col += neon * detailLight * (0.35*bass+0.18*mid+0.33*hit);
    col += float3(0.39,0.76,1.0)*spec*(0.29+0.72*high+0.47*hit);
    col += neon*city*windows*mid*0.11;
    col += float3(0.72, 0.90, 1.0) * (selBorder * 0.28);
    return col;
}

// ---------- MODE 3: broken nebula, backlit dust, stellar parallax ----------
float3 stellar_light(float2 q, float3 tint, float power)
{
    float r2 = dot(q,q);
    float core = 0.000005 / (r2 + 0.000003);
    float corona = 0.00012 / (r2 + 0.00082);
    float2 axes = abs(q);
    float diffraction = exp(-min(axes.x,axes.y) * 1000.0 - max(axes.x,axes.y) * 96.0);
    return (tint * (corona + 0.20 * diffraction) + lerp(tint, 1.0, 0.68) * core) * power;
}

float3 scene_star_parallax(float2 vUv, float2 wPos, float t, float audio, float2 ripDisp, float ripGlow, float selMask, float selBorder)
{
    float2 par = (CursorUv - 0.5) * Interactive;
    float2 delta = wPos - to_world(CursorUv);
    // Keep the optical centre on the pointer. Only the shear follows the
    // velocity, so a fast turn cannot leave a straight tube across the sky.
    float4 energy = saturate(Sound);
    float2 v = CursorVel * float2(VirtualAspect,1.0);
    float sp2 = dot(v,v);
    float speed = sqrt(sp2/(0.12+sp2));
    float2 wind = v * rsqrt(0.16+sp2);
    float r2 = dot(delta,delta)*41.6;
    float force = exp2(-r2*0.92) * Interactive;
    float2 tangent = float2(-delta.y,delta.x);
    float torque = dot(tangent,wind)*4.4;
    float2 swirl = tangent * (force * (0.14*speed+0.19*torque));
    float2 warp = -delta * ((0.24 + 0.09*energy.x) * force)
                + swirl + ripDisp * 0.75;
    float2 focus = to_world((DragRect.xy+DragRect.zw)*0.5);
    float2 lens = (focus-wPos)*min(0.16,0.19*selMask);
    warp += lens;

    // When the real JWST deep-space nebula plate (register t5) is bound, composite
    // true optical gravitational lensing around the cursor, subtle cosmic drift,
    // parallax foreground stars, and rare meteors right over the real photograph!
    uint sw, sh;
    SpaceBackdrop.GetDimensions(sw, sh);
    if (sw > 16)
    {
        float cropS = min(1.0, 1.77778 / max(VirtualAspect, 0.5));
        float edgeS = smoothstep(0.0, 0.09, vUv.x) * smoothstep(1.0, 0.91, vUv.x)
                    * smoothstep(0.0, 0.08, vUv.y) * smoothstep(1.0, 0.92, vUv.y);
        // Smooth optical Einstein-ring gravitational click shockwave (NO flat blue circle!).
        float2 shockDisp = 0.0;
        float shockRing = 0.0;
        float shockFlash = 0.0;
        [branch] if (Interactive > 0.005 && (Ripples[0].w + Ripples[1].w + Ripples[2].w + Ripples[3].w) > 0.5)
        {
            [unroll] for (int i = 0; i < 4; ++i)
            {
                float4 ev = Ripples[i];
                [branch] if (ev.w < 0.5) continue;
                float age = max(0.0, ev.z);
                if (age > 2.4) continue;
                float2 sd = wPos - to_world(ev.xy);
                float dist = sqrt(dot(sd, sd) + 0.0002);
                float rad = 0.02 + 0.48 * (1.0 - exp2(-age * 1.65));
                float dR = dist - rad;
                float env = min(1.3, Interactive) * smoothstep(0.0, 0.06, age) * ss_down(1.25, 2.4, age) * exp2(-age * 1.15);
                float ring = exp2(-dR * dR * 240.0) * env;
                shockDisp += (sd / dist) * ring * 0.024;
                shockRing += ring;
                shockFlash += exp2(-dot(sd, sd) * 280.0) * exp2(-age * 5.2) * env;
            }
        }
        // Livelier serene deep-space camera drift so the cosmos noticeably breathes & travels!
        float2 driftS = float2(sin(t * 0.13) * 0.018, cos(t * 0.10) * 0.011);
        float2 lensShift = (warp * 0.18 + shockDisp - par * float2(0.018, 0.012) + driftS) * edgeS;
        float2 sUv = 0.028 + 0.944 * saturate(vUv + lensShift);
        sUv.y = 0.50 + (sUv.y - 0.50) * cropS;
        float3 neb = SpaceBackdrop.SampleLevel(LinearClamp, sUv, 0).rgb;
        // Subtle chromatic gravitational-lens dispersion around BOTH pointer lens & click shockwave!
        float distP = length(delta);
        float lensRing = exp2(-pow((distP - 0.092) * 22.0, 2.0)) * force;
        float lensInside = exp2(-distP * distP * 85.0) * force;
        float2 lRad = delta / max(distP, 1e-4);
        float dispAmt = saturate(lensRing * 0.85 + shockRing * 0.95);
        neb.r = lerp(neb.r, SpaceBackdrop.SampleLevel(LinearClamp, saturate(sUv + lRad * (0.010 * lensRing) + shockDisp * 0.55), 0).r, dispAmt);
        neb.b = lerp(neb.b, SpaceBackdrop.SampleLevel(LinearClamp, saturate(sUv - lRad * (0.010 * lensRing) - shockDisp * 0.55), 0).b, dispAmt);
        // Two counter-drifting volumetric cosmic gas layers so the nebula visibly flows in 3D!
        float dust1 = fbm3(float2(wPos.x * 1.45 - t * 0.042, wPos.y * 1.25 + t * 0.026));
        float dust2 = fbm3(float2(wPos.x * 2.25 + t * 0.028 + 5.3, wPos.y * 1.85 - t * 0.020));
        float3 haze1 = lerp(float3(0.03, 0.17, 0.25), float3(0.32, 0.17, 0.07), smoothstep(0.36, 0.72, dust1));
        float3 haze2 = lerp(float3(0.06, 0.10, 0.26), float3(0.24, 0.12, 0.20), smoothstep(0.34, 0.76, dust2));
        // Gentle breathing of the amber star-forming core + faint ionization rim pulse on bass.
        float coreDist = length((sUv - float2(0.583, 0.455)) * float2(1.77778, 1.0));
        float coreGlow = exp2(-coreDist * coreDist * 9.0) * (0.05 + 0.22 * energy.x + 0.12 * energy.w);
        float corePulse = 1.0 + 0.08 * sin(t * 0.75) + 0.14 * energy.x;
        float3 spCol = pow(max(neb, 0.0), 1.06) * corePulse;
        spCol += float3(1.00, 0.76, 0.48) * coreGlow;
        spCol += (haze1 * smoothstep(0.34, 0.84, dust1) * 0.17 + haze2 * smoothstep(0.38, 0.86, dust2) * 0.12) * (0.85 + 0.45 * Bloom);
        // Orbital stardust motes dancing around the cursor's gravity well!
        float angP = atan2(delta.y, delta.x) - t * 1.2;
        float orbitDust = exp2(-pow((distP - 0.095) * 48.0, 2.0)) * (0.35 + 0.65 * sin(angP * 5.0 + t * 2.4)) * force;
        spCol += float3(0.42, 0.76, 1.00) * (lensRing * (0.24 + 0.26 * speed + 0.22 * energy.w) + orbitDust * 0.22 + lensInside * 0.032 + shockRing * 0.16);
        spCol += float3(0.92, 0.96, 1.00) * shockFlash * 0.55;
        // Pixel-locked diffraction twinkle flares blended delicately onto the real brightest JWST stars in sUv!
        float2 st1 = (sUv - float2(0.583, 0.418)) * float2(1.77778, 1.0);
        float2 st2 = (sUv - float2(0.705, 0.772)) * float2(1.77778, 1.0);
        float f1 = (exp2(-abs(st1.y) * 520.0 - abs(st1.x) * 38.0) + exp2(-abs(st1.x) * 520.0 - abs(st1.y) * 38.0))
                 * (0.14 + 0.12 * sin(t * 2.4) + 0.22 * energy.z);
        float f2 = (exp2(-abs(st2.y) * 560.0 - abs(st2.x) * 44.0) + exp2(-abs(st2.x) * 560.0 - abs(st2.y) * 44.0))
                 * (0.11 + 0.10 * cos(t * 1.9 + 1.4) + 0.16 * energy.z);
        spCol += float3(0.96, 0.88, 0.76) * f1 + float3(0.78, 0.90, 1.00) * f2;
        // 3 continuously drifting parallax starfield depth planes + faint foreground dust motes.
        float2 farP  = wPos + float2(-t * 0.0045, t * 0.0018) - par * 0.018 + warp * 0.22;
        float2 midP  = wPos + float2(-t * 0.0105, t * 0.0042) - par * 0.048 + warp * 0.56;
        float2 nearP = wPos + float2(-t * 0.0220, t * 0.0085) - par * 0.088 + warp * 1.05;
        float2 dustP = wPos + float2(-t * 0.0310, t * 0.0120) - par * 0.118 + warp * 1.25;
        spCol += star_layer(farP,  92.0, t, 27.71, energy.z * 0.28) * 0.42;
        spCol += star_layer(midP,  46.0, t, 6.73,  shockRing * 0.35 + energy.z * 0.40) * 0.68;
        spCol += star_layer(nearP, 21.0, t, 61.1,  shockRing * 0.50 + force * 0.78) * 0.62;
        spCol += star_layer(dustP, 14.0, t, 91.7,  energy.z * 0.35) * 0.28;
        // 3 staggered realistic meteor streams (a silky meteor streaks across every ~2-3 seconds!).
        spCol += shooting_star(vUv, t, 0.12) * (0.88 + 0.30 * saturate(Detail));
        spCol += shooting_star(vUv, t, 0.49) * (0.72 + 0.25 * saturate(Detail));
        spCol += shooting_star(vUv, t, 0.83) * (0.58 + 0.25 * saturate(Detail));
        spCol += float3(0.32, 0.66, 1.00) * (selMask * 0.06 + selBorder * 0.28);
        return spCol;
    }
    float2 p = wPos - par * 0.024 + warp;
    // A small expansion of the gas around its luminous core on bass attacks.
    float2 outflow = p - float2(0.20,-0.07);
    p -= outflow * exp2(-dot(outflow,outflow)*5.5)
       * (0.030*energy.x + 0.012*energy.w);
    float2 drift = float2(0.0065 * t, -0.0039 * t);
    float2 gp = float2(dot(p, float2(0.908, -0.419)), dot(p, float2(0.419, 0.908)));
    float2 field = gp * float2(1.88, 3.3) + float2(3.41, 1.63);
    float2 curl = float2(fbm3(field + drift), fbm3(field.yx + 3.31 - drift)) - 0.5;
    float2 flow = field + 0.91 * curl;
    float gas = fbm5(flow * 1.6 + float2(3.51, 8.33) + drift * 0.48);
    float shadow = fbm5(flow * 2.7 + float2(-1.62, 4.93) - drift * 0.36);
    float micro = fbm3(flow * 9.1 + curl * 1.7 - drift * 0.52) - 0.5;
    float filaments = gas + 0.09 * micro * Detail;
    float lane = gp.y - 0.045 - curl.x * 0.21 - 0.047 * sin(gp.x * 5.6 + drift.x);
    float distanceToVeil = lane + (filaments - 0.5) * 0.20;
    float band = exp(-distanceToVeil * distanceToVeil * 11.4);
    float wisps = exp(-abs(distanceToVeil) * 6.8);
    float masking = smoothstep(0.38, 0.73, shadow + 0.10 * micro);
    float dust = ss_down(0.005, 0.117, abs(lane + 0.29 * (shadow - 0.49))) * (0.53 + 0.41 * masking);
    float density = smoothstep(0.22, 0.83, filaments) * band;
    float absorption = (1.0 - dust) * (1.0 - 0.51 * masking * band);

    // A warm ionization front meets cool oxygen emission along a warped lane.
    float3 cold = lerp(float3(0.014,0.19,0.36), float3(0.045,0.68,0.66), filaments);
    float3 warm = lerp(float3(0.36,0.048,0.15), float3(0.86,0.26,0.14), filaments);
    float3 gasColor = lerp(cold, warm, smoothstep(-0.18, 0.12, lane + curl.y * 0.24));
    float2 cluster = (gp - float2(0.21, 0.022)) * float2(1.28, 2.10);
    float centerGlow = exp(-dot(cluster,cluster) * 4.4);
    float rim = exp(-abs(shadow + 0.11 * micro - 0.51) * 27.0) * wisps * density;
    float3 col = float3(0.008,0.010,0.026) + float3(0.024,0.021,0.074) * band;
    col += float3(0.062,0.039,0.142) * density;
    float3 gasLight = gasColor * (0.32 + 0.88 * wisps) * density;
    gasLight += float3(0.61,0.37,0.18) * centerGlow * (0.21 + 0.68 * density);
    gasLight += float3(0.36,0.30,0.22) * rim;
    // Emission lines separate the cool oxygen edge from the dust lane.
    float thread = distanceToVeil + 0.058 * micro - 0.042 * (gas-shadow);
    float filament = exp2(-abs(thread - 0.107) * 49.0) * (0.32 + density);
    float hydrogen = exp2(-abs(thread + 0.086) * 31.0) * wisps;
    gasLight += float3(0.095,0.35,0.56) * filament * (0.27 + 0.68*energy.y + 0.26*ripGlow);
    gasLight += float3(0.55,0.094,0.15) * hydrogen * (0.18 + 0.30*energy.x);
    gasLight += float3(0.38,0.63,1.0) * rim * (0.62*energy.z + 0.57*energy.w);
    float rimLight = force * smoothstep(0.10, 0.80, r2) * (0.16 + 0.25 * speed);
    col += gasLight * absorption * (0.94 + 0.14 * audio + rimLight);
    col += float3(0.045, 0.078, 0.14) * rimLight * (0.4 + 0.6 * Bloom);
    float3 distant = star_layer(wPos - par * 0.004 + warp * 0.22, 133.0, t, 27.71, 0.0);
    distant += 0.90 * star_layer(wPos - par * 0.013 + warp * 0.44, 77.0, t, 13.17, ripGlow * 0.25);
    float scatter = saturate(micro*1.8 + 0.37);
    col += distant * (0.28 + 0.98 * band) * absorption * (1.0 + energy.z*scatter);
    float2 haloQ = delta * (1.0 + 0.06*torque);
    float shell = abs(dot(haloQ,haloQ) - 0.008);
    float arc = exp2(-shell * 570.0) * saturate(0.23 + torque) * force;
    col += float3(0.22,0.47,0.82) * arc * (speed*0.36 + 0.17*energy.w);
    // Foreshortened dust orbit. Two different planes occult one another as
    // the near debris drifts past the pointer and crosses the backlit core.
    float2 orbit = float2(delta.x*0.91+delta.y*0.414,delta.y*0.91-delta.x*0.414);
    orbit.y *= 1.93;
    float rr = length(orbit);
    float omega = t*0.79;
    float2 rot = float2(cos(omega),sin(omega));
    float2 moving = float2(dot(orbit,rot),dot(orbit,float2(-rot.y,rot.x)));
    float arcWeight = saturate(0.4 + moving.x*6.4);
    float path = abs(rr - (0.082 + 0.011*energy.x + 0.007*speed));
    float trace = exp2(-path*168.0)*arcWeight;
    float knot = exp2(-length(moving-float2(0.084+0.011*energy.x,0.0))*196.0);
    float2 debris = moving + float2(t*0.001,-t*0.002);
    float3 dustLight = star_layer(debris, 103.0, t, 9.76, energy.z*0.6);
    float lensLight = force * (0.27 + 0.48*speed + 0.31*energy.y);
    col += (float3(0.28,0.65,1.0)*(0.25*trace+1.52*knot)
             + dustLight*exp2(-path*38.0)*1.45)*lensLight;
    col += (float3(0.36,0.68,1.0)+gasColor*0.45)*ripGlow*(0.51+0.31*micro);
    float2 nearPos = wPos - par * 0.061 + warp * 0.74;
    col += star_layer(nearPos, 42.0, t, 6.73, ripGlow * 0.31) * 0.68;
    col += star_layer(wPos - par * 0.078 + warp + swirl, 20.0, t, 61.1, ripGlow * 0.56 + force * 0.74);
    col += stellar_light(nearPos - float2(0.306,-0.174), float3(0.45,0.76,1.0), 1.14 + energy.z*0.94 + energy.w*0.62);
    col += stellar_light(nearPos + float2(0.391,-0.247), float3(1.0,0.60,0.33), 0.81 + energy.x*0.98);
    col += stellar_light(nearPos + float2(0.202,0.240), float3(0.57,0.63,1.0), 0.46 + energy.y*0.72);
    col += shooting_star(vUv,t,1.91) * (0.45 + 0.28*saturate(Detail));
    col += shooting_star(vUv,t,0.42) * (0.21 + 0.22*saturate(Detail));
    float2 dustPlane = wPos - par*0.112 + warp*1.38 + 0.004*float2(t,0.81*t);
    col += star_layer(dustPlane,14.0,t,9.86,0.87*energy.z+1.22*ripGlow)
            * (0.64+0.36*Detail) * (0.68+0.98*selMask);
    col += float3(0.09,0.33,0.51)*selBorder*(0.36+0.74*scatter);
    col += lerp(PrimaryColor.rgb, float3(0.62,0.81,1.0), 0.56) * (0.31 * ripGlow + 0.07 * selMask + 0.29 * selBorder);
    return col;
}

#include "common/waves.hlsl"
#include "common/sakura.hlsl"
#include "common/winter.hlsl"

float4 main(PSIn i) : SV_TARGET
{
    float2 vUv = MonitorRect.xy + i.uv * MonitorRect.zw;
    float2 wPos = to_world(vUv);
    float spd = max(Speed, 0.1);
    float t = TimeSec * spd;
    float a = saturate(AudioLevel);

    float2 ripDisp;
    float ripGlow;
    eval_ripples(vUv, spd, ripDisp, ripGlow);
    float selBorder;
    float2 edgeShift;
    float selMask = drag_box_mask(vUv, selBorder, edgeShift);
    ripDisp += edgeShift;

    float3 col;
    if (Mode < 0.5)
    {
        col = scene_fluid_waves(vUv, wPos, t, a, ripDisp, ripGlow, selMask, selBorder);
    }
    else if (Mode < 1.5)
    {
        col = scene_aurora_wave(vUv, wPos, t, a, ripDisp, ripGlow, selMask, selBorder);
    }
    else if (Mode < 2.5)
    {
        col = scene_glass_rain(vUv, wPos, t, a, ripDisp, ripGlow, selMask, selBorder);
    }
    else if (Mode < 3.5)
    {
        col = scene_star_parallax(vUv, wPos, t, a, ripDisp, ripGlow, selMask, selBorder);
    }
    else if (Mode < 4.5)
    {
        col = scene_sakura_bloom(vUv, wPos, t, a, ripDisp, ripGlow, selMask, selBorder);
    }
    else
    {
        col = scene_winter_glow(vUv, wPos, t, a, ripDisp, ripGlow, selMask, selBorder);
    }

    // Luminous bloom lift: bright regions bleed a soft halo into the surrounding dark glass.
    col = max(col, 0.0);
    float lumPre = dot(col, float3(0.2126, 0.7152, 0.0722));
    float bright = smoothstep(0.32, 0.92, lumPre);
    col += col * (Bloom * (0.10 + 0.42 * bright));
    // Vibrancy + exposure driven by the Intensity slider.
    float grey = dot(col, float3(0.2126, 0.7152, 0.0722));
    col = lerp(float3(grey, grey, grey), col, clamp(1.0 + (Intensity - 1.0) * 0.26, 0.72, 1.42));
    col *= max(Intensity, 0.05);

    float vig = 1.0 - smoothstep(0.68, 1.9, length((vUv - 0.5) * float2(1.4, 1.0)));
    col *= (0.86 + 0.14 * vig);
    // Subtle filmic ACES-inspired rolloff keeps highlights luminous instead of clipped flat white.
    col = (col * (2.51 * col + 0.03)) / (col * (2.43 * col + 0.59) + 0.14);
    col = saturate(applyDither(col, vUv * (SurfaceSize / max(MonitorRect.zw, 0.0001))));
    return float4(col, 1.0);
}
