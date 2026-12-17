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
    float2 hp = TexelSize * 0.5 * Offset;
    float4 sum = 0.0;
    sum += SourceTex.Sample(LinearClamp, i.uv + float2(-hp.x * 2.0, 0.0));
    sum += SourceTex.Sample(LinearClamp, i.uv + float2(-hp.x, hp.y)) * 2.0;
    sum += SourceTex.Sample(LinearClamp, i.uv + float2(0.0, hp.y * 2.0));
    sum += SourceTex.Sample(LinearClamp, i.uv + float2(hp.x, hp.y)) * 2.0;
    sum += SourceTex.Sample(LinearClamp, i.uv + float2(hp.x * 2.0, 0.0));
    sum += SourceTex.Sample(LinearClamp, i.uv + float2(hp.x, -hp.y)) * 2.0;
    sum += SourceTex.Sample(LinearClamp, i.uv + float2(0.0, -hp.y * 2.0));
    sum += SourceTex.Sample(LinearClamp, i.uv + float2(-hp.x, -hp.y)) * 2.0;
    return sum / 12.0;
}
