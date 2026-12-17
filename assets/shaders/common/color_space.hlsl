// Color-space, dithering and tone-mapping helpers for Velor shaders.

float3 srgbToLinear(float3 c)
{
    return pow(max(c, 0.0), 2.2);
}

float3 linearToSrgb(float3 c)
{
    return pow(max(c, 0.0), 1.0 / 2.2);
}

// Triangular noise dither to prevent 8-bit gradient banding.
float ignNoise(float2 pixelPos)
{
    float3 magic = float3(0.06711056, 0.00583715, 52.9829189);
    return frac(magic.z * frac(dot(pixelPos, magic.xy)));
}

float3 applyDither(float3 color, float2 pixelPos)
{
    float d = (ignNoise(pixelPos) - 0.5) / 255.0;
    return saturate(color + d);
}

float luminanceRec709(float3 c)
{
    return dot(c, float3(0.2126, 0.7152, 0.0722));
}
