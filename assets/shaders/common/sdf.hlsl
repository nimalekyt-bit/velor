// Shared SDF primitives and analytical AA helpers for Velor shaders.

float sdRoundBox(float2 p, float2 halfSize, float radius)
{
    float2 q = abs(p) - halfSize + radius;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - radius;
}

// Smooth squircle-like rounded box controlled by superellipse exponent n (e.g. 2.0..4.5).
float sdSquircleBox(float2 p, float2 halfSize, float radius, float n)
{
    float r = min(radius, min(halfSize.x, halfSize.y));
    float2 inner = halfSize - r;
    float2 q = max(abs(p) - inner, 0.0);
    float2 normQ = q / max(r, 1.0e-4);
    float px = pow(max(normQ.x, 1.0e-5), n);
    float py = pow(max(normQ.y, 1.0e-5), n);
    float pNorm = pow(max(px + py, 1.0e-5), 1.0 / n);
    float outside = (pNorm - 1.0) * r;
    float inside = min(max(abs(p.x) - halfSize.x, abs(p.y) - halfSize.y), 0.0);
    return (q.x > 0.0 || q.y > 0.0) ? outside : inside;
}

float2 sdfSquircleNormal(float2 p, float2 halfSize, float radius, float n)
{
    float eps = 1.25;
    float dx = sdSquircleBox(p + float2(eps, 0.0), halfSize, radius, n)
             - sdSquircleBox(p - float2(eps, 0.0), halfSize, radius, n);
    float dy = sdSquircleBox(p + float2(0.0, eps), halfSize, radius, n)
             - sdSquircleBox(p - float2(0.0, eps), halfSize, radius, n);
    float2 g = float2(dx, dy);
    float len = length(g);
    return len > 1.0e-5 ? (g / len) : float2(0.0, -1.0);
}
