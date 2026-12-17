Texture2D SourceTex : register(t0);
SamplerState LinearClamp : register(s0);

cbuffer BlurParams : register(b0)
{
    float2 TexelSize;
    float Offset;
    float _Pad;
};

struct PSIn
{
    float4 pos : SV_POSITION;
    float2 uv  : TEXCOORD0;
};

float4 main(PSIn i) : SV_TARGET
{
    float2 halfpixel = TexelSize * 0.5 * Offset;
    float4 sum = SourceTex.Sample(LinearClamp, i.uv) * 4.0;
    sum += SourceTex.Sample(LinearClamp, i.uv - halfpixel);
    sum += SourceTex.Sample(LinearClamp, i.uv + halfpixel);
    sum += SourceTex.Sample(LinearClamp, i.uv + float2(halfpixel.x, -halfpixel.y));
    sum += SourceTex.Sample(LinearClamp, i.uv - float2(halfpixel.x, -halfpixel.y));
    return sum / 8.0;
}
