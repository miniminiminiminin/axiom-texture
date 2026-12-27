// Every texture there is, grown by one engine. A surface is a sheet of cells; a genome is a list of genes; each gene is expressed by every
// cell at once, one after another. A gene has a process (what pattern it makes), a promoter (where it is switched on, read from the shape
// and from what other genes made before it) and a product (height, colour, roughness ... or a signal later genes read).
//
// Nothing here knows the name of a material. What it can make is the sum of these few processes; genes/*.gene says the rest.
// All lengths are millimetres of the thing itself, so a gene looks the same on a coin and on a wall.
#include "shared.hlsl"

cbuffer Gene : register(b0)
{
    uint4 grid;       // cells across and down; 1: joined round across, 2: down, 4: no sheet at all but a solid, every corner of its mesh a cell; the thing's own seed
    uint4 what;       // process, shape, space (0 solid, 1 the sheet, 2 a coil, 3 a fan, 4 the sheet folded), the gene's own seed
    int4 slots;       // where its signal is kept, where the number of each piece is kept, the signal it reads, the signal it goes through; -1: none
    float4 size;      // of the pattern along x, y, z; octaves
    float4 a;         // gain, jitter, vary, share
    float4 b;         // width, way (radians), loose, bend
    float4 c;         // four numbers of a weave (over, under, shift, back), how often a crack divides, or how far marks keep together; of what grows: which generation, its share, what brings all shares to one, 1: more to come
    float4 e;         // twist, how ragged a border is, ridge; the signal that picks between two colours
    float4 curve;     // from, to, how strongly it is expressed, power
    float4 warp;      // how far its coordinates are pushed about, size of the swirls; tilt of its frame, two turns
    float4 when[3];   // signal, from, to
    float4 dye;       // colour; 1: paints it, 2: stains it
    float4 dye2;
    float4 body;      // height, roughness, metal, softness; below -90: left alone
    float4 skin;      // clear layer, its roughness, fuzz, brushed: 1 along the chart, -1 across it
    float4 more;      // light that passes, hole, the height it brings all to, the pitch of a coil
    float4 low, high; // the box round the thing
    float4 mm;        // the chart's size, mm; of a solid: mm between corners in y, how many corners and where their neighbours are listed in the bits of z and w
                      // which way is up in the thing's own axes is in `rise`
    float4 rise;
    uint4 mesh;       // first vertex, quads across and down, the level of the maps being written
    float4 from;      // where its frame begins; 1: its curve is a straight line
    float4 ripple;    // how often its pattern goes up and down on the way from 0 to 1; in how many flat steps it climbs, and how far their edges curl; what of a wave each next thing of a kind is ahead
    float4 rare;      // film that makes colours, nm; how many times brighter than white it shines; how deep light goes into it, mm
    float4 tend;      // grow: widening signal and factor, guide and across. Drawn patterns: deflect signal and xyz shift in mm.
    float4 bed;       // grow: across, down, attraction and turns. cells number / is: w is the source grain pitch for deferred filtering
};
struct Vertex { float3 pos; uint normal; float2 uv; uint along; uint tint; };

static const uint SPARE = 3968;                       // descriptors of the work itself, past all pictures
#define CELLS (RWTexture2DArray<float>)ResourceDescriptorHeap[SPARE]
SamplerState edge_ : register(s0);
SamplerState round_ : register(s1);

// What every cell has. Signals genes give a name to come after.
static const int HEIGHT = 0, COLOUR = 1, ROUGH = 4, METAL = 5, SOFT = 6, COAT = 7, COAT_ROUGH = 8, FUZZ = 9, BRUSHED = 10, THROUGH = 11, HOLE = 12, FILM = 13, GLOW = 14, DEEP = 15, FLOOD = 16, STATE = 36;

// ---- chance
uint3 pcg(uint3 v)                                    // Jarzynski and Olano 2020
{
    v = v * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v ^= v >> 16u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return v;
}
float3 chance(int3 at, uint own) { return (pcg(uint3(at) + uint3(own * 7919u, own * 104729u, own * 1299709u)) >> 8u) * (1.0 / 16777216.0); }

float wave(float3 p, uint own)                        // gradient noise, about -1 to 1
{
    int3 c = (int3)floor(p);
    float3 f = p - c, u = f * f * f * (f * (f * 6 - 15) + 10);
    float n[8];
    [unroll] for (int i = 0; i < 8; i++)
    {
        int3 o = int3(i & 1, i >> 1 & 1, i >> 2 & 1);
        n[i] = dot(chance(c + o, own) * 2 - 1, f - o);
    }
    float4 x = lerp(float4(n[0], n[2], n[4], n[6]), float4(n[1], n[3], n[5], n[7]), u.x);
    float2 y = lerp(x.xz, x.yw, u.y);
    return lerp(y.x, y.y, u.z) * 1.35;
}
static const float3x3 TURN = { 0.00, 0.80, 0.60, -0.80, 0.36, -0.48, -0.60, -0.48, 0.64 };

// Octave over octave; those finer than a cell fade out. `ridge`: folds it, so that it has crests.
float fbm(float3 p, float octaves, float gain, float ridge, float fine, uint own)
{
    float sum = 0, all = 0, k = 1;
    [loop] for (int i = 0; i < (int)ceil(octaves); i++)
    {
        float here = k * min(octaves - i, 1) * saturate(0.5 / max(fine, 1e-6) - 0.5);
        all += k * min(octaves - i, 1);
        if (here > 0)
        {
            float n = wave(p, own + i);
            sum += here * lerp(n, 1 - 2 * abs(n), ridge);
        }
        p = mul(TURN, p) * 2.03 + 5.7;
        fine *= 2.03;
        k *= gain;
    }
    return sum / max(all, 1e-6);
}

// ---- processes. Each gives its pattern in 0..1 and the number of the piece it belongs to.
struct Made { float x, kin; };
float Keep() { return c.x; }                          // where a local `c` hides it

// Nothing in the world is strewn evenly. How many marks there are here, for one on average: crowds in crowds, and quiet between.
float crowd(int3 at, float keep, uint own)
{
    float h = chance((at + chance(at, own + 21).x * 2) / 3 + 500, own + 22).x, l = chance((at + chance(at, own + 23).y * 5) / 11 + 500, own + 24).y;
    return lerp(1, 9 * h * h * l * l, keep);
}

// Territories round scattered seeds. shape 0 dome: round bodies of many sizes; 1 edge: how far from the border, in sizes; 2 number of the
// piece; 3 facet: every piece a plane leaning its own way; 4 scoop: every piece hollowed, ridges between; 5 plane: as facets, but they meet in
// sharp edges as a broken stone's do.
Made cellsAt(float3 q, uint own)
{
    int3 c = (int3)floor(q);
    float best = 1e9, next = 1e9, dome = 0, lean = 0;
    float3 r1 = 0, r2 = 0;
    Made m = { 0, 0 };
    bool flat_ = what.z != 0;
    float c0 = Keep(), low_ = 1e9;
    [loop] for (int i = 0; i < (flat_ ? 9 : 27); i++)
    {
        int3 o = int3(i % 3 - 1, i / 3 % 3 - 1, flat_ ? 0 : i / 9 - 1);
        float3 k = chance(c + o, own), more_ = chance(c + o, own + 1);
        float3 r = c + o + 0.5 + a.y * (k - 0.5) - q;
        if (flat_) r.z = 0;
        float d = dot(r, r);
        if (what.y == 0)
        {
            float live = saturate((a.w * (c0 > 0 ? crowd(c + o, c0, own) : 1) - more_.x) * 12);
            if (live <= 0) continue;
            float far = 0.5 * live * lerp(1, more_.y * more_.y * more_.y, a.z);   // many small, few large
            float x = 1 - d / max(far * far, 1e-6);
            if (x > dome) { dome = x; m.kin = more_.z; }
            continue;
        }
        if (what.y == 5)
        {
            float t = dot(r, more_ * 2 - 1) * 0.9 + 0.55 * d;
            if (t < low_) { low_ = t; m.kin = k.x; }
            continue;
        }
        if (d < best) { next = best; r2 = r1; best = d; r1 = r; m.kin = more_.z; lean = dot(r, more_ * 2 - 1); }
        else if (d < next) { next = d; r2 = r; }
    }
    if (what.y == 5) m.x = saturate(0.62 + low_ * 0.9);
    else if (what.y == 0) m.x = saturate(dome);
    else if (what.y == 1) m.x = dot(0.5 * (r1 + r2), normalize(r2 - r1));
    else if (what.y == 2) m.x = m.kin;
    else if (what.y == 3) m.x = 0.5 + 0.5 * lean;
    else m.x = best;
    return m;
}

// Broken again and again: in every piece smaller ones, down to what a cell can hold.
Made cellsOf(float3 q, float fine, uint own)
{
    Made m = cellsAt(q, own);
    float k = 1;
    [loop] for (int i = 1; i < (int)size.w; i++)
    {
        q = mul(TURN, q) * 2.03 + 5.7;
        fine *= 2.03;
        k *= a.x;
        if (fine > 0.6) break;
        Made n = cellsAt(q, own + 3 * i);
        if (what.y == 0) { if (n.x > m.x) m = n; }
        else m.x += k * (n.x - 0.5);
    }
    return m;
}

// Cracks as a thing breaks: it parts in two, each part parts again, and a young crack stops at an old one. Gives 1 in the crack, 0 from
// `width` on; old ones are wider.
Made splitOf(float3 p, uint own)
{
    float3 cell = size.xyz * 4;
    bool flat_ = what.z != 0;
    if (flat_) p.z = 0;
    float3 g = floor(p / cell);
    p.x += chance(int3(g.y, g.z, 0), own + 1).x * cell.x;                     // the blocks lie like bricks
    g.x = floor(p.x / cell.x);
    float3 mid = (g + 0.5) * cell, half_ = cell * 0.5;
    if (flat_) mid.z = half_.z = 0;
    uint lot = own + (uint)(chance((int3)g, own).x * 65535);
    float3 rim_ = half_ - abs(p - mid);
    float in_ = 0, wide = b.x;
    in_ = 1 - min(min(rim_.x, rim_.y), flat_ ? 1e9 : rim_.z) / max(wide, 1e-4);
    int levels = (int)c.x;
    [loop] for (int i = 0; i < levels; i++)
    {
        float3 k = chance(int3(lot, i, 3), own), l = chance(int3(lot, i, 11), own);
        if (i > 3 && l.x < 0.16) break;                                       // this part held
        float3 big = half_ * (0.75 + 0.5 * l);
        float3 way_ = big.x > big.y && big.x > big.z ? float3(1, 0, 0) : big.y > big.z ? float3(0, 1, 0) : float3(0, 0, 1);
        float reach = dot(way_, half_);
        way_ = normalize(way_ + (flat_ ? float3(k.xy - 0.5, 0) : k - 0.5) * b.z);
        float at = (l.y - 0.5) * 0.7 * reach;
        float s = dot(p - mid, way_) - at;
        in_ = max(in_, 1 - abs(s) / max(wide, 1e-4));
        float3 on = way_ * way_;                                              // the part it lies in: its middle and its half
        bool up = s > 0;
        float near_ = up ? reach - at : reach + at;
        mid += way_ * (up ? at + near_ * 0.5 : at - near_ * 0.5);
        half_ = lerp(half_, near_ * 0.5, saturate(on * 1.2 - 0.1));
        lot = lot * 2654435769u + (up ? 1u : 2u);
        lot ^= lot >> 15;
        wide *= a.x;
    }
    Made m = { saturate(in_), chance(int3(lot, 5, 9), own).x };
    return m;
}

// Layers one after another: 0 round the upright axis as a tree grows, 1 lying as silt settles, 2 the same as a smooth wave. No two are as thick.
Made ringsOf(float3 p, uint own)
{
    float t = (what.y == 0 ? length(p.xz) : p.y) / size.x;
    if (what.y == 2) { Made w = { 0.5 + 0.5 * cos(2 * PI * (p.x / size.x + grid.w * ripple.w)), 0.5 }; return w; }
    float i = floor(t), f = t - i;
    float k0 = a.z * 0.8 * (chance(int3((int)i, 0, 0), own).x - 0.5), k1 = a.z * 0.8 * (chance(int3((int)i + 1, 0, 0), own).x - 0.5);
    if (f < k0) { i -= 1; k1 = k0; k0 = a.z * 0.8 * (chance(int3((int)i, 0, 0), own).x - 0.5); f += 1; }
    else if (f > 1 + k1) { i += 1; k0 = k1; k1 = a.z * 0.8 * (chance(int3((int)i + 1, 0, 0), own).x - 0.5); f -= 1; }
    Made m = { saturate((f - k0) / max(1 + k1 - k0, 0.05)), chance(int3((int)i, 1, 0), own).y };
    return m;
}

// Two families of threads. `over`, `under` and `shift` say how one crosses the other; `back` turns the slant round every so many threads.
bool above(int i, int j)
{
    int over = (int)c.x, all = over + (int)c.y, back = (int)c.w;
    if (back > 0) { int k = ((i % (2 * back)) + 2 * back) % (2 * back); i = k < back ? k : 2 * back - 1 - k; }
    int k = (i + (int)c.z * j) % all;
    return (k < 0 ? k + all : k) < over;
}
Made weaveOf(float3 p, float fine, uint own)
{
    float2 q = p.xy / size.xy;
    int2 k = (int2)floor(q);
    float2 thick = 1 - a.z * float2(chance(int3(k.x, 0, (int)floor(q.y * 0.13)), own).x, chance(int3(0, k.y, (int)floor(q.x * 0.13)), own).y);
    float2 f = (q - k - 0.5) * 2;                                             // -1 to 1 across a thread
    float2 o = f / max(0.98 * thick, 0.05);
    float2 rise_;                                                             // how high each family lies here
    float t = f.y * 0.5, u = f.x * 0.5;
    float s0 = above(k.x, k.y) ? 1 : -1, s1 = above(k.x, k.y + (t > 0 ? 1 : -1)) ? 1 : -1, s2 = above(k.x + (u > 0 ? 1 : -1), k.y) ? 1 : -1;
    rise_.x = lerp(s0, s1, smoothstep(0.1, 0.9, abs(t)) );
    rise_.y = -lerp(s0, s2, smoothstep(0.1, 0.9, abs(u)));
    float2 top = 0.5 * sqrt(saturate(1 - o * o)) + 0.5 * rise_;
    top.x = abs(o.x) < 1 ? top.x : -1;
    top.y = abs(o.y) < 1 ? top.y : -1;
    bool first = top.x > top.y;
    float2 lie = first ? float2(p.x, p.y) : float2(p.y, p.x);                 // across it and along it
    float pitch = size.x * 0.22;
    float strand = 0.5 + 0.5 * sin(2 * PI * (lie.y * 0.55 + lie.x * 1.0 * e.x) / pitch + 3 * wave(float3(lie * float2(3, 0.6) / size.x, first), own + 5));
    float x = max(top.x, top.y);
    Made m = { x <= -1 ? 0 : saturate(0.5 + 0.5 * x - 0.16 * abs(e.x) * strand * saturate(pitch / max(3 * fine, 1e-6) - 0.3)), x <= -1 ? 0 : chance(int3(first ? k.x : k.y, first, 7), own).z * 0.499 + (first ? 0.5 : 0) };
    return m;
}

// Marks with a beginning and an end: scratches, fibres, pores. 1 in the middle of one, 0 at its edge.
Made strokesOf(float3 p, float fine, uint own)
{
    float2 g = p.xy / size.x;
    int2 k = (int2)floor(g);
    Made m = { 0, 0 };
    [loop] for (int i = 0; i < 27; i++)
    {
        int3 at = int3(k + int2(i % 3 - 1, i / 3 % 3 - 1), i / 9);
        float3 h = chance(at, own), l = chance(at, own + 1), n = chance(at, own + 2);
        if (h.z >= a.w * (c.x > 0 ? crowd(int3(at.xy, 0), c.x, own) : 1)) continue;
        float ang = b.y + (l.x - 0.5) * PI * b.z;
        float2 way_ = float2(cos(ang), sin(ang)), d = g - at.xy - h.xy;
        float along = dot(d, way_), across = d.y * way_.x - d.x * way_.y + b.w * (l.y - 0.5) * along * along;
        float t = abs(along) / lerp(0.95, 0.95 * l.z * l.z + 0.04, a.z);
        float wide = b.x * (0.4 + 0.6 * n.x) * sqrt(saturate(1 - t * t));
        float drawn = max(wide, 0.75 * fine);
        float x = saturate(1 - abs(across) * size.x / max(drawn, 1e-6)) * saturate(wide / max(drawn, 1e-6));
        if (t < 1 && x > m.x) { m.x = x; m.kin = n.y; }
    }
    return m;
}

// What a painter lays out with a compass: a flower (or a disc, without petals) every so many mm along a beam, told as how far out from its
// middle one is, 1 in the middle and 0 at the tips, so that curves cut it into petals within petals. Drawn on whichever side of the thing one
// looks at. size: from one to the next along (0: a single one) and to the next row, and how far its tips reach. a.y, a.z: petals, and how deep
// they are parted; b.y: turned; c.x: every other row goes on by so much of a step.
Made bloomOf(float3 p, float3 n)
{
    n = abs(n);
    float2 q = n.y > max(n.x, n.z) ? p.xz : n.x > n.z ? p.zy : p.xy, k = 0;
    if (size.y > 0) { k.y = round(q.y / size.y); q.y -= k.y * size.y; }
    if (size.x > 0) { q.x -= c.x * size.x * (((int)k.y & 1) != 0); k.x = round(q.x / size.x); q.x -= k.x * size.x; }
    float r = length(q) / max(size.z, 1e-3), t = atan2(q.y, q.x) + b.y;
    float tip = a.y > 0 ? pow(abs(cos(t * a.y * 0.5)), 0.55) : 1;
    float petal = round(t * a.y / (2 * PI));
    float kin = a.y > 0 ? frac(petal * 0.5 + 0.25) : 0;
    float reach = 1 - a.z * (1 - tip);
    if (b.w != 0 && a.y > 0)
    {
        // Bend each lobe by a seeded amount. The two sides agree at the cleft
        // and the petal that crosses atan2's cut has a single identity.
        int which = (int)(petal - floor(petal / a.y) * a.y);
        float3 hand = chance(int3((int2)k, which), what.w * 64u + grid.w);
        float across = sin(t * a.y);
        reach += b.w * tip * tip * ((hand.x * 2 - 1) + across * (hand.y - 0.5));
        kin = hand.z;
    }
    Made m = { saturate(1 - r / max(reach, 0.05)), kin };
    return m;
}

// ---- what a cell can read
int2 beside(int2 at)
{
    int2 s = (int2)grid.xy;
    at.x = grid.z & 1 ? (at.x % s.x + s.x) % s.x : clamp(at.x, 0, s.x - 1);
    at.y = grid.z & 2 ? (at.y % s.y + s.y) % s.y : clamp(at.y, 0, s.y - 1);
    return at;
}
// A solid has no sheet to count along: its cells know their four neighbours, and one goes from each to the next.
bool solid() { return (grid.z & 4) != 0; }
bool dead(uint2 at) { return any(at >= grid.xy) || solid() && at.y * grid.x + at.x >= asuint(mm.z); }
// An animal's cells know which way their hair lies, and six signals beasts/*.beast gave them.
bool combed() { return (grid.z & 8) != 0; }
uint4 markOf(int2 at) { StructuredBuffer<uint4> m = ResourceDescriptorHeap[SPARE + 7]; return m[asuint(mm.w) + at.y * grid.x + at.x]; }
int2 cellAt(uint i) { return int2(i % grid.x, i / grid.x); }
uint4 ringOf(int2 at) { StructuredBuffer<uint4> rings = ResourceDescriptorHeap[SPARE + 6]; return rings[asuint(mm.w) + at.y * grid.x + at.x]; }
int2 past(int2 at, int2 o)
{
    if (!solid()) return beside(at + o);
    [loop] for (int i = 0; i < min(abs(o.x), 6); i++) at = cellAt(ringOf(at)[o.x > 0 ? 0 : 1]);
    [loop] for (int j = 0; j < min(abs(o.y), 6); j++) at = cellAt(ringOf(at)[o.y > 0 ? 2 : 3]);
    return at;
}
// How a solid stands here, over `far` mm: above 0 on an edge, below 0 in a hollow. Read off its field of distances (Texture3D, low - high.w to high + high.w).
float fieldAt(float3 p) { Texture3D<float> f = ResourceDescriptorHeap[SPARE + 20]; return f.SampleLevel(edge_, (p - low.xyz + high.w) / (high.xyz - low.xyz + 2 * high.w), 0); }
float proud(float3 p, float3 n, float far)
{
    float hollow = clamp(far - fieldAt(p + n * far), 0, far), bulge = clamp(fieldAt(p - n * far) + far, 0, far);
    bulge *= saturate(1 - 2 * fieldAt(p - 2 * n * far) / far);                // what is only thin does not stand out
    return 0.5 * (bulge - hollow) * saturate(far / max(low.w * 0.7, 1e-3) - 0.4);
}
// The same of a sheet: how far it lies above its neighbours `far` mm off, all eight ways, so that wear and dirt find folds, dents and rims.
float bowed(int2 at, float3 p, float3 n, float far)
{
    RWTexture2D<float4> lie = ResourceDescriptorHeap[SPARE + 1];
    float2 step_ = far / (mm.xy / grid.xy);
    if (max(step_.x, step_.y) < 1.5) return 0;
    float sum = 0;
    uint round_way = grid.z & 3;
    [loop] for (int i = 0; i < 4; i++)
    {
        // What was turned bends the same all the way round, and no hand finds one place there rather than another: only its profile tells.
        if (round_way == 1 && i != 2 || round_way == 2 && i != 0 || round_way == 3) continue;
        float2 way_ = float2(cos(i * PI / 4), sin(i * PI / 4)) * step_;
        int2 a = beside(at + (int2)round(way_)), b = beside(at - (int2)round(way_));
        // Where the sheet ends on one side there is nothing to measure against.
        if (abs(length(float2(a - at) / step_) - 1) > 0.3 || abs(length(float2(b - at) / step_) - 1) > 0.3) continue;
        sum += clamp(-0.5 * (dot(lie[a].xyz - p, n) + dot(lie[b].xyz - p, n)), -far, far) / (round_way ? 2 : 4);
    }
    // A chip or a rod is all edge: it stands out against nothing.
    float3 wide = high.xyz - low.xyz;
    float middle = wide.x + wide.y + wide.z - max(wide.x, max(wide.y, wide.z)) - min(wide.x, min(wide.y, wide.z));
    return sum * saturate(middle / (3 * far) - 0.5);
}
float told(int slot, int2 at)
{
    if (slot < 0) return 1;
    if (slot < STATE) { RWTexture2DArray<float> cells = CELLS; return cells[int3(at, slot)]; }
    RWTexture2D<float4> lie = ResourceDescriptorHeap[SPARE + 1], face = ResourceDescriptorHeap[SPARE + 2];
    if (slot == 64) return 0.5 + 0.5 * dot(face[at].xyz, rise.xyz);           // up: 1 faces the sky
    if (slot == 65) return face[at].w;                                        // edge: how sharply the thing itself bends here
    if (slot < 69) return (lie[at][slot - 66] - low[slot - 66]) / max(high[slot - 66] - low[slot - 66], 1e-3);
    if (slot >= 74) { if (!combed()) return 0; uint k = slot - 74; uint4 m = markOf(at); return ((k < 4 ? m.y : m.z) >> 8 * (k & 3) & 255) / 255.0; }
    if (solid() && slot > 68)
    {
        float3 q = (lie[at].xyz - low.xyz) / max(high.xyz - low.xyz, 1e-3);
        return slot == 69 ? 1e9 : slot == 70 ? length(lie[at].xz) / max(high.x, 1e-3) : slot == 71 ? q.x : slot == 72 ? q.z : abs(2 * q.x - 1);
    }
    if (slot == 69)                                                           // rim: mm from the border of the sheet, over 10
    {
        float2 q = (at + 0.5) / grid.xy, d = min(q, 1 - q) * mm.xy;
        return min(grid.z & 1 ? 1e9 : d.x, grid.z & 2 ? 1e9 : d.y) / 10;
    }
    if (slot == 70) return length(lie[at].xz) / max(high.x, 1e-3);            // axis: 0 on the upright axis, 1 at the widest
    if (slot == 71) return (at.x + 0.5) / grid.x;                             // across the sheet, along it, and how far from its middle line
    if (slot == 72) return (at.y + 0.5) / grid.y;
    if (slot == 73) return abs(2 * (at.x + 0.5) / grid.x - 1);
    return 0;
}
float2 onSheet(int2 at)
{
    if (!solid()) return (at + 0.5) / grid.xy * mm.xy;
    // Drawn on a solid as on the box round it.
    RWTexture2D<float4> lie = ResourceDescriptorHeap[SPARE + 1], face = ResourceDescriptorHeap[SPARE + 2];
    float3 p = lie[at].xyz, n = abs(face[at].xyz);
    return n.y > max(n.x, n.z) ? p.xz : n.x > n.z ? p.zy + 311 : p.xy + 173;
}

// The slope of a signal's own neighbourhood smoothed over `wide` mm, off its smaller copies (B-spline between four of them).
float soft(int2 at, float wide, float fine)
{
    float2 uv = (at + 0.5) / grid.xy;
    if (solid())
    {
        uint4 k = ringOf(at);
        return 0.4 * told(slots.z, at) + 0.15 * (told(slots.z, cellAt(k.x)) + told(slots.z, cellAt(k.y)) + told(slots.z, cellAt(k.z)) + told(slots.z, cellAt(k.w)));
    }
    Texture2D<float> small = ResourceDescriptorHeap[SPARE + 3];
    float lod = max(log2(max(wide / fine, 1)) - 0.6, 0);
    float2 s = float2(grid.xy) / exp2(floor(lod)), x = uv * s - 0.5, f = frac(x), i = floor(x);
    float2 w0 = (1 - f) * (1 - f) * (1 - f) / 6, w1 = (4 - 6 * f * f + 3 * f * f * f) / 6, w3 = f * f * f / 6, w2 = 1 - w0 - w1 - w3;
    float2 g0 = w0 + w1, g1 = w2 + w3, h0 = (i - 0.5 + w1 / g0) / s, h1 = (i + 1.5 + w3 / g1) / s;
    #define TAKE(u, v) (grid.z & 1 ? small.SampleLevel(round_, float2(u, v), lod) : small.SampleLevel(edge_, float2(u, v), lod))
    return g0.y * (g0.x * TAKE(h0.x, h0.y) + g1.x * TAKE(h1.x, h0.y)) + g1.y * (g0.x * TAKE(h0.x, h1.y) + g1.x * TAKE(h1.x, h1.y));
}

#include "automaton.hlsl"

// ---- passes
// Where every cell is and which way it faces, off the thing's own grid of vertices; and the state it is born with.
[numthreads(8, 8, 1)]
void born(uint3 id : SV_DispatchThreadID)
{
    if (any(id.xy >= grid.xy)) return;
    RWStructuredBuffer<Vertex> v = ResourceDescriptorHeap[SPARE + 4];
    RWTexture2D<float4> lie = ResourceDescriptorHeap[SPARE + 1], face = ResourceDescriptorHeap[SPARE + 2];
    RWTexture2DArray<float> cells = CELLS;
    [unroll] for (int s = 0; s < STATE; s++) cells[int3(id.xy, s)] = 0;
    cells[int3(id.xy, COLOUR)] = dye.x, cells[int3(id.xy, COLOUR + 1)] = dye.y, cells[int3(id.xy, COLOUR + 2)] = dye.z;
    cells[int3(id.xy, ROUGH)] = body.y, cells[int3(id.xy, METAL)] = body.z, cells[int3(id.xy, SOFT)] = body.w;
    cells[int3(id.xy, COAT)] = skin.x, cells[int3(id.xy, COAT_ROUGH)] = skin.y, cells[int3(id.xy, FUZZ)] = skin.z, cells[int3(id.xy, BRUSHED)] = skin.w;
    cells[int3(id.xy, THROUGH)] = more.x, cells[int3(id.xy, FILM)] = rare.x, cells[int3(id.xy, GLOW)] = rare.y, cells[int3(id.xy, DEEP)] = rare.z;
    if (solid())
    {
        if (dead(id.xy)) { lie[id.xy] = 0, face[id.xy] = float4(0, 1, 0, 0); return; }
        Vertex m = v[mesh.x + id.y * grid.x + id.x];
        float3 at = m.pos * 1000, out_ = unoct(m.normal);
        lie[id.xy] = float4(at, mm.y);
        face[id.xy] = float4(out_, saturate(proud(at, out_, max(2 * mm.y, low.w)) / max(2 * mm.y, low.w) * 2.5));
        return;
    }
    float2 q = (id.xy + 0.5) / grid.xy * mesh.yz;
    uint2 k = min((uint2)q, mesh.yz - 1);
    float2 f = q - k;
    uint w = mesh.z + 1, i = mesh.x + k.x * w + k.y;
    Vertex p00 = v[i], p01 = v[i + 1], p10 = v[i + w], p11 = v[i + w + 1];
    float3 n00 = unoct(p00.normal), n01 = unoct(p01.normal), n10 = unoct(p10.normal), n11 = unoct(p11.normal);
    float3 p = lerp(lerp(p00.pos, p01.pos, f.y), lerp(p10.pos, p11.pos, f.y), f.x) * 1000, n = normalize(lerp(lerp(n00, n01, f.y), lerp(n10, n11, f.y), f.x));
    float su = length(lerp(p10.pos - p00.pos, p11.pos - p01.pos, f.y)) * 1000 * mesh.y / grid.x, sv = length(lerp(p01.pos - p00.pos, p11.pos - p10.pos, f.x)) * 1000 * mesh.z / grid.y;
    // Rounded between the vertices, as the normals say (Boubekeur and Alexa 2008).
    float3 r = lerp(lerp(p - n00 * dot(p - p00.pos * 1000, n00), p - n01 * dot(p - p01.pos * 1000, n01), f.y), lerp(p - n10 * dot(p - p10.pos * 1000, n10), p - n11 * dot(p - p11.pos * 1000, n11), f.y), f.x);
    float turn_ = max(length(n10 - n00) / max(su * grid.x / mesh.y, 1e-3), length(n01 - n00) / max(sv * grid.y / mesh.z, 1e-3));      // radians a mm
    lie[id.xy] = float4(lerp(p, r, 0.75), max(mm.x / grid.x, mm.y / grid.y));      // one fineness for all of it: it may not change from quad to quad
    face[id.xy] = float4(n, saturate(turn_ * 4));
}

// Near a contour the signed distance is (field - level) / |gradient|. Measure the
// gradient in surface millimetres, even across a wrapped seam or an irregular solid.
// Intersect the band with the cell footprint so a sub-texel line keeps its ink.
float outlined(int2 at, float3 p, float fine)
{
    RWTexture2D<float4> lie = ResourceDescriptorHeap[SPARE + 1];
    float value = told(slots.z, at);
    float2 slope = 0, span = 0;
    float3 tangent[2];
    [unroll] for (uint axis = 0; axis < 2; axis++)
    {
        int2 step_ = axis == 0 ? int2(1, 0) : int2(0, 1);
        int2 lo = past(at, -step_), hi = past(at, step_);
        float3 before = lie[lo].xyz - p, after = lie[hi].xyz - p;
        float length_ = max(length(after - before), 1e-5);
        tangent[axis] = (after - before) / length_;
        span[axis] = length_ / (all(lo == at) || all(hi == at) ? 1 : 2);
        float a_ = told(slots.z, lo), b_ = told(slots.z, hi);
        slope[axis] = (b_ - a_) / length_;
    }
    // The two chart tangents need not be perpendicular. Use their metric, then
    // project the texel onto the contour normal, preserving narrow strokes.
    float cosine = dot(tangent[0], tangent[1]);
    float rate = abs(cosine) < 0.98 ?
        sqrt(max(dot(slope, slope) - 2 * cosine * slope.x * slope.y, 0) / max(1 - cosine * cosine, 1e-5)) :
        max(abs(slope.x), abs(slope.y));
    if (rate < 1e-7) return 0;
    float dist = abs(value - size.x) / rate;
    float w = max(dot(abs(slope), span) / rate, max(0.55 * fine, 1e-4)), halfBand = 0.5 * size.y;
    return saturate((min(dist + 0.5 * w, halfBand) - max(dist - 0.5 * w, -halfBand)) / w);
}

// A signal through its gene's curve: from where it begins to where it is all there, soft at both ends or a straight ramp.
float shaped(float x, float2 rim)
{
    if (curve.x == curve.y) return x;
    x = saturate((x - rim.x) / (rim.y - rim.x));
    return from.w > 0 ? x : x * x * (3 - 2 * x);
}
[numthreads(8, 8, 1)]
void express(uint3 id : SV_DispatchThreadID)
{
    if (dead(id.xy)) return;
    int2 at = (int2)id.xy;
    RWTexture2DArray<float> cells = CELLS;
    // ---- the promoter first: where a gene is switched off, nothing more is asked of the cell
    float on = 1;
    [unroll] for (int w = 0; w < 3; w++)
        if (when[w].x >= 0) on *= smoothstep(0, 1, saturate((told((int)when[w].x, at) - when[w].y) / (when[w].z - when[w].y + (when[w].z == when[w].y ? 1e-6 : 0))));
    if (on <= 0 && slots.y < 0 && !(what.x == 13 && c.w > 0))
    {
        if (slots.x >= 0) cells[int3(at, slots.x)] = 0;
        return;
    }
    RWTexture2D<float4> lie = ResourceDescriptorHeap[SPARE + 1], face = ResourceDescriptorHeap[SPARE + 2];
    float4 here = lie[at];
    float fine = here.w;
    float3 p = (what.z == 0 ? here.xyz : float3(onSheet(at), 0)) - from.xyz;
    if (what.z == 2)                                                          // a coil laid round and round: along it, and out from the middle
    {
        float turn_ = atan2(here.z, here.x) / (2 * PI), s = length(here.xz) / more.w - turn_;
        p = float3((floor(s) + turn_ + 0.5) * turn_ * 2 * PI * more.w + floor(s) * 7.31, s * more.w, here.y);
    }
    if (what.z == 4) p = float3(abs(p.x - mm.x * 0.5), p.y, p.x > mm.x * 0.5 ? 7 : 0);                          // the sheet folded along its middle: both sides of a leaf
    if (what.z == 3) p = float3(here.x, 0, here.z) / max(length(here.xz), 1e-3) * more.w + float3(0, length(here.xz), 0);       // a fan: round the middle, and out from it
    float3 off = float3(grid.w * 37u % 1009u, grid.w * 91u % 1013u, grid.w * 53u % 997u) - 500;       // no two things are cut from one place
    if (what.x == 3 || what.x == 14 || what.z == 2) off = 0;
    p += off;
    if (tend.x >= 0 && (what.x >= 1 && what.x <= 6 || what.x == 14))
        p += told((int)tend.x, at) * tend.yzw;
    uint own = what.w * 64u;
    if (warp.x != 0)
    {
        float3 q = (p + (what.x == 3 ? grid.w * 17.3 : 0)) / max(warp.y, 1e-3);
        p += warp.x * float3(fbm(q, 3, 0.5, 0, 0, own + 50), fbm(q + 31.7, 3, 0.5, 0, 0, own + 54), what.z != 0 ? 0 : fbm(q + 77.1, 3, 0.5, 0, 0, own + 58));
    }
    if (warp.z != 0) { float s = sin(warp.z), k = cos(warp.z); p.xy = float2(k * p.x + s * p.y, k * p.y - s * p.x); }
    if (warp.w != 0) { float s = sin(warp.w), k = cos(warp.w); p.yz = float2(k * p.y + s * p.z, k * p.z - s * p.y); }
    float3 q = p / max(size.xyz, 1e-6);
    float rel = fine / max(min(size.x, min(size.y, size.z)), 1e-6);
    Made m = { 1, 0 };
    bool done = false;                                                       // whether its curve is drawn already
    switch (what.x)
    {
        case 0: m.x = 1; break;
        case 1: m.x = 0.5 + 0.5 * fbm(q, size.w, a.x, e.z, rel, own); break;
        case 2: m = cellsOf(q, rel, own); break;
        case 3: m = ringsOf(p, own); break;
        case 4: m = weaveOf(p, fine, own); break;
        case 5: m = strokesOf(p, fine, own); break;
        case 6: m = splitOf(p, own); break;
        case 14: m = bloomOf(p, face[at].xyz); break;
        case 15: m.x = outlined(at, here.xyz, fine); break;
        case 7: m.x = told(slots.z, at); break;                                // is: a signal again, through another curve
        case 8: m.x = soft(at, size.x, fine); break;                           // blur
        case 9: m.x = 0.5 + (told(slots.z, at) - soft(at, size.x, fine) + (slots.z != HEIGHT ? 0 : solid() ? proud(here.xyz, face[at].xyz, size.x) : bowed(at, here.xyz, face[at].xyz, size.x))) / (2 * size.y); break;   // stands: over 0.5 what is higher than all round it
        case 10:                                                               // run: what a signal leaves as it is carried down, or along `way`
        {
            if (solid())
            {
                // Uphill from neighbour to neighbour, and what is met there has come down here.
                int2 on_ = at;
                float gone = 0;
                m.x = told(slots.z, at);
                [loop] for (int j = 0; j < 40; j++)
                {
                    uint4 ring = ringOf(on_);
                    int2 best = on_;
                    float high_ = dot(rise.xyz, lie[on_].xyz), own_ = high_;
                    [unroll] for (int i = 0; i < 4; i++) { int2 n = cellAt(ring[i]); float h = dot(rise.xyz, lie[n].xyz) + 0.3 * fine * wave(lie[n].xyz / 6, own + 9); if (h > high_) { high_ = h; best = n; } }
                    if (all(best == on_)) break;
                    gone += length(lie[best].xyz - lie[on_].xyz);
                    on_ = best;
                    m.x = max(m.x, exp(-4 * gone / size.x) * told(slots.z, on_));
                }
                break;
            }
            float2 go;
            if (what.y == 1) go = float2(cos(b.y), sin(b.y));
            else
            {
                float3 du = lie[beside(at + int2(1, 0))].xyz - lie[beside(at - int2(1, 0))].xyz, dv = lie[beside(at + int2(0, 1))].xyz - lie[beside(at - int2(0, 1))].xyz;
                go = -float2(dot(rise.xyz, du) / max(length(du), 1e-6), dot(rise.xyz, dv) / max(length(dv), 1e-6));
            }
            float steep = saturate(length(go)), sum = 0, left = 1;
            float2 o = 0;
            float stride = size.x / 24;
            m.x = 0;
            [loop] for (int i = 0; i < 48 && steep > 0.02; i++)
            {
                float2 mm_ = onSheet(beside(at - (int2)round(o / fine)));
                m.x = max(m.x, left * told(slots.z, beside(at - (int2)round(o / fine))));
                float sway = b.w * wave(float3(mm_ / 9, 3), own + 9);
                float2 d = normalize(go + float2(-go.y, go.x) * sway + 1e-6);
                o += d * stride;
                left *= exp(-1.0 / (12 * steep));
            }
            break;
        }
        case 11: m.x = saturate(1 - cells[int3(at, FLOOD)]); break;            // spread: `flood` has been
        case 13:                                                               // grow: `turn` has been
            m = grownAt(at);
            if (c.x > 0 || c.w > 0 || what.y == FURROWS)
            {
                // Generation on generation, each with its share (c.y), as octaves of noise are. Furrows and cracks do not add up: the deeper one is
                // there. And each is as sharp for its width as the first, or the finer ones would drown in the slopes of the wider.
                const bool cut = what.y == CRACKS || what.y == FURROWS;
                float so_far = c.x > 0 ? told(slots.x, at) : 0;
                float2 to_ = curve.xy;
                float thin = 1;
                // A furrow finer than the maps is drawn as wide as they can show and as much shallower: its line broke into steps and boxes.
                if (what.y == FURROWS && to_.y > to_.x && to_.y - to_.x < 3.6 * rel) to_.x = max(to_.y - 3.6 * rel, 0), thin = (curve.y - curve.x) / (to_.y - to_.x);
                if (cut) m.x = shaped(m.x, to_) * thin, done = true;
                so_far = cut ? max(so_far, m.x * c.y) : so_far + (m.x - MEAN[what.y]) * c.y;
                if (c.w > 0) { cells[int3(at, slots.x)] = so_far; return; }
                m.x = cut ? so_far : MEAN[what.y] + so_far * c.z;
            }
            break;
    }
    // ---- how it is shaped, and how strongly it shows
    float x = m.x;
    // What is drawn keeps near a signal, or off it, as what grows does: finish wears off the tops of the grain first and stays in its furrows.
    if (what.x >= 1 && what.x <= 6 && slots.z >= 0) x += bed.z * told(slots.z, at);
    if (ripple.x > 0) x = 0.5 - 0.5 * cos(2 * PI * ripple.x * x);
    float2 rim = curve.xy;
    if (what.x == 1 && e.y > 0)                                              // a stain ends in grains, not in mist
    {
        float g = e.y * 1.5 * fbm(q * 6.3 + 19.1, 5, 0.74, 0, rel * 6.3, own + 30);
        if (rim.x == rim.y) x += 0.22 * g;
        else x += (rim.y - rim.x) * g, rim = lerp(rim, 0.5 * (rim.x + rim.y), 0.45 * saturate(e.y * 1.6));
    }
    if (!done) x = shaped(x, rim);
    // Marks finer than a cell are not seen one by one, only how much of it they cover: granite far off is one grey, not black and white dots.
    float identity = x;
    if (what.x == 7 && bed.w > 0)
    {
        // Integrate a smooth threshold over uniform piece IDs. The residual
        // contrast decays with linear pitch (inverse sqrt of the area sampled).
        float mid = 0.5 * (curve.x + curve.y);
        float mean = curve.x == curve.y ? 0.5 : curve.x < curve.y ? 1 - mid : mid;
        float ratio = max(0, fine / bed.w - 0.3);
        x = lerp(mean, x, rcp(1 + 1.6 * ratio));
    }
    if (what.x == 2 && rel > 0.3 && (what.y == 0 || what.y == 2))
    {
        float t = 0.5 * (curve.x + curve.y), over = curve.x == curve.y ? 0.5 : curve.x < curve.y ? 1 - t : t, one_ = saturate(1.6 - 2 * rel);
        if (what.y == 0) over *= 0.78 * saturate(a.w) * lerp(1, 0.2, a.z);
        x = lerp(saturate(over), x, one_), m.kin = lerp(0.5, m.kin, one_);
    }
    if (curve.w != 1) x = pow(saturate(x), curve.w);
    // Half covered is not a veil half as thick everywhere: it is grains and bare spots between them, as dust, soot, wear and damp lie. As much is
    // covered as before; only what picks a colour out of two is left smooth.
    if ((what.x == 1 && curve.x != curve.y || what.x == 7 || what.x == 9) && e.y > 0 && x > 0.004 && x < 0.996 && on > 0 && e.w != -3 && e.w != -5)
    {
        float least = min(size.x, min(size.y, size.z)), wide = min(1.7, least * 0.25), w = 0.03 + 0.30 * saturate(5 * x * (1 - x));
        float t = 0.5 + 0.5 * tanh(3.4 * fbm(p / (min(size.xyz / least, 8) * wide) + 11.3, 5, 0.80, 0, fine / wide, own + 36));
        x = lerp(x, smoothstep(-w, w, x - t), saturate(e.y * 1.5));
    }
    if (ripple.y > 0)                                                         // sheets on sheets, each with an edge of its own
    {
        float t = saturate(x) * ripple.y, i = min(floor(t), ripple.y - 1), f = t - i, up_ = smoothstep(0, 0.10, f);
        x = i > 0 ? (i - 1 + up_ + ripple.z * up_ * exp(-7 * f)) / max(ripple.y - 1, 1) : 0;
        m.kin = chance(int3((int)i, 3, 1), own + 40).x;
    }
    float much = x * on * curve.z;
    // ---- product
    if (slots.x >= 0) cells[int3(at, slots.x)] = (what.x == 2 && bed.w > 0 ? identity : x) * on;
    if (slots.y >= 0) cells[int3(at, slots.y)] = m.kin;
    float cover = saturate(much);
    if (more.z > -90) cells[int3(at, HEIGHT)] = lerp(cells[int3(at, HEIGHT)], more.z, cover);
    if (body.x > -90) cells[int3(at, HEIGHT)] += body.x * much;
    if (dye.w > 0)
    {
        // Two colours: another signal picks between them, or its own pattern (-3, -5), or the number of the piece (-2, -4). Where the pattern
        // itself is what differs (-3, -4) the dye covers all of it.
        float t = e.w >= 0 ? saturate(told((int)e.w, at)) : e.w == -3 || e.w == -5 ? saturate(x) : e.w < -1 ? m.kin : 0, dyed = e.w == -3 || e.w == -4 ? saturate(on * curve.z) : cover;
        [unroll] for (int k = 0; k < 3; k++)
        {
            float to = lerp(dye[k], dye2[k], t), was = cells[int3(at, COLOUR + k)];
            cells[int3(at, COLOUR + k)] = dye.w == 1 ? lerp(was, to, dyed) : was * lerp(1, to, dyed);
        }
    }
    const float given[8] = { body.y, body.z, body.w, skin.x, skin.y, skin.z, skin.w, more.x };
    [unroll] for (int g = 0; g < 8; g++)
        if (given[g] > -90) cells[int3(at, ROUGH + g)] = lerp(cells[int3(at, ROUGH + g)], given[g], cover);
    const float seldom[3] = { rare.x, rare.y, rare.z };
    [unroll] for (int f = 0; f < 3; f++)
        if (seldom[f] > -90) cells[int3(at, FILM + f)] = lerp(cells[int3(at, FILM + f)], seldom[f], cover);
    if (more.y > -90) cells[int3(at, HOLE)] = max(cells[int3(at, HOLE)], cover * more.y);
}

// Smaller copies of one signal, for what looks at a whole neighbourhood. mesh.w: the level written.
[numthreads(8, 8, 1)]
void shrink(uint3 id : SV_DispatchThreadID)
{
    RWTexture2D<float> to = ResourceDescriptorHeap[SPARE + 8 + mesh.w];
    uint2 s = max(grid.xy >> mesh.w, 1);
    if (any(id.xy >= s)) return;
    if (mesh.w == 0) { to[id.xy] = told(slots.z, id.xy); return; }
    RWTexture2D<float> from = ResourceDescriptorHeap[SPARE + 7 + mesh.w];
    uint2 a_ = id.xy * 2, b_ = min(a_ + 1, max(grid.xy >> (mesh.w - 1), 1) - 1);
    to[id.xy] = 0.25 * (from[a_] + from[uint2(b_.x, a_.y)] + from[uint2(a_.x, b_.y)] + from[b_]);
}

// Growth that creeps from where it began, fast through some ground and slow through other: rust under paint, lichen, moss, a stain in cloth.
// Every cell learns how long it took to arrive, from neighbours far at first and then nearer (jump flooding with a price for the way).
// mesh.w: cells to the neighbour asked; 0 plants the seeds.
[numthreads(8, 8, 1)]
void flood(uint3 id : SV_DispatchThreadID)
{
    if (dead(id.xy)) return;
    int2 at = (int2)id.xy;
    RWTexture2DArray<float> cells = CELLS;
    RWTexture2D<float4> lie = ResourceDescriptorHeap[SPARE + 1];
    int from = FLOOD + (what.y & 1), to = FLOOD + 1 - (what.y & 1);
    if (mesh.w == 0) { cells[int3(at, FLOOD)] = cells[int3(at, FLOOD + 1)] = told(slots.z, at) > 0.5 ? 0 : 1e6; return; }
    float t = cells[int3(at, from)];
    uint own = what.w * 64u;
    float3 p = lie[at].xyz;
    uint4 ring = solid() ? ringOf(at) : 0;
    [loop] for (int i = 0; i < (solid() ? 4 : 8); i++)
    {
        int j = i < 4 ? i : i + 1;
        int2 o = solid() ? cellAt(ring[i]) : beside(at + int2(j % 3 - 1, j / 3 - 1) * (int)mesh.w);
        float then = cells[int3(o, from)];
        if (then > 1e5) continue;
        float3 r = lie[o].xyz, half_ = 0.5 * (p + r);
        float slow = exp(e.y * 2.2 * fbm(half_ / max(size.x * 0.22, 1e-3), 4, 0.6, 0, 0, own));
        t = min(t, then + length(p - r) / size.x * slow / max(told(slots.w, at), 0.02));
    }
    cells[int3(at, to)] = t;
}

// ---- what is left of it all: maps for the eye, and the mesh itself moved
float3 grown(int2 at)                                    // `at` is a cell there is: `past` has seen to it
{
    RWTexture2DArray<float> cells = CELLS;
    RWTexture2D<float4> lie = ResourceDescriptorHeap[SPARE + 1], face = ResourceDescriptorHeap[SPARE + 2];
    return lie[at].xyz + face[at].xyz * cells[int3(at, HEIGHT)];
}
// From one cell to another. A flat piece that joins itself all round goes on past its border: the other side is the next cell there, not a piece away.
float3 apart(float3 d)
{
    if ((grid.z & 7) != 3) return d;
    float3 wide = high.xyz - low.xyz;
    return select(wide > 1, d - wide * round(d / max(wide, 1)), d);
}
float3 leaning(int2 at, int far)
{
    RWTexture2D<float4> face = ResourceDescriptorHeap[SPARE + 2];
    at = past(at, 0);
    float3 n = face[at].xyz;
    float3 m = cross(apart(grown(past(at, int2(far, 0))) - grown(past(at, int2(-far, 0)))), apart(grown(past(at, int2(0, far))) - grown(past(at, int2(0, -far)))));
    float l = length(m);
    if (l < 1e-9) return n;
    m /= l;
    if (dot(m, n) < 0) m = -m;
    return normalize(m + 0.02 * n);
}
// How much of the sky a cell sees over what stands round it. Only as far as the mesh is too coarse to cast the shadow itself.
float openAt(int2 at)
{
    RWTexture2D<float4> face = ResourceDescriptorHeap[SPARE + 2];
    float3 p = grown(at), n = face[at].xyz;
    float reach = solid() ? 2 : 1.5 * max(grid.x / max(mesh.y, 1), grid.y / max(mesh.z, 1)) + 1, sum = 0;
    [loop] for (int k = 0; k < (solid() ? 4 : 8); k++)
    {
        float2 d = float2(cos(k * PI / 4), sin(k * PI / 4));
        float steep = 0;
        const int far[5] = { 1, 2, 4, 7, 12 };
        [loop] for (int i = 0; i < 5 && far[i] <= reach; i++)
        {
            int2 o = solid() ? int2(k == 0 ? far[i] : k == 1 ? -far[i] : 0, k == 2 ? far[i] : k == 3 ? -far[i] : 0) : (int2)round(d * far[i]);
            float3 v = apart(grown(past(at, o)) - p);
            float up_ = dot(v, n);
            steep = max(steep, up_ / sqrt(max(dot(v, v) - up_ * up_, 1e-8)));
        }
        sum += 1 / (1 + steep * steep);
    }
    return sum / (solid() ? 4 : 8);
}
[numthreads(8, 8, 1)]
void ripen(uint3 id : SV_DispatchThreadID)
{
    if (dead(id.xy)) return;
    int2 at = (int2)id.xy;
    RWTexture2DArray<float> cells = CELLS;
    RWTexture2D<unorm float4> colour = ResourceDescriptorHeap[SPARE + 24], layer = ResourceDescriptorHeap[SPARE + 25], rest = ResourceDescriptorHeap[SPARE + 27], rare_ = ResourceDescriptorHeap[SPARE + 28];
    RWTexture2D<snorm float4> lean = ResourceDescriptorHeap[SPARE + 26];
    float v[16];
    [unroll] for (int i = 0; i < 16; i++) v[i] = cells[int3(at, i)];
    colour[at] = float4(sqrt(saturate(float3(v[1], v[2], v[3]))), v[ROUGH]);
    layer[at] = float4(v[METAL], v[COAT], v[COAT_ROUGH], v[FUZZ]);
    lean[at] = float4(leaning(at, 1), v[SOFT]);
    rest[at] = float4(v[THROUGH], 0.5 + 0.5 * v[BRUSHED], v[HOLE], saturate(0.5 + v[HEIGHT] / 8));
    rare_[at] = float4(openAt(at), v[FILM] / 1200, sqrt(saturate(v[GLOW] / 50)), sqrt(saturate(v[DEEP] / 30)));
}
[numthreads(8, 8, 1)]
void smaller(uint3 id : SV_DispatchThreadID)
{
    uint2 s = max(grid.xy >> mesh.w, 1), before = max(grid.xy >> (mesh.w - 1), 1);
    if (any(id.xy >= s)) return;
    uint2 a_ = id.xy * 2, b_ = min(a_ + 1, before - 1);
    [unroll] for (uint k = 0; k < 5; k++)
    {
        if (k == 2)
        {
            RWTexture2D<snorm float4> f = ResourceDescriptorHeap[SPARE + 24 + 5 * (mesh.w - 1) + 2], t = ResourceDescriptorHeap[SPARE + 24 + 5 * mesh.w + 2];
            t[id.xy] = 0.25 * (f[a_] + f[uint2(b_.x, a_.y)] + f[uint2(a_.x, b_.y)] + f[b_]);
        }
        else
        {
            RWTexture2D<unorm float4> f = ResourceDescriptorHeap[SPARE + 24 + 5 * (mesh.w - 1) + k], t = ResourceDescriptorHeap[SPARE + 24 + 5 * mesh.w + k];
            float4 a = f[a_], b = f[uint2(b_.x, a_.y)], c = f[uint2(a_.x, b_.y)], e = f[b_], sum = 0.25 * (a + b + c + e);
            // Colours are kept as roots. Light adds up, roots do not: a wall of black and white stones went darker with every step back from it.
            if (k == 0) sum.rgb = sqrt(0.25 * (a.rgb * a.rgb + b.rgb * b.rgb + c.rgb * c.rgb + e.rgb * e.rgb));
            t[id.xy] = sum;
        }
    }
}
[numthreads(8, 8, 1)]
void raise(uint3 id : SV_DispatchThreadID)
{
    RWStructuredBuffer<Vertex> v = ResourceDescriptorHeap[SPARE + 4];
    if (solid())
    {
        if (dead(id.xy)) return;
        uint k = mesh.x + id.y * grid.x + id.x;
        Vertex o = v[k];
        o.pos = grown(id.xy) * 0.001;
        o.normal = oct(leaning(id.xy, 1));
        v[k] = o;
        return;
    }
    if (any(id.xy > mesh.yz)) return;
    int2 far = max((int2)(grid.xy / mesh.yz), 1);
    int2 at = (int2)(float2(id.xy) / mesh.yz * grid.xy);
    uint i = mesh.x + id.x * (mesh.z + 1) + id.y;
    float3 p = 0.25 * (grown(beside(at)) + grown(beside(at - int2(1, 0))) + grown(beside(at - int2(0, 1))) + grown(beside(at - 1)));
    // The outermost cells lie half a cell inside the sheet: what is added there is the height alone, so that neighbours still meet.
    RWTexture2D<float4> lie = ResourceDescriptorHeap[SPARE + 1];
    float3 q = 0.25 * (lie[beside(at)].xyz + lie[beside(at - int2(1, 0))].xyz + lie[beside(at - int2(0, 1))].xyz + lie[beside(at - 1)].xyz);
    Vertex m = v[i];
    m.pos += (p - q) * 0.001;
    m.normal = oct(leaning(at, max(far.x, 1)));
    AllMemoryBarrierWithGroupSync();
    v[i] = m;
}

// What stands on a surface rather than in it: moss, fibres, splinters, crumbs, scales. Every place on a loose grid asks the genes whether
// one grows here, and where to; the thing itself is an instance of a small mesh. mesh: the first of them, and how many across and down.
[numthreads(8, 8, 1)]
void sow(uint3 id : SV_DispatchThreadID)
{
    if (any(id.xy >= mesh.yz)) return;
    RWByteAddressBuffer sown = ResourceDescriptorHeap[SPARE + 5];
    RWTexture2DArray<float> cells = CELLS;
    RWTexture2D<float4> lie = ResourceDescriptorHeap[SPARE + 1];
    uint to = (mesh.x + id.x * mesh.z + id.y) * 64, own = what.w * 64u + grid.w * 7717u;
    int3 at_ = int3(id.xy, 0);
    float3 k = chance(at_, own), l = chance(at_, own + 1), o = chance(at_, own + 2);
    int2 at = min((int2)((id.xy + k.xy) / float2(mesh.yz) * grid.xy), (int2)grid.xy - 1);
    if (solid()) at = cellAt(min((uint)(k.x * asuint(mm.z)), asuint(mm.z) - 1));
    float on = 1;
    if (combed())
    {
        // A coat is as thick everywhere: every cell is asked in its turn and answers by how much skin it has, not by chance.
        uint i = id.x * mesh.z + id.y;
        float each = (float)asuint(mm.z) / (mesh.y * mesh.z);
        uint cell = min((uint)((i + 0.5) * each), asuint(mm.z) - 1);
        at = cellAt(cell);
        l.x = frac(chance(int3(at, 1), own + 4).x + (i - floor(cell / each)) * 0.618034);
        uint4 r = ringOf(at);
        float skin = 0.25 * length(cross(grown(cellAt(r.x)) - grown(cellAt(r.y)), grown(cellAt(r.z)) - grown(cellAt(r.w))));
        on = markOf(at).w ? 0 : saturate(skin / (1.6 * mm.y * mm.y));
    }
    [unroll] for (int w = 0; w < 3; w++)
        if (when[w].x >= 0) on *= smoothstep(0, 1, saturate((told((int)when[w].x, at) - when[w].y) / (when[w].z - when[w].y + (when[w].z == when[w].y ? 1e-6 : 0))));
    float long_ = combed() ? max(2 * told(76, at), 0.08) : 1;                // half of what a mark can say is as long as it was drawn
    if (c.z > 0) on *= min(1, sq(c.z / long_));
    if (l.x >= on * curve.z || cells[int3(at, HOLE)] > 0.5) { sown.Store(to + 48, 0); return; }
    float3 n = leaning(at, solid() ? 1 : 2), v = solid() ? float3(0, 0.01, 1) : lie[beside(at + int2(0, 1))].xyz - lie[beside(at - int2(0, 1))].xyz;
    if (combed()) v = unoct(markOf(at).x);
    v = normalize(v - n * dot(n, v) + 1e-6);
    float3 u = cross(v, n), way_ = cos(b.y) * v + sin(b.y) * u;
    float turn_ = l.z * 2 * PI, spin = o.x * 2 * PI, lay = c.y;
    float3 y = normalize(n * cos(lay) + way_ * sin(lay) + b.z * sqrt(l.y) * (cos(turn_) * v + sin(turn_) * u) + rise.xyz * e.y);
    float3 f = lay > 0 ? way_ + (o.y - 0.5) * b.z * u : cos(spin) * v + sin(spin) * u;
    f = normalize(f - y * dot(f, y) + 1e-6);
    float3 x = cross(y, f), p = grown(at) - n * body.x;
    // Not only on the corners of a solid's net, but anywhere between them.
    if (solid()) { float3 j = chance(at_, own + 3) - 0.5; p += (u * j.x + v * j.y) * mm.y; }
    p *= 0.001;
    float big = lerp(a.x, a.y, pow(o.z, e.x)) * (c.z > 0 ? long_ : 0.55 + 0.45 * on);
    sown.Store4(to, asuint(float4(x.x * big, y.x * big, f.x * big, p.x)));
    sown.Store4(to + 16, asuint(float4(x.y * big, y.y * big, f.y * big, p.y)));
    sown.Store4(to + 32, asuint(float4(x.z * big, y.z * big, f.z * big, p.z)));
    sown.Store(to + 48, 1);
    sown.Store3(to + 52, asuint(float3(cells[int3(at, COLOUR)], cells[int3(at, COLOUR + 1)], cells[int3(at, COLOUR + 2)])));
}

// Smoke: puffs of it in still air, and every place in the box then asked where the eddies carried its air from. Nothing is worn away on the way,
// so the thinnest wisps stay sharp (Bridson, Hourihan and Nordenstam 2007). grid: how many places each way; size: the box, mm; a: how many
// puffs, how wide the largest eddy is, how far the air was carried, how much finer eddies tear; b: 1 if it rises from one point, how ragged.
float3 eddy(float3 p, uint own)
{
    const float h = 0.08;
    float3 g[3];
    [unroll] for (int i = 0; i < 3; i++)
    {
        float3 o = float3(i == 0, i == 1, i == 2) * h;
        g[i] = float3(wave(p + o, own) - wave(p - o, own), wave(p + o + 31, own + 1) - wave(p - o + 31, own + 1), wave(p + o + 67, own + 2) - wave(p - o + 67, own + 2)) / (2 * h);
    }
    return float3(g[1].z - g[2].y, g[2].x - g[0].z, g[0].y - g[1].x);
}
[numthreads(4, 4, 4)]
void drift(uint3 id : SV_DispatchThreadID)
{
    id.z += mesh.x;                                       // a few layers a job
    if (any(id >= grid.xyz)) return;
    RWTexture3D<unorm float4> smoke = ResourceDescriptorHeap[SPARE + 21];
    float3 box = size.xyz, p = ((id + 0.5) / grid.xyz - float3(0.5, 0, 0.5)) * box, was = p;
    uint own = grid.w * 911u;
    float fade = 1;
    {
        float3 e = min((id + 0.5) / grid.xyz, 1 - (id + 0.5) / grid.xyz) * box;
        fade = saturate(min(e.x, min(e.y, e.z)) / (0.06 * min(box.x, min(box.y, box.z))));
    }
    const int steps = 36;
    [loop] for (int i = 0; i < steps; i++)
    {
        float t = i / (float)steps, amount = a.z / steps * (b.x > 0 ? 0.25 + p.y / box.y * 1.6 : 1);
        float3 v = eddy(p / a.y + float3(0, 0.4 * t, 0), own);
        v += a.w * eddy(p / (a.y * 0.42) + float3(5, 1.1 * t, 0), own + 7) * 0.62;
        v += a.w * eddy(p / (a.y * 0.17) + float3(9, 2.3 * t, 0), own + 13) * 0.34;
        p -= v * amount * 0.5;
    }
    float full = 0, warm = 0, all = 0;
    int many = (int)a.x;
    [loop] for (int j = 0; j < many; j++)
    {
        float3 k = chance(int3(j, 3, 1), own), l = chance(int3(j, 5, 2), own);
        float3 mid, r;
        if (b.x > 0)
        {
            float up_ = (j + 0.5) / many;                                      // a plume: it widens as it climbs
            mid = float3((k.x - 0.5) * 0.35 * up_ * box.x, up_ * 0.86 * box.y, (k.z - 0.5) * 0.35 * up_ * box.z);
            r = lerp(0.045, 0.24, up_) * box * (0.7 + 0.5 * l.x) * float3(1, 0.8, 1);
        }
        else
        {
            float turn_ = k.x * 2 * PI, out_ = sqrt(k.y);
            mid = float3(cos(turn_) * out_ * 0.27, 0.20 + 0.40 * k.z * (1.1 - out_), sin(turn_) * out_ * 0.27) * box;
            r = (0.13 + 0.12 * l.x * l.x) * box * float3(1, 1.05, 1);
        }
        float3 q = (p - mid) / r;
        float x = saturate(1 - dot(q, q));
        full += x * x * (1 - 0.6 * (b.x > 0 ? (j + 0.5) / many : 0));
        warm += x * l.y, all += x;
    }
    float torn = 0.5 + 0.5 * fbm(was / (a.y * 0.55) + 3, 5, 0.6, 0, 0, own + 31);
    full = saturate((full - b.y * torn * 0.55) / (1 - 0.35 * b.y)) * fade;
    float side = saturate((all > 0 ? warm / all : 0.5) * 1.7 - 0.35 + 0.5 * (torn - 0.5));
    smoke[id] = float4(sqrt(lerp(dye.rgb, dye2.rgb, side)), full);
}
