// One output texel stores four luminance probes, not a hardware-averaged
// sample. A black/white pattern must still be distinct from a solid grey.
Texture2D<float4> Background : register(t0);
static const float3 Y = float3(0.2126, 0.7152, 0.0722);

float lightness(int2 coord)
{
    float3 color = Background.Load(int3(coord, 0)).rgb;
    return sqrt(dot(color * color, Y));
}

float4 main(float4 pos : SV_POSITION, float2 uv : TEXCOORD0) : SV_TARGET
{
    uint w, h;
    Background.GetDimensions(w, h);
    int2 extent = int2(w, h);
    int2 p0 = min(int2(uv * extent), extent - 1);
    int spread = int(w / min((w + 6u) / 7u, 256u) / 3u);
    int2 a = min(p0 + int2(1, 0), extent - 1);
    int2 b = max(p0 - int2(spread, 1), 0);
    int2 c = min(p0 + int2(spread, 1), extent - 1);
    return float4(lightness(p0), lightness(a), lightness(b), lightness(c));
}
