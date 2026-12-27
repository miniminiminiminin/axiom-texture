// Patterns nobody drew: every cell looks at its eight neighbours, turn after turn, until lines, spots, a net, furrows or cracks stand (process `grow`).
// Included by cell.hlsl, whose Gene, chance, told and ringOf it uses.
//
// Lines, spots and net are one rule, Swift and Hohenberg's: du/dt = r u - (1 + L)^2 u + q u^2 - u^3, the same skin/genome.py grows pores and
// ridges with. What is as wide as the pattern wants grows, all else dies, and neighbours settle among themselves who gives way. q above 0 makes
// spots, 0 lines, below 0 a net. Its neighbours stand a quarter of a pattern away, not one cell: so a pattern ten times as wide takes as many turns,
// and one that widens or turns from place to place is the same rule on a stretched ground. What falls between neighbours that far apart they cannot
// see, and it would grow too; so every other turn each cell also gives way to what is nearer (`calm`).
//
// A sheet has a bed of its own for it, five to eight cells to a pattern, whatever the maps' cells are. On a solid the bed is the corners of its net; each
// walks once to where its eight neighbours should be and weighs whom it found by where they really are, so uneven corners do not bend the pattern:
// it comes out as wide as on a sheet to 1.5 %, and 3 to 9 % off where every neighbour is taken to stand in its place (stage.rs measures it).
//
// Cracks are another rule on the same bed: what dries wants to shrink, holds on to the ground under it and to its neighbours, and tears where it is
// pulled hardest. A crack relieves what lies beside it and loads what lies ahead, so it runs on, and a young one meets an old one square.

static const uint BED = SPARE + 76;                   // two pictures of the bed, as they are written; + 2: as they are sampled; + 4, + 5: how each cell's neighbours lie, and its own rule; + 6: a solid's neighbours; + 7: which piece a cell belongs to, + 8: what it is about to be
static const float REACH = 4, C = 0.5, DT = 0.5;  // neighbours to a pattern; 1 / (2 - 2 cos(2 pi / REACH)), so that the pattern comes out as wide as asked; a turn
static const uint LINES = 0, SPOTS = 1, NET = 2, CRACKS = 3, FURROWS = 4;
static const int2 ROUND[8] = { int2(1, 0), int2(-1, 0), int2(0, 1), int2(0, -1), int2(1, 1), int2(-1, -1), int2(1, -1), int2(-1, 1) };

float normal_(int3 at, uint own) { float3 k = chance(at, own); return sqrt(-2 * log(max(k.x, 1e-6))) * cos(2 * PI * k.y); }

// What a signal says at a cell of the bed, over all the maps' cells it covers.
float felt(int slot, int2 id)
{
    if (solid()) { uint4 k = ringOf(id); return 0.4 * told(slot, id) + 0.15 * (told(slot, cellAt(k.x)) + told(slot, cellAt(k.y)) + told(slot, cellAt(k.z)) + told(slot, cellAt(k.w))); }
    float2 many = float2(grid.xy) / bed.xy;
    int2 n = clamp((int2)ceil(many), 1, 4);
    float sum = 0;
    [loop] for (int i = 0; i < n.x * n.y; i++) sum += told(slot, min((int2)((id + (float2(i % n.x, i / n.x) + 0.5) / n) * many), (int2)grid.xy - 1));
    return sum / (n.x * n.y);
}
int2 besideBed(int2 at)
{
    int2 s = (int2)bed.xy;
    at.x = grid.z & 1 ? (at.x % s.x + s.x) % s.x : clamp(at.x, 0, s.x - 1);
    at.y = grid.z & 2 ? (at.y % s.y + s.y) % s.y : clamp(at.y, 0, s.y - 1);
    return at;
}
// A cell as one number, and back.
float numbered(int2 at) { return at.y * (int)bed.x + at.x; }
int2 whoseCell(float n) { return int2((int)n % (int)bed.x, (int)n / (int)bed.x); }
// Along the net to the corner nearest a place.
int2 walk(int2 on, float3 to)
{
    RWTexture2D<float4> lie = ResourceDescriptorHeap[SPARE + 1];
    float best = distance(lie[on].xyz, to);
    [loop] for (int i = 0; i < 64; i++)
    {
        uint4 ring = ringOf(on);
        int2 next = on;
        [unroll] for (int k = 0; k < 4; k++) { int2 n = cellAt(ring[k]); float d = distance(lie[n].xyz, to); if (d < best) { best = d; next = n; } }
        if (all(next == on)) break;
        on = next;
    }
    return on;
}
// Least weights with which eight neighbours at `at` (in steps of the pattern) say what lies round a cell as if they stood where they should:
// their middle in the middle, and as much curvature each way. Edges weigh eight times a corner, as in the square stencil.
void weigh(float2 at[8], out float w[8])
{
    float m[5][6];
    [unroll] for (int i = 0; i < 5; i++) [unroll] for (int j = 0; j < 6; j++) m[i][j] = 0;
    float row[8][5];
    [unroll] for (int k = 0; k < 8; k++)
    {
        float x = at[k].x, y = at[k].y, g = k < 4 ? 1 : 0.125;
        row[k][0] = x, row[k][1] = y, row[k][2] = x * x, row[k][3] = x * y, row[k][4] = y * y;
        [unroll] for (int i = 0; i < 5; i++) [unroll] for (int j = 0; j < 5; j++) m[i][j] += g * row[k][i] * row[k][j];
    }
    [unroll] for (int d = 0; d < 5; d++) m[d][d] += 1e-3;
    m[2][5] = m[4][5] = 2;
    [unroll] for (int p = 0; p < 5; p++)
    {
        float over = 1 / m[p][p];
        [unroll] for (int j = 0; j < 6; j++) m[p][j] *= over;
        [unroll] for (int i = 0; i < 5; i++) if (i != p) { float by = m[i][p]; [unroll] for (int j = 0; j < 6; j++) m[i][j] -= by * m[p][j]; }
    }
    float all_ = 0;
    [unroll] for (int e = 0; e < 8; e++)
    {
        w[e] = 0;
        [unroll] for (int i = 0; i < 5; i++) w[e] += m[i][5] * row[e][i];
        w[e] *= e < 4 ? 1 : 0.125;
        all_ += abs(w[e]);
    }
    [unroll] for (int f = 0; f < 8; f++) w[f] *= min(1, 5 / max(all_, 1e-6));      // one that found nobody where it looked must not shout
}

// Every cell of the bed learns how wide the pattern is here, which way it lies and how gladly it grows; and is given the noise all of it comes from.
[numthreads(8, 8, 1)]
void plant(uint3 id : SV_DispatchThreadID)
{
    if (any(id.xy >= (uint2)bed.xy) || solid() && dead(id.xy)) return;
    int2 at = (int2)id.xy;
    RWTexture2D<float> now = ResourceDescriptorHeap[BED], then = ResourceDescriptorHeap[BED + 1];
    RWTexture2D<float4> lies = ResourceDescriptorHeap[BED + 4], rule = ResourceDescriptorHeap[BED + 5];
    RWTexture2D<float4> lie = ResourceDescriptorHeap[SPARE + 1], face = ResourceDescriptorHeap[SPARE + 2];
    uint own = what.w * 64u + grid.w * 7717u;
    int k_ = (int)c.x;                                                        // which generation: each is half as wide as the last, and lies as the first does
    float kept_ = exp2(c.x);
    float2 cell = mm.xy / bed.xy;
    float3 p = solid() ? lie[at].xyz : float3((at + 0.5) * cell, 0);
    float least = min(size.x, size.y);
    // Size: some are born larger than others, in neighbourhoods and one by one, and a signal may say so.
    float big = exp2(a.z * (1.1 * wave(p / (4.3 * least * kept_) + 3.7, own + 40) + 0.7 * wave(p / (1.6 * least) + 9.1 + 5.3 * k_, own + 41)));
    if (tend.x >= 0) big *= lerp(1, tend.y, saturate(felt((int)tend.x, at)));
    // Way: as told, as far from it as `loose` lets, or as another signal runs.
    float ang = b.y + b.z * PI * wave(p / (5.1 * size.y * kept_) + 21.3, own + 42);
    float3 n = solid() ? face[at].xyz : float3(0, 0, 1), u, v;
    if (solid()) { float3 up_ = combed() ? unoct(markOf(at).x) : cross(rise.xyz, n); if (dot(up_, up_) < 1e-4) up_ = cross(n, abs(n.x) < 0.7 ? float3(1, 0, 0) : float3(0, 0, 1)); u = normalize(up_ - n * dot(n, up_)); v = cross(n, u); }
    else { u = float3(1, 0, 0); v = float3(0, 1, 0); }
    float2 way_ = float2(cos(ang), sin(ang));
    if (tend.z >= 0)
    {
        int slot = (int)tend.z;
        float far = 0.5 * least;
        float2 slope;
        if (solid()) slope = float2(felt(slot, walk(at, p + u * far)) - felt(slot, walk(at, p - u * far)), felt(slot, walk(at, p + v * far)) - felt(slot, walk(at, p - v * far)));
        else { int2 o = max((int2)round(far / cell), 1); slope = float2(felt(slot, besideBed(at + int2(o.x, 0))) - felt(slot, besideBed(at - int2(o.x, 0))), felt(slot, besideBed(at + int2(0, o.y))) - felt(slot, besideBed(at - int2(0, o.y)))); }
        float steep = length(slope);
        if (steep > 1e-4)
        {
            float2 led = slope / steep;
            if (tend.w == 0) led = float2(-led.y, led.x);
            if (dot(led, way_) < 0) led = -led;
            way_ = normalize(lerp(way_, led, saturate(steep * 6)) + 1e-6);
        }
    }
    float grows = 1;
    [unroll] for (int k0 = 0; k0 < 3; k0++)
        if (when[k0].x >= 0) grows *= smoothstep(0, 1, saturate((felt((int)when[k0].x, at) - when[k0].y) / (when[k0].z - when[k0].y + (when[k0].z == when[k0].y ? 1e-6 : 0))));
    float pull = slots.z >= 0 ? bed.z * felt(slots.z, at) : 0;
    if (what.y == CRACKS)
    {
        // How firmly it holds on to the ground says how far a crack relieves it, and so how wide a plate comes to be. No place is quite as strong.
        float hold = sq(1.1 * max(cell.x, cell.y) / (size.x * big));
        rule[at] = lies[at] = float4(0, 0, hold, 0);
        now[at] = max(1 + a.y * (0.06 * normal_(int3(at, 2), own + 45) + 0.18 * wave(p / size.x + 2.9, own + 46)) - 2 * pull, 0.2) + 9 * (1 - grows);
        then[at] = 0;
        return;
    }
    float2 far_ = float2(size.y, size.x) * big / REACH;                       // one step along it and one across, mm
    if (solid())
    {
        float3 along = u * way_.x + v * way_.y, across_ = cross(n, along);
        RWByteAddressBuffer known = ResourceDescriptorHeap[BED + 6];
        float2 found[8];
        float w[8];
        uint4 who[2];
        [loop] for (int k = 0; k < 8; k++)
        {
            float3 o = along * ROUND[k].x * far_.x + across_ * ROUND[k].y * far_.y;
            int2 there = walk(at, p + o);
            float3 d = lie[there].xyz - p;
            float flat_ = length(d - n * dot(n, d));
            d = (d - n * dot(n, d)) * (flat_ > 1e-6 ? length(d) / flat_ : 1);        // over a bend it is as far as it is to walk
            found[k] = float2(dot(d, along) / far_.x, dot(d, across_) / far_.y);
            who[k / 4][k % 4] = there.y * grid.x + there.x;
        }
        weigh(found, w);
        uint to = (at.y * grid.x + at.x) * 80;
        known.Store4(to, who[0]), known.Store4(to + 16, who[1]);
        uint4 half_way;
        [loop] for (int h = 0; h < 4; h++) { int2 there = walk(at, p + 0.5 * (along * ROUND[h].x * far_.x + across_ * ROUND[h].y * far_.y)); half_way[h] = there.y * grid.x + there.x; }
        known.Store4(to + 64, half_way);
        known.Store4(to + 32, asuint(float4(w[0], w[1], w[2], w[3]))), known.Store4(to + 48, asuint(float4(w[4], w[5], w[6], w[7])));
    }
    else lies[at] = float4(way_ * far_.x, float2(-way_.y, way_.x) * far_.y) / float4(mm.xy, mm.xy);
    uint kind = what.y;
    // Where it may not grow it dies away. Nowhere is ground quite alike, and so no row stays straight for long.
    if (solid()) lies[at] = float4(u * way_.x + v * way_.y, far_.x);
    rule[at] = float4(kind == SPOTS || kind == FURROWS ? 1.25 : kind == NET ? -1.25 : 0, lerp(-0.7, 0.3, grows), pull + 0.05 * a.y * wave(p / least + 5.5 + 5.3 * k_, own + 43), far_.y);
    now[at] = 0.14 * normal_(int3(at, 1 + 8 * k_), own + 44);
    then[at] = 0;
}

#define SEE(o) (from.SampleLevel(round_, held(uv + (o)), 0))
#define held(p) float2(grid.z & 1 ? (p).x : clamp((p).x, 0.5 / bed.x, 1 - 0.5 / bed.x), grid.z & 2 ? (p).y : clamp((p).y, 0.5 / bed.y, 1 - 0.5 / bed.y))
// What stands nearer than its neighbours do, on one level after another down to the next cell. y: how much each cell gives way to it.
float2 calm(Texture2D<float> from, int2 at, uint t)
{
    if (solid())
    {
        uint4 near_ = t & 1 ? ringOf(at) : (uint4)0;
        if (!(t & 1)) { RWByteAddressBuffer known = ResourceDescriptorHeap[BED + 6]; near_ = known.Load4((at.y * grid.x + at.x) * 80 + 64); }
        return float2((from[cellAt(near_.x)] + from[cellAt(near_.y)] + from[cellAt(near_.z)] + from[cellAt(near_.w)]) / 4, 0.6);
    }
    RWTexture2D<float4> lies = ResourceDescriptorHeap[BED + 4];
    float4 l = lies[at];
    float2 uv = (at + 0.5) / bed.xy;
    uint levels = (uint)clamp(ceil(log2(max(length(l.xy * bed.xy), length(l.zw * bed.xy))) - 0.2), 1, 4);
    l *= exp2(-1.0 - t % levels);
    return float2((SEE(l.xy) + SEE(-l.xy) + SEE(l.zw) + SEE(-l.zw)) / 4, levels == 1 ? 0.45 : 0.7);
}

// Half a turn. mesh.w & 1: 0 what each cell sees round it, 1 that seen once more, and what comes of it; & 2: which picture holds the pattern now;
// & 4: it calms instead, over into the other picture, for the mesh.w >> 3rd time.
[numthreads(8, 8, 1)]
void turn(uint3 id : SV_DispatchThreadID)
{
    if (any(id.xy >= (uint2)bed.xy) || solid() && dead(id.xy)) return;
    int2 at = (int2)id.xy;
    uint half_ = mesh.w & 1, reads = half_ ^ (mesh.w >> 1 & 1);
    Texture2D<float> from = ResourceDescriptorHeap[BED + 2 + reads];
    RWTexture2D<float> to = ResourceDescriptorHeap[BED + 1 - reads];
    float here = from[at], round_about = 0;
    if (mesh.w & 4) { float2 near_ = calm(from, at, mesh.w >> 3); to[at] = lerp(here, near_.x, near_.y); return; }
    if (solid())
    {
        RWByteAddressBuffer known = ResourceDescriptorHeap[BED + 6];
        uint k = (at.y * grid.x + at.x) * 80;
        uint4 a_ = known.Load4(k), b_ = known.Load4(k + 16);
        float4 wa = asfloat(known.Load4(k + 32)), wb = asfloat(known.Load4(k + 48));
        round_about = dot(wa, float4(from[cellAt(a_.x)], from[cellAt(a_.y)], from[cellAt(a_.z)], from[cellAt(a_.w)]) - here)
                    + dot(wb, float4(from[cellAt(b_.x)], from[cellAt(b_.y)], from[cellAt(b_.z)], from[cellAt(b_.w)]) - here);
    }
    else
    {
        RWTexture2D<float4> lies = ResourceDescriptorHeap[BED + 4];
        float2 uv = (at + 0.5) / bed.xy;
        float4 l = lies[at];
        round_about = (4 * (SEE(l.xy) + SEE(-l.xy) + SEE(l.zw) + SEE(-l.zw)) + SEE(l.xy + l.zw) + SEE(-l.xy - l.zw) + SEE(l.xy - l.zw) + SEE(l.zw - l.xy) - 20 * here) / 6;
    }
    float seen = here + C * round_about;
    if (half_ == 0) { to[at] = seen; return; }
    RWTexture2D<float4> rule = ResourceDescriptorHeap[BED + 5];
    float4 r = rule[at];
    float x = to[at];
    // Out of the noise the width asked for comes up fast; once it stands, slowly, so that neighbours can settle among themselves who gives way.
    // (What makes spots of it is raised as its root, or they would come up as worms.)
    if (r.y > 0) { float young = 1 + 2 * saturate(2 - 8 * ::from.w); r.y *= young, r.x *= sqrt(young); }
    // Spots crowd at first and run together; as their growth fades they let go of each other and round off.
    if (r.x != 0) r.y -= 0.55 * ::from.w;
    to[at] = clamp((x + DT * (r.y * x - seen + r.x * x * x + r.z)) / (1 + DT * x * x), -2, 2);
}

// Drying, on a sheet. Of every cell: how far it has been drawn aside, how firmly it holds to the ground, and when it tore (0: whole, 1: first of
// all). mesh.w: which of the two pictures holds that now, + 2 it gives way to its pull, + 4 it is asked how much too hard it is pulled, + 6 it tears.
// bed.z: how much it would have shrunk by now if nothing held it, in what one of middling strength can bear.
#define TORN(o) (from[besideBed(at + (o))].w > 0)
[numthreads(8, 8, 1)]
void dry(uint3 id : SV_DispatchThreadID)
{
    if (any(id.xy >= (uint2)bed.xy)) return;
    int2 at = (int2)id.xy;
    uint side = mesh.w & 1, does = mesh.w >> 1;
    RWTexture2D<float4> from = ResourceDescriptorHeap[BED + 4 + side], to = ResourceDescriptorHeap[BED + 5 - side];
    RWTexture2D<float> firm = ResourceDescriptorHeap[BED], over = ResourceDescriptorHeap[BED + 1];
    float4 here = from[at];
    if (does == 3)
    {
        // Only where it is pulled hardest of all round it, so that a crack is a line and runs on from its end.
        float x = over[at];
        if (x <= 0) return;
        [unroll] for (int k = 0; k < 8; k++) if (over[besideBed(at + ROUND[k])] > x) return;
        // One goes on from its end, or two meet here; beside a crack that already runs by there is nothing left to tear.
        static const int2 ABOUT[8] = { int2(1, 0), int2(1, 1), int2(0, 1), int2(-1, 1), int2(-1, 0), int2(-1, -1), int2(0, -1), int2(1, -1) };
        uint many = 0, ends = 0;
        bool last = TORN(ABOUT[7]);
        [unroll] for (int j = 0; j < 8; j++) { bool is = TORN(ABOUT[j]); many += is; ends += is && !last; last = is; }
        if (many > 4 || ends < 2 && many > 2) return;
        from[at] = float4(0, 0, here.z, ::from.w);
        return;
    }
    if (here.w > 0) { if (does == 1) to[at] = here; else over[at] = 0; return; }
    bool gone[4];
    [unroll] for (int e = 0; e < 4; e++) gone[e] = TORN(ROUND[e]);
    float2 force = 0;
    float3 stiff = float3(1, 1, 0) * 3.9 * here.z;                           // xx, yy, xy: how hard it is to move, with what still holds it
    float pulled[4] = { 0, 0, 0, 0 };
    [loop] for (int i = 0; i < 8; i++)
    {
        int2 o = ROUND[i];
        int2 there = besideBed(at + o);
        if (grid.z != 3 && all(there == at)) continue;
        float4 n = from[there];
        // A slanting tie is cut too when the crack goes through between its ends.
        if (n.w > 0 || i > 3 && gone[o.x > 0 ? 0 : 1] && gone[o.y > 0 ? 2 : 3]) continue;
        float l = i < 4 ? 1 : 1.41421356, g = i < 4 ? 1 : 0.5;
        float2 e_ = o / l, d = n.xy - here.xy;
        float drawn = dot(e_, d);
        force += g * (e_ * (drawn + bed.z * l) + 0.3 * (d - e_ * drawn));
        stiff += g * float3(0.3 + 0.7 * e_.x * e_.x, 0.3 + 0.7 * e_.y * e_.y, 0.7 * e_.x * e_.y);
        pulled[i / 2] += 0.5 * (drawn / l + bed.z);
    }
    force -= 3.9 * here.z * here.xy;
    if (does == 1) { to[at] = float4(here.xy + 0.85 * float2(stiff.y * force.x - stiff.z * force.y, stiff.x * force.y - stiff.z * force.x) / (stiff.x * stiff.y - stiff.z * stiff.z), here.zw); return; }
    // The hardest pull of all ways, not of the four that were asked, or cracks would run by the rows of the bed.
    float slant = 0.5 * (pulled[2] - pulled[3]);
    over[at] = 0.5 * (pulled[0] + pulled[1]) + sqrt(sq(0.5 * (pulled[0] - pulled[1])) + slant * slant) - firm[at];
}
// How far it is to the nearest crack, in what is left open of it there, mm: along the line from each torn cell to the next one.
float crackAt(int2 at)
{
    RWTexture2D<float4> torn = ResourceDescriptorHeap[BED + 4];
    float2 cell = mm.xy / bed.xy, p = (at + 0.5) / grid.xy * mm.xy;
    float least = size.x;
    uint own = what.w * 64u;
    // No crack is as smooth as the ground it runs through is coarse.
    float3 q = float3(p, 0) / least;
    p += least * (0.035 * float2(fbm(q * 5, 5, 0.6, 0, 0, own + 50), fbm(q * 5 + 31.7, 5, 0.6, 0, 0, own + 54)));
    int2 mid = (int2)floor(p / cell);
    float best = 1e9;
    [loop] for (int i = 0; i < 25; i++)
    {
        int2 c = mid + int2(i % 5, i / 5) - 2;
        float w = torn[besideBed(c)].w;
        if (w <= 0) continue;
        float2 s = (c + 0.5 + 0.55 * (chance(int3(besideBed(c), 3), own).xy - 0.5)) * cell;
        float wide_ = b.x * lerp(0.35, 1, w), near_ = 1e9;
        [loop] for (int k = 0; k < 8; k++)
        {
            int2 o = ROUND[k];
            float v = torn[besideBed(c + o)].w;
            // (Round a corner it goes by the corner, not across it as well.)
            if (v <= 0 || k > 3 && (torn[besideBed(c + int2(o.x, 0))].w > 0 || torn[besideBed(c + int2(0, o.y))].w > 0)) continue;
            float2 e = (c + o + 0.5 + 0.55 * (chance(int3(besideBed(c + o), 3), own).xy - 0.5)) * cell, r = e - s;
            near_ = min(near_, distance(p, s + r * saturate(dot(p - s, r) / max(dot(r, r), 1e-6))));
        }
        best = min(best, near_ / max(wide_, 1e-4));
    }
    return saturate(1 - best);
}

static const float WEAK = 0.4;                                                // a top lower than this is a ripple between the spots, no spot; those stand near 1
static const uint MEET = 8, OVER = 9;                                         // the turns of `number` in which tops do that; grower.rs counts them

// To which piece a cell belongs. On the way up to a spot's top (or down to the middle between a net's threads) each points at its highest neighbour,
// then at whom that one points at, so that twice as far takes one turn more. Two tops that share the room of one are one: the lower goes over to the
// higher (MEET, OVER), and so does a weak one to whoever is near, or crumbs of cells would lie among the others. Between cracks all that hang together take the greatest of their numbers.
[numthreads(8, 8, 1)]
void number(uint3 id : SV_DispatchThreadID)
{
    if (any(id.xy >= (uint2)bed.xy) || solid() && dead(id.xy)) return;
    int2 at = (int2)id.xy;
    RWTexture2D<float> mine = ResourceDescriptorHeap[BED + 7], next = ResourceDescriptorHeap[BED + 8];
    if (what.y == CRACKS)
    {
        if (mesh.w == 0) { mine[at] = numbered(at); return; }
        RWTexture2D<float4> torn = ResourceDescriptorHeap[BED + 4];
        if (torn[at].w > 0) return;
        float x = mine[at];
        [unroll] for (int k = 0; k < 4; k++) { int2 n = besideBed(at + ROUND[k]); if (torn[n].w <= 0) x = max(x, mine[n]); }
        mine[at] = x;
        return;
    }
    RWTexture2D<float4> rule = ResourceDescriptorHeap[BED + 5];
    Texture2D<float> all_ = ResourceDescriptorHeap[BED + 2];
    if (mesh.w == OVER) { mine[at] = next[at]; return; }
    if (mesh.w == MEET)
    {
        float to = mine[at], best_ = (what.y == NET ? -1 : 1) * all_[at];
        if (to == numbered(at))
        {
            RWTexture2D<float4> lies = ResourceDescriptorHeap[BED + 4], lie = ResourceDescriptorHeap[SPARE + 1], face = ResourceDescriptorHeap[SPARE + 2];
            RWByteAddressBuffer known = ResourceDescriptorHeap[BED + 6];
            float4 l = lies[at];
            const float room = best_ < WEAK ? 4 : 0.36;                          // patterns, squared
            [loop] for (int j = 0; j < 16; j++)                               // a step away, and right beside it
            {
                float2 o = ROUND[j & 7], d;
                float other;
                if (solid())
                {
                    other = mine[cellAt(j < 8 ? known.Load((at.y * grid.x + at.x) * 80 + j * 4) : ringOf(at)[j & 3])];
                    float3 r = lie[whoseCell(other)].xyz - lie[at].xyz;
                    d = float2(dot(r, l.xyz) / l.w, dot(r, cross(face[at].xyz, l.xyz)) / rule[at].w) / REACH;
                }
                else
                {
                    other = mine[besideBed(j < 8 ? (int2)floor(at + 0.5 + (o.x * l.xy + o.y * l.zw) * bed.xy) : at + ROUND[j & 7])];
                    float2 r = whoseCell(other) - at, u = l.xy * bed.xy, v = l.zw * bed.xy;
                    r -= bed.xy * float2(grid.z & 1 ? round(r.x / bed.x) : 0, grid.z & 2 ? round(r.y / bed.y) : 0);
                    d = float2(dot(r, u) / dot(u, u), dot(r, v) / dot(v, v)) / REACH;
                }
                float h = (what.y == NET ? -1 : 1) * all_[whoseCell(other)];
                if (dot(d, d) < room && (h > best_ || h == best_ && other > to)) { best_ = h; to = other; }
            }
        }
        next[at] = to;
        return;
    }
    if (mesh.w > 0) { mine[at] = mine[whoseCell(mine[at])]; return; }
    uint4 ring = solid() ? ringOf(at) : 0;
    float s = what.y == NET ? -1 : 1, high_ = s * all_[at];
    int2 up_ = at;
    [loop] for (int i = 0; i < (solid() ? 4 : 8); i++) { int2 n = solid() ? cellAt(ring[i]) : besideBed(at + ROUND[i]); float h = s * all_[n]; if (h > high_ || h == high_ && numbered(n) > numbered(up_)) { high_ = h; up_ = n; } }      // on a flat top all go the same way
    mine[at] = numbered(up_);
}
// Cells crowd as spots do until each has its room, and where two of them meet there is a furrow: sharp, and straight from corner to corner.
// 1 on the deepest furrow, 0 in the middle of a cell. The skin's territories (skin/bake/src/tissue.rs) are the same thought.
float furrowAt(int2 at)
{
    RWTexture2D<float> mine = ResourceDescriptorHeap[BED + 7];
    RWTexture2D<float4> lies = ResourceDescriptorHeap[BED + 4], rule = ResourceDescriptorHeap[BED + 5], lie = ResourceDescriptorHeap[SPARE + 1], face = ResourceDescriptorHeap[SPARE + 2];
    uint own = what.w * 64u;
    float2 cell = mm.xy / bed.xy, found[33];
    float least = min(size.x, size.y);
    int many = solid() ? 17 : 33;                                             // two steps apart as far as a whole pattern, and close by one step: beside a large cell a small one is easily missed
    float3 p = solid() ? lie[at].xyz : float3((at + 0.5) / grid.xy * mm.xy, 0);
    int2 here = solid() ? at : (int2)(p.xy / cell);
    float4 l = lies[here];
    float2 bent = 0.07 * float2(fbm(p / least * 1.7, 4, 0.55, 0, 0, own + 50), fbm(p / least * 1.7 + 31.7, 4, 0.55, 0, 0, own + 54));
    float3 along = l.xyz, across_ = 0;
    float2 far_ = float2(l.w, rule[here].w);
    if (solid()) across_ = cross(face[at].xyz, along);
    float best = 1e9;
    int first = 0;
    [loop] for (int i = 0; i < many; i++)
    {
        float2 d;
        if (solid())
        {
            RWByteAddressBuffer known = ResourceDescriptorHeap[BED + 6];
            int2 on = at;
            if (i > 0) { on = cellAt(known.Load((at.y * grid.x + at.x) * 80 + ((i - 1) & 7) * 4)); if (i > 8) on = cellAt(known.Load((on.y * grid.x + on.x) * 80 + ((i - 1) & 7) * 4)); }
            float3 r = lie[whoseCell(mine[on])].xyz - p;
            d = float2(dot(r, along), dot(r, across_)) / (REACH * far_);
        }
        else
        {
            float2 o = i < 25 ? 2 * (float2(i % 5, i / 5) - 2) : ROUND[i - 25];
            int2 on = besideBed((int2)floor((p.xy / mm.xy + o.x * l.xy + o.y * l.zw) * bed.xy));
            float2 r = (whoseCell(mine[on]) + 0.5) * cell - p.xy;
            r -= mm.xy * float2(grid.z & 1 ? round(r.x / mm.x) : 0, grid.z & 2 ? round(r.y / mm.y) : 0);
            float2 u = l.xy * mm.xy, v = l.zw * mm.xy;
            d = float2(dot(r, u) / dot(u, u), dot(r, v) / dot(v, v)) / REACH;
        }
        found[i] = d + bent;
        float far2 = dot(found[i], found[i]);
        if (far2 < best) { best = far2; first = i; }
    }
    float near_ = 0.5;
    [loop] for (int j = 0; j < many; j++)
    {
        float2 e_ = found[j] - found[first];
        float apart = length(e_);
        if (apart > 0.25) near_ = min(near_, dot(0.5 * (found[j] + found[first]), e_ / apart));
    }
    // No two furrows are as deep, and none is all along: where the ground gives less it thins out. How much, `vary` says. It does not end: a furrow
    // that closes nothing is a scratch.
    float gives = saturate(0.45 + 1.5 * wave(p / (1.15 * least) + 13.1 + 5.3 * c.x, own + 47) + 0.6 * wave(p / (4.7 * least) + 2.3, own + 48));
    return (1 - saturate(2 * near_)) * (1 - 0.36 * a.z * gives);
}

// How much of a pattern of each kind there is on the whole, so that what more generations add moves its detail and not its share.
static const float MEAN[5] = { 0.5, 0.2, 0.8, 0.1, 0.55 };

// The pattern as a cell of the maps reads it, 0 to 1: a line's crest, a spot's top, a net's threads.
Made grownAt(int2 at)
{
    RWTexture2D<float> mine = ResourceDescriptorHeap[BED + 7];
    Made m = { 0, 0 };
    if (slots.y >= 0 || e.w == -2) m.kin = chance(int3(whoseCell(mine[solid() ? at : min((int2)((at + 0.5) / grid.xy * bed.xy), (int2)bed.xy - 1)]), 4), what.w).x;
    if (what.y == CRACKS) { m.x = crackAt(at); return m; }
    if (what.y == FURROWS) { m.x = furrowAt(at); return m; }
    Texture2D<float> all_ = ResourceDescriptorHeap[BED + 2];
    float x;
    if (solid()) x = all_[at];
    else
    {
        // Between sixteen cells of the bed (B-spline), so that none of them shows.
        float2 s = bed.xy, q = (at + 0.5) / grid.xy * s - 0.5, f = frac(q), i = floor(q);
        float2 w0 = (1 - f) * (1 - f) * (1 - f) / 6, w1 = (4 - 6 * f * f + 3 * f * f * f) / 6, w3 = f * f * f / 6, w2 = 1 - w0 - w1 - w3;
        float2 g0 = w0 + w1, g1 = w2 + w3, h0 = (i - 0.5 + w1 / g0) / s, h1 = (i + 1.5 + w3 / g1) / s;
        #define TAKEN(u, v) (all_.SampleLevel(round_, held(float2(u, v)), 0))
        x = g0.y * (g0.x * TAKEN(h0.x, h0.y) + g1.x * TAKEN(h1.x, h0.y)) + g1.y * (g0.x * TAKEN(h0.x, h1.y) + g1.x * TAKEN(h1.x, h1.y));
    }
    uint kind = what.y;
    m.x = kind == LINES ? saturate(0.5 + x / 1.2) : kind == SPOTS ? saturate((x + 0.2) / 1.2) : saturate((x + 1) / 1.2);
    return m;
}
