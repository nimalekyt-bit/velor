// MusicEnergy = bass, mids, air, transient. MusicMotion = shared clock,
// deformation, signed scene (negative for a header), travel. Palette.w is
// the source position. MusicFront samples the CPU onset at four points.
struct ResonantLight
{
    float2 warp;
    float pressure;
    float3 glow;
};

ResonantLight resonate(float2 p)
{
    ResonantLight result;
    result.warp = float2(0, 0);
    result.pressure = 0;
    result.glow = float3(0, 0, 0);
    float scene = abs(MusicMotion.z);
    [branch] if (scene >= 0.5) {

        // Work along the panel's long axis. Side docks share the exact animation.
        bool vertical = PanelHalfSize.y > PanelHalfSize.x;
        float2 q = p / max(PanelHalfSize, 1.0);
        q = vertical ? q.yx : q;
        float u = saturate(q.x * 0.5 + 0.5);
        float distanceToSource = abs(u - MusicPalette.w);
        float travel = MusicMotion.w;
        float t = MusicMotion.x * travel;
        float3 weights = saturate(1.0 - abs(3.0 * u - float3(0.0, 1.0, 2.0)));
        float onset = dot(MusicFront.xyz, weights) + MusicFront.w * saturate(3.0 * u - 2.0);
        float3 e = MusicEnergy.xyz;
        float strength = max(max(e.r, e.g), e.b);
        float beat = MusicEnergy.w;
        float ph = 6.2831853 * u;
        float phase = ph - t;
        float fold = sin(phase * 1.5 + 0.7 * sin(ph - 0.6 * t));
        float beam = 0.5 + 0.5 * cos(phase + q.y * 0.53);
        float pressure = 0.0;
        float light = 0.0;
        // One uniform branch per draw. No additional textures or render targets.
        if (scene < 1.5) {
            pressure = 0.64 * e.x * fold + 0.33 * e.y * sin(phase * 3.0 + q.y) + 0.56 * onset;
            light = 0.6 * e.y * beam + e.z * beam * beam + 0.45 * onset;
        } else if (scene < 2.5) {
            float sweep = beam * beam * beam;
            pressure = e.x * (sweep - 0.25) + 0.4 * onset;
            light = (e.y + 0.65 * e.z) * sweep + 0.6 * beat * beam;
        } else if (scene < 3.5) {
            pressure = e.x * (0.25 + 0.4 * fold) + 0.75 * onset;
            light = 0.7 * onset + 0.65 * e.x * beam;
        } else if (scene < 4.5) {
            pressure = 0.52 * fold * e.y + 0.25 * e.x * sin(2.0 * ph + t);
            light = 0.45 * e.y * (fold + 1.0) + e.z * beam * beam;
        } else if (scene < 5.5) {
            float sparkle = saturate(0.5 + 0.5 * cos(phase * 5.0 + q.y * 1.7));
            pressure = 0.32 * e.y * fold;
            light = e.z * pow(sparkle, 9.0) + onset * beam;
        } else if (scene < 6.5) {
            float bead = exp2(-10.0 * (1.0 - beam));
            pressure = (bead - 0.18) * (e.x + 0.42 * e.y) + 0.36 * onset;
            light = bead * (e.y + 0.92 * e.z) + 0.35 * e.x;
        } else {
            float echo = cos(18.0 * distanceToSource - 3.25 * t);
            pressure = 0.48 * echo * e.x + 0.8 * onset;
            light = 0.45 * (1.0 + echo) * (e.y + beat) + 0.67 * onset;
        }

        // An inward bias keeps the outer contour inside the HWND. Preserve the
        // header's top edge and avoid changing the bounds used by hit testing.
        float rim = smoothstep(0.2, 1.0, abs(q.y));
        float depth = min(PanelHalfSize.x, PanelHalfSize.y);
        bool header = MusicMotion.z < 0.0;
        float limit = min(depth * (header ? 0.058 : 0.063), header ? 1.5 : 3.5);
        float amount = header ? 0.0 : limit * MusicMotion.y;
        float pin = header ? smoothstep(0.0, 1.0, q.y) : rim;
        float bend = (0.55 * strength + 0.45 * clamp(pressure, -strength, strength)) * amount * pin;
        result.warp = (vertical ? float2(1.0, 0.0) : float2(0.0, 1.0)) * (q.y < 0.0 ? -bend : bend);
        result.pressure = 2.2 * amount * pressure;
        float3 pigment = lerp(MusicPalette.rgb, float3(1.0, 1.0, 1.0), 0.12 + 0.24 * beam);
        result.glow = pigment * min(light, 1.5) * (header ? 0.63 : 1.0);
    }
    return result;
}

float3 resonanceTint(ResonantLight light, float d)
{
    float rim = saturate(1.0 + d / 13.0);
    if(MusicMotion.z < 0.)return light.glow * 0.135 * (1.-smoothstep(-6.,-1.,d));
    return light.glow * (0.042 + 0.33 * rim * rim);
}
