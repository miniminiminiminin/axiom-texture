// What cell.hlsl and automaton.hlsl need besides themselves: a number, a square, and a direction packed into 32 bits.
//
// Those two files are the same, byte for byte, as in the engine they come from. They also know how to grow on the corners of a solid's mesh and to
// place things on a surface (`solid`, `combed`, `raise`, `sow`, `drift`, `smaller`); this crate grows flat sheets and never asks for that.
static const float PI = 3.14159265;
float sq(float x) { return x * x; }
float3 unoct(uint v)
{
    float2 e = float2(v & 0xffff, v >> 16) / 32767.5 - 1;
    float3 n = float3(e, 1 - abs(e.x) - abs(e.y));
    if (n.z < 0) n.xy = (1 - abs(n.yx)) * select(n.xy >= 0, 1.0, -1.0);
    return normalize(n);
}
uint oct(float3 n)
{
    n /= max(abs(n.x) + abs(n.y) + abs(n.z), 1e-9);
    float2 e = n.z >= 0 ? n.xy : (1 - abs(n.yx)) * select(n.xy >= 0, 1.0, -1.0);
    uint2 q = (uint2)round((clamp(e, -1, 1) + 1) * 32767.5);
    return min(q.x, 65535u) | min(q.y, 65535u) << 16;
}
