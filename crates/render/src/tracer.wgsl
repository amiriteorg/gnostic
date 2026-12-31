// The path tracer of crates/reference in single precision. Positions are counted from a nearby origin that the
// program subtracts in double precision before anything reaches this shader.
// `a` and `b`: opposite corners of an upright box or a lattice's frame (kinds 5 and 4). For the others the middle and
// the half sizes in x and y, and the lower and the upper end in z. Counted this way a face near the origin is exact
// even on a large solid.
struct Solid {
    a: vec3f, kind: u32,
    b: vec3f, matter: u32,
    turn: vec2f, holes: vec2u,
    // Matter of its own faces, radius of its outer edges, how much its sides lean.
    id: u32, skin: u32, edge: f32, lean: f32,
    // Where plating meets foil, how far it strays, radius of the lips of its holes; 1 if only the eye sees it, 2 if
    // only light that has bounced does.
    // On straight solids `rag` is how far a cut face lies behind the cut.
    seam: f32, rag: f32, lip: f32, sight: u32,
}
// Two boxes, and what is in each: another node, or with the highest bit a solid.
struct Node { low: vec3f, a: u32, high: vec3f, b: u32, low_b: vec3f, p0: u32, high_b: vec3f, p1: u32 }
// `veil`: what a film over a diffuse body takes away, and three numbers for light thrown back inside it. `grain`: two
// sizes of bumps with their slopes; size and strength of patches, spacing and share of specks; the specks' colour and
// the pattern inside.
struct Matter {
    a: vec3f, kind: u32, b: vec3f, rough: f32, index: f32, deep: f32, kept: f32, grained: f32,
    veil: vec3f, p0: f32, inner: vec3f, p1: f32,
    bumps: vec4f, spots: vec4f, dust: vec3f, pattern: u32,
}
struct Light { at: vec3f, fall: f32, u: vec3f, p1: f32, v: vec3f, p2: f32, radiance: vec3f, p3: f32 }
struct Clip { at: vec3f, p0: f32, normal: vec3f, p1: f32 }
struct Frame {
    eye: vec3f, lights: u32,
    into: vec3f, clips: u32,
    right: vec3f, joint: u32,
    up: vec3f, bounces: u32,
    above: vec3f, seed: u32,
    level: vec3f, samples: u32,
    below: vec3f, ceiling: f32,
    size: vec2u, before: u32, start: u32,
    table: vec4u,
    curtain: vec4f,
    high: vec4f,
    // The plane that the lens has sharp, the radius of its pupil and the blur by diffraction.
    sharp: vec3f, pupil: f32,
    across: vec3f, soft: f32,
    // Where positions are counted from, in the board's own frame.
    origin: vec3f, pixel: f32,
    // The table: its height, how much of it is seen, its matter; and how many layers of cloth there are.
    floor: vec2f, floor_matter: u32, cloths: u32,
    // The film: which value lies nearest the origin, where the origin lies between values, how many there are; pitch,
    // height of 0 counted from the origin, metres per step, and whether there is one.
    film_base: vec2i, film_part: vec2f, film_count: vec2i, film_there: u32, grained: u32,
    film: vec4f,
    clip: array<Clip, 4>,
    lamp: array<Light, 4>,
    // Middle, half thickness, pitches; widths and shifts.
    cloth: array<vec4f, 24>,
    // Filament diameters, one in each.
    thread: array<vec4f, 12>,
    // First nodes of the trees for `ANY`, `EYE` and `BOUNCED` light, each with everything that this light meets. Last how
    // many strips of eight rows lie between one and the next in a picture at rest.
    roots: vec4u,
    // While the eye moves only one pixel in a block is lit: the block's side, and which pixel. Then whether light that
    // is still on its way when its bounces are used up counts as if it met the open room.
    lattice: vec4u,
    // The electron detector: which way it stands and how much it favours what starts towards it. Then how far away
    // something may stand and still be in an electron's way, and how much the film is bent upwards at most.
    tower: vec4f,
    scan: vec4f,
    // Edges that stray: a place of the plane where they are looked up and how far they go, the plane's normal and the
    // length of the waves. Then where the origin lies in waves, whole ones and the rest: counted in one number they
    // would be too coarse.
    edge: vec4f,
    level_at: vec4f,
    waves: vec4i,
    part: vec4f,
}
// Whether this pipeline draws with electrons or with light. Each has only its own half of the program.
override SCAN: bool = false;
// Kinds of matter that the scene has. What it does not have is left out of the program, which makes every ray faster.
override GLASS: bool = true;
override MEASURED: bool = true;
override FILMED: bool = true;
override SHEETS: bool = true;
// Whether the repeated groups show what is in their cells.
override CELLS: bool = true;
@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<storage, read> solids: array<Solid>;
@group(0) @binding(2) var<storage, read> holes: array<vec4f>;
@group(0) @binding(3) var<storage, read> nodes: array<Node>;
@group(0) @binding(4) var<storage, read> matters: array<Matter>;
@group(0) @binding(5) var<storage, read> table: array<f32>;
// Sum of all samples, and the sum of the squares of the green one.
@group(0) @binding(6) var<storage, read_write> sum: array<vec4f>;
// What the middle of each pixel shows; see `name`.
@group(0) @binding(7) var<storage, read_write> seen: array<vec4f>;

// Heights of the film, two in each word.
@group(0) @binding(8) var<storage, read> heights: array<u32>;
// Only for `single`: where each ray meets a part that stands alone.
@group(0) @binding(9) var<storage, read_write> alone: array<vec2u>;

const PI = 3.14159265358979;
const FAR = 1e30;

// Lines that begin with a slash, a slash and a hash count what a ray looks at. They are only part of the program that
// `Tape::count` runs. Rays by kind: of the eye, below a film, on after a bounce, towards a lamp. For each kind: rays,
// boxes of the tree, solids, openings, steps along walked shapes.
//# override COUNTED: u32 = 0u;
//# var<private> tally: array<array<u32, 5>, 4>;
//# var<private> ray: u32;

var<private> dice: u32;
fn roll() -> f32 {
    dice = dice * 747796405u + 2891336453u;
    let w = ((dice >> ((dice >> 28u) + 4u)) ^ dice) * 277803737u;
    return f32(((w >> 22u) ^ w) >> 8u) / 16777216.0;
}
fn hash(v: u32) -> u32 {
    var x = v * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    return (x >> 22u) ^ x;
}

// Shuffles numbers so that every bit depends only on itself and those below it. The constants are those of Laine and
// Karras, Stratified sampling for stochastic transparency, 2011.
fn stir(v: u32, salt: u32) -> u32 {
    var x = v + salt;
    x ^= x * 0x6c50b47cu;
    x ^= x * 0xb82f1e52u;
    x ^= x * 0xc7afe638u;
    x ^= x * 0x8d22f6e6u;
    return x;
}
// Which pixel this is along a line that fills every square before it goes on to the next. Its bits, first ones last.
var<private> place: u32;
fn along_squares(p: vec2u) -> u32 {
    var x = p & vec2u(0xffffu);
    x = (x | (x << vec2u(8u))) & vec2u(0x00ff00ffu);
    x = (x | (x << vec2u(4u))) & vec2u(0x0f0f0f0fu);
    x = (x | (x << vec2u(2u))) & vec2u(0x33333333u);
    x = (x | (x << vec2u(1u))) & vec2u(0x55555555u);
    return reverseBits(x.x | (x.y << 1u));
}
// Two dice, for the decision `which`. A picture in motion rests on few samples. Dice that every pixel throws for itself
// leave gaps and heaps among neighbours, and to the filter a heap looks like light that has changed: it stays as a
// blotch. So up to the first place that a ray meets its dice are dealt out: every square of 4, 16 or 64 pixels gets
// them spread evenly, and every frame deals anew. These are Sobol's points, shuffled as Owen does it; the order is that
// of Ahmed and Wonka, Screen-space blue-noise diffusion of Monte Carlo sampling error, 2020.
fn dealt(which: u32) -> vec2f {
    if frame.lattice.w != 1u { return vec2f(roll(), roll()); }
    let salt = hash(frame.seed ^ hash(which));
    let a = stir(place, salt);
    var b = a ^ (a << 16u);
    b ^= (b & 0x00ff00ffu) << 8u;
    b ^= (b & 0x0f0f0f0fu) << 4u;
    b ^= (b & 0x33333333u) << 2u;
    b ^= (b & 0x55555555u) << 1u;
    let x = reverseBits(stir(reverseBits(a), hash(salt)));
    let y = reverseBits(stir(reverseBits(b), hash(salt + 1u)));
    return vec2f(vec2u(x, y) >> vec2u(8u)) / 16777216.0;
}
// What the dice are for: the place in the pixel, two for the lens, the way on, and one for each lamp.
const PIXEL = 0u;
const LENS = 1u;
const BLUR = 2u;
const ONWARD = 3u;
const LAMPS = 4u;

fn knot(i: vec3i, salt: u32) -> f32 {
    let k = vec3u(i);
    return f32(hash(k.x ^ hash(k.y ^ hash(k.z ^ hash(salt)))) >> 8u) / 16777216.0;
}
// Smooth random numbers in space and their gradient (xyz). See crates/reference/src/relief.rs for this and the rest.
fn noise(p: vec3f, salt: u32) -> vec4f {
    let low = floor(p);
    let f = p - low;
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let d = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    var out = vec4f(0.0);
    let i = vec3i(low);
    for (var c = 0u; c < 8u; c++) {
        let bit = vec3u(c & 1u, (c >> 1u) & 1u, (c >> 2u) & 1u);
        let k = 2.0 * knot(i + vec3i(bit), salt) - 1.0;
        let x = select(1.0 - w, w, bit == vec3u(1u));
        let y = select(-d, d, bit == vec3u(1u));
        out += k * vec4f(y.x * x.y * x.z, x.x * y.y * x.z, x.x * x.y * y.z, x.x * x.y * x.z);
    }
    return out;
}
const STEEP = 1.084;
fn grain(p: vec3f, share: f32, salt: u32) -> f32 {
    let low = floor(p);
    let cell = vec3i(low);
    if knot(cell, salt) >= share { return 0.0; }
    let own = knot(cell, salt ^ 0x51u);
    let r = 0.12 + 0.36 * own * own;
    let middle = r + (1.0 - 2.0 * r) * vec3f(knot(cell, salt ^ 0x91u), knot(cell, salt ^ 0x92u), knot(cell, salt ^ 0x93u));
    return max(1.0 - length(p - low - middle) / r, 0.0);
}
fn flake(p: vec3f, share: f32, salt: u32) -> f32 {
    let low = floor(p.xy);
    let cell = vec3i(vec2i(low), 0);
    if knot(cell, salt) >= share { return 0.0; }
    let own = knot(cell, salt ^ 0x51u);
    let r = 0.20 + 0.18 * own * own;
    let middle = r + (1.0 - 2.0 * r) * vec2f(knot(cell, salt ^ 0x91u), knot(cell, salt ^ 0x92u));
    let d = length(p.xy - low - middle);
    if d >= r { return 0.0; }
    return clamp(1.0 - d / r + 0.35 * noise(vec3f(4.5 * p.xy, 0.0), salt).w, 0.0, 1.0);
}
// Share of copper around a place of the laminate. These values come after the heights, one for every second one of them.
fn copper_around(at: vec2f) -> f32 {
    let q = 0.5 * (at / frame.film.x + frame.film_part + vec2f(frame.film_base));
    let near = round(q);
    let f = q - near;
    let wx = vec3f(0.5 * (0.5 - f.x) * (0.5 - f.x), 0.75 - f.x * f.x, 0.5 * (0.5 + f.x) * (0.5 + f.x));
    let wy = vec3f(0.5 * (0.5 - f.y) * (0.5 - f.y), 0.75 - f.y * f.y, 0.5 * (0.5 + f.y) * (0.5 + f.y));
    let i = vec2i(near);
    let count = (frame.film_count + 1) / 2;
    let start = (u32(frame.film_count.x) * u32(frame.film_count.y) + 1u) & 0xfffffffeu;
    var sum = 0.0;
    for (var y = 0; y < 3; y++) {
        for (var x = 0; x < 3; x++) {
            let k = clamp(i + vec2i(x - 1, y - 1), vec2i(0), count - 1);
            let n = start + u32(k.y) * u32(count.x) + u32(k.x);
            sum += wx[x] * wy[y] * f32((heights[n >> 1u] >> (16u * (n & 1u))) & 0xffffu);
        }
    }
    return sum / 65535.0;
}
// The film's height above the origin (z) and its slope (xy).
fn film(at: vec2f) -> vec3f {
    let q = at / frame.film.x + frame.film_part;
    let near = round(q);
    let f = q - near;
    let wx = vec3f(0.5 * (0.5 - f.x) * (0.5 - f.x), 0.75 - f.x * f.x, 0.5 * (0.5 + f.x) * (0.5 + f.x));
    let wy = vec3f(0.5 * (0.5 - f.y) * (0.5 - f.y), 0.75 - f.y * f.y, 0.5 * (0.5 + f.y) * (0.5 + f.y));
    let dx = vec3f(f.x - 0.5, -2.0 * f.x, f.x + 0.5);
    let dy = vec3f(f.y - 0.5, -2.0 * f.y, f.y + 0.5);
    let i = vec2i(near) + frame.film_base;
    var row = array<vec3f, 3>();
    for (var y = 0; y < 3; y++) {
        for (var x = 0; x < 3; x++) {
            let k = clamp(i + vec2i(x - 1, y - 1), vec2i(0), frame.film_count - 1);
            let n = u32(k.y) * u32(frame.film_count.x) + u32(k.x);
            row[y][x] = f32((heights[n >> 1u] >> (16u * (n & 1u))) & 0xffffu);
        }
    }
    let h = vec3f(dot(wx, row[0]), dot(wx, row[1]), dot(wx, row[2]));
    let s = vec3f(dot(dx, row[0]), dot(dx, row[1]), dot(dx, row[2]));
    return vec3f(vec2f(dot(wy, s), dot(dy, h)) * frame.film.z / frame.film.x, frame.film.y + frame.film.z * dot(wy, h));
}

// Entry and exit as (near, far); empty when near > far.
fn slab(p: f32, d: f32, half: f32) -> vec2f {
    if d == 0.0 {
        return select(vec2f(FAR, -FAR), vec2f(-FAR, FAR), abs(p) <= half);
    }
    let a = (-half - p) / d;
    let b = (half - p) / d;
    return vec2f(min(a, b), max(a, b));
}
fn disc(p: vec2f, d: vec2f, r: f32) -> vec2f {
    let a = dot(d, d);
    if a == 0.0 {
        return select(vec2f(FAR, -FAR), vec2f(-FAR, FAR), dot(p, p) <= r * r);
    }
    let near = -dot(p, d) / a;
    let q = p + near * d;
    // (r - |q|)(r + |q|) keeps digits that r^2 - |q|^2 loses.
    let l = length(q);
    let left = (r - l) * (r + l);
    if left < 0.0 { return vec2f(FAR, -FAR); }
    let w = sqrt(left / a);
    return vec2f(near - w, near + w);
}
fn both(a: vec2f, b: vec2f) -> vec2f { return vec2f(max(a.x, b.x), min(a.y, b.y)); }
fn either(a: vec2f, b: vec2f) -> vec2f {
    if a.x > a.y { return b; }
    if b.x > b.y { return a; }
    return vec2f(min(a.x, b.x), max(a.y, b.y));
}
fn ends(low: f32, high: f32, o: f32, d: f32) -> vec2f {
    if d == 0.0 { return select(vec2f(FAR, -FAR), vec2f(-FAR, FAR), o >= low && o <= high); }
    let a = (low - o) / d;
    let b = (high - o) / d;
    return vec2f(min(a, b), max(a, b));
}
fn under(a: f32, b: f32, c: f32) -> vec2f {
    let at = (c - a) / b;
    if b > 0.0 { return vec2f(-FAR, at); }
    if b < 0.0 { return vec2f(at, FAR); }
    return select(vec2f(FAR, -FAR), vec2f(-FAR, FAR), a <= c);
}
// Two sides that lean towards each other by `k` per height.
fn wedge(p: vec2f, d: vec2f, half: f32, k: f32) -> vec2f {
    if k == 0.0 { return slab(p.x, d.x, half); }
    return both(under(p.x + k * p.y, d.x + k * d.y, half), under(k * p.y - p.x, k * d.y - d.x, half));
}
fn cone(p: vec3f, d: vec3f, r: f32, k: f32) -> vec2f {
    if k == 0.0 { return disc(p.xy, d.xy, r); }
    let near = -dot(p, d) / dot(d, d);
    let q = p + near * d;
    let wide = r - k * q.z;
    let rate = -k * d.z;
    let a = dot(d.xy, d.xy) - rate * rate;
    let b = dot(q.xy, d.xy) - wide * rate;
    let l = length(q.xy);
    let c = (l - wide) * (l + wide);
    let root = b * b - a * c;
    if a > 0.0 {
        if root < 0.0 { return vec2f(FAR, -FAR); }
        let w = sqrt(root);
        return near + vec2f(-b - w, -b + w) / a;
    }
    if root < 0.0 || a == 0.0 { return select(vec2f(FAR, -FAR), vec2f(-FAR, FAR), c <= 0.0); }
    let w = sqrt(root);
    let one = (-b - w) / a;
    let two = (-b + w) / a;
    if rate > 0.0 { return vec2f(near + max(one, two), FAR); }
    return vec2f(-FAR, near + min(one, two));
}
// Entry and exit of a solid without its holes.
fn outer(s: Solid, o: vec3f, along: vec3f) -> vec2f {
    let z = ends(s.a.z, s.b.z, o.z, along.z);
    if s.kind == 4u || s.kind == 5u {
        return both(both(ends(s.a.x, s.b.x, o.x, along.x), ends(s.a.y, s.b.y, o.y, along.y)), z);
    }
    let p = turned(s.turn, o - vec3f(s.a.xy, 0.5 * (s.a.z + s.b.z)));
    let d = turned(s.turn, along);
    let half = s.b.xy;
    var r: vec2f;
    switch s.kind {
        case 0u: { r = both(wedge(p.xz, d.xz, half.x, s.lean), wedge(p.yz, d.yz, half.y, s.lean)); }
        case 6u, 8u, 9u: {
            let more = select(0.0, s.rag + s.seam, s.kind == 6u);
            r = both(slab(p.x, d.x, half.x + more), slab(p.y, d.y, half.y + more));
        }
        case 1u: { r = cone(p, d, half.x, s.lean); }
        case 2u, 7u: {
            let e = vec3f(half.x, 0.0, 0.0);
            let wide = half.y + select(0.0, s.rag, s.kind == 7u);
            let lean = select(s.lean, 0.0, s.kind == 7u);
            // Both ends within the height first: a leaning end reaches to its tip otherwise.
            r = either(both(z, cone(p - e, d, wide, lean)), both(z, cone(p + e, d, wide, lean)));
            r = either(r, both(z, both(slab(p.x, d.x, half.x), wedge(p.yz, d.yz, wide, lean))));
        }
        default: {
            let c = p;
            let near = -dot(c, d) / dot(d, d);
            let l = length(c + d * near);
            let left = (half.x - l) * (half.x + l);
            if left < 0.0 { return vec2f(FAR, -FAR); }
            let w = sqrt(left / dot(d, d));
            r = vec2f(near - w, near + w);
        }
    }
    return both(r, z);
}
fn unit2(v: vec2f) -> vec3f {
    let l = length(v);
    return select(vec3f(1.0, 0.0, 0.0), vec3f(v / l, 0.0), l > 0.0);
}
fn way(x: f32) -> f32 { return select(-1.0, 1.0, x >= 0.0); }
// The way out through the nearest side of a straight solid, in its own axes, and the distance to it.
fn beside(s: Solid, q: vec3f) -> vec4f {
    let less = s.lean * q.z;
    var half = s.b.xy;
    if s.kind == 5u { half = 0.5 * (s.b.xy - s.a.xy); }
    var gap: f32;
    var side: vec3f;
    switch s.kind {
        case 1u: { gap = half.x - less - length(q.xy); side = unit2(q.xy); }
        case 2u: {
            let e = vec2f(q.x - clamp(q.x, -half.x, half.x), q.y);
            gap = half.y - less - length(e);
            side = unit2(e);
        }
        default: {
            let g = half - less - abs(q.xy);
            if g.x < g.y { gap = g.x; side = vec3f(way(q.x), 0.0, 0.0); }
            else { gap = g.y; side = vec3f(0.0, way(q.y), 0.0); }
        }
    }
    return vec4f(normalize(vec3f(side.xy, s.lean)), gap);
}
// The way out at a point of the outer surface: through whichever face is nearest.
fn outward(s: Solid, at: vec3f) -> vec3f {
    let up = at.z - s.a.z > s.b.z - at.z;
    let lid = select(at.z - s.a.z, s.b.z - at.z, up);
    var gap: f32;
    var side: vec3f;
    if s.kind == 4u || s.kind == 5u {
        let low = at.xy - s.a.xy;
        let high = s.b.xy - at.xy;
        let g = min(abs(low), abs(high));
        if g.x < g.y { gap = g.x; side = vec3f(select(-1.0, 1.0, low.x > high.x), 0.0, 0.0); }
        else { gap = g.y; side = vec3f(0.0, select(-1.0, 1.0, low.y > high.y), 0.0); }
    } else {
        let q = turned(s.turn, at - vec3f(s.a.xy, 0.0));
        let half = s.b.xy;
        switch s.kind {
            case 0u, 1u, 2u: {
                let e = beside(s, vec3f(q.xy, at.z - 0.5 * (s.a.z + s.b.z)));
                gap = e.w;
                side = e.xyz;
            }
            default: {
                let c = vec3f(q.xy, at.z - 0.5 * (s.a.z + s.b.z));
                gap = half.x - length(c);
                side = normalize(c);
            }
        }
        side = back(s.turn, side);
    }
    return select(side, vec3f(0.0, 0.0, select(-1.0, 1.0, up)), abs(lid) < abs(gap));
}

// flags: 1 cut, 2 from within. `shade` is the normal that light goes by, bent near rounded edges.
struct Hit { t: f32, solid: u32, normal: vec3f, flags: u32, shade: vec3f, cell: u32 }
const NONE = 0xffffffffu;
const ANY = 0u;
const EYE = 1u;
const BOUNCED = 2u;
fn turned(s: vec2f, v: vec3f) -> vec3f { return vec3f(s.y * v.x + s.x * v.y, -s.x * v.x + s.y * v.y, v.z); }
fn back(s: vec2f, v: vec3f) -> vec3f { return vec3f(s.y * v.x - s.x * v.y, s.x * v.x + s.y * v.y, v.z); }

// The stretch of a ray that the cuts leave, and the cut it enters through.
struct Left { start: f32, stop: f32, rate: f32, face: vec3f }
fn uncut(origin: vec3f, along: vec3f, sunk: f32) -> Left {
    var l = Left(-FAR, FAR, 0.0, vec3f(0.0));
    for (var k = 0u; k < frame.clips; k++) {
        let c = frame.clip[k];
        let gap = dot(origin - c.at, c.normal) + sunk;
        let rate = dot(along, c.normal);
        l.rate = max(l.rate, abs(rate));
        if rate < 0.0 {
            let cross = -gap / rate;
            if cross > l.start { l.start = cross; l.face = c.normal; }
        } else if rate > 0.0 {
            l.stop = min(l.stop, -gap / rate);
        } else if gap > 0.0 { l.stop = -FAR; }
    }
    return l;
}
// Whether a solid that the ray enters at `t` begins at the cut. A side of it may lie in the cut: then the cut shows.
fn starts(left: Left, t: f32, origin: vec3f, s: Solid) -> bool {
    if left.start <= -FAR { return false; }
    return left.start > t || (t - left.start) * left.rate <= fuzz(origin, s);
}
// How far rounding moves a face, for places as far from the origin as these.
fn fuzz(origin: vec3f, s: Solid) -> f32 { return 3e-7 * (length(origin) + min(length(s.a), length(s.b))); }
// The wall of a hole at a place counted from its middle. It faces the hole.
fn lining(h: vec4f, e: vec2f) -> vec3f {
    if h.w < 0.0 { return unit2(-e); }
    if h.z - abs(e.x) < h.w - abs(e.y) { return vec3f(-way(e.x), 0.0, 0.0); }
    return vec3f(0.0, -way(e.y), 0.0);
}
// The bent normal of a rounded edge: `other` is the way out of the next face, `far` the distance to it.
fn bend(n: vec3f, other: vec3f, far: f32, edge: f32) -> vec3f {
    if edge <= 0.0 || far >= edge { return n; }
    let s = 0.70710678 * (1.0 - max(far, 0.0) / edge);
    return n * sqrt(1.0 - s * s) + other * s;
}
// How far a place lies outside a hole (w), and the way towards it.
fn hole_beside(h: vec4f, p: vec2f) -> vec4f {
    let w = p - h.xy;
    if h.w < 0.0 { return vec4f(unit2(-w), length(w) - h.z); }
    let e = max(abs(w) - h.zw, vec2f(0.0));
    return vec4f(unit2(-e * vec2f(way(w.x), way(w.y))), length(e));
}
fn shaded(s: Solid, at: vec3f, n: vec3f, wall: bool) -> vec3f {
    if s.edge <= 0.0 && s.lip <= 0.0 { return n; }
    if s.kind > 2u && s.kind != 5u { return n; }
    if abs(n.z) < 0.9 {
        let top = s.b.z - at.z;
        let bottom = at.z - s.a.z;
        return bend(n, vec3f(0.0, 0.0, select(-1.0, 1.0, top < bottom)), min(top, bottom), select(select(0.0, s.edge, top < bottom), s.lip, wall));
    }
    if s.lip > 0.0 {
        for (var k = s.holes.x; k < s.holes.x + s.holes.y; k++) {
            if holes[k].w >= 0.0 { continue; }
            let e = hole_beside(holes[k], at.xy);
            if e.w < s.lip { return bend(n, e.xyz, e.w, s.lip); }
        }
    }
    if s.edge <= 0.0 || n.z < 0.0 { return n; }
    let z = at.z - 0.5 * (s.a.z + s.b.z);
    if s.kind == 5u {
        let e = beside(s, vec3f(at.xy - 0.5 * (s.a.xy + s.b.xy), z));
        return bend(n, e.xyz, e.w, s.edge);
    }
    let e = beside(s, vec3f(turned(s.turn, at - vec3f(s.a.xy, 0.0)).xy, z));
    return bend(n, back(s.turn, e.xyz), e.w, s.edge);
}

// Solids without a formula: never more than the distance to the surface from outside, below zero inside.
fn calm(steep: f32) -> f32 { return 1.0 / (1.0 + 3.0 * steep); }
// Beside a shape but above it there is air: never so little that it looks like a surface.
const AIR = 4e-8;
const CORNER = 85e-6;
const SHARP = 0.31622777;  // 1 / sqrt(1 + 3^2)
const GENTLE = 0.81923192; // 1 / sqrt(1 + 0.7^2)
const BOWED = 0.16;
fn gap(s: Solid, at: vec3f) -> f32 {
    let q = turned(s.turn, at - vec3f(s.a.xy, 0.5 * (s.a.z + s.b.z)));
    let half = vec3f(s.b.xy, 0.5 * (s.b.z - s.a.z));
    let own = at + frame.origin;
    switch s.kind {
        case 6u: {
            var p = q;
            var bent = 0.0;
            if s.seam > 0.0 {
                let to = clamp(0.5 + 0.5 * s.lean * q.x / half.x, 0.0, 1.0);
                p.x += s.lean * to * (s.seam * noise(own / 90e-6, 11u).w + BOWED * q.y * q.y / half.y);
                bent = 2.0 * BOWED / 3.0;
            }
            let e = abs(p) - half + s.edge;
            var out = length(max(e, vec3f(0.0))) + min(max(e.x, max(e.y, e.z)), 0.0) - s.edge;
            if s.rag > 0.0 { out += s.rag * noise(own / 320e-6, 12u).w; }
            return out * calm(s.seam / 90e-6 + s.rag / 320e-6 + bent);
        }
        case 7u: {
            let x = q.x - clamp(q.x, -half.x, half.x);
            let r = half.y + s.rag * noise(own / 28e-6, 13u).w;
            let out = length(vec2f(x, q.y)) - r;
            if out >= 0.0 { return max(out * calm(s.rag / 28e-6), AIR); }
            var ground = s.a.z;
            var thick = 2.0 * half.z;
            if s.seam > 0.0 && frame.film_there != 0u { ground = film(at.xy).z; thick = s.seam; }
            let u = min(-out / s.edge, 1.0);
            return (at.z - ground - thick * u * (2.0 - u)) * SHARP;
        }
        case 8u: {
            let reach = abs(q.xy) - half.xy;
            let rim = length(max(reach, vec2f(0.0))) + min(max(reach.x, reach.y), 0.0);
            if rim >= 0.0 { return max(rim, AIR); }
            let x = min(-rim / 25e-6, 1.0);
            let z = at.z - s.a.z - s.edge * x * (2.0 - x);
            let block = holes[s.holes.x];
            let d = at.xy - block.xy;
            let room = max(vec2f(way(d.x), way(d.y)) * (s.a.xy - block.xy) + half.xy - block.zw, vec2f(12e-6));
            let e = max(abs(d) - block.zw + CORNER, vec2f(0.0));
            let l = length(e);
            let to = select(vec2f(0.0, 1.0), e / l, l > 0.0);
            let out = max(l - CORNER, 0.0);
            let wide = select(max(room.x, room.y), dot(to * to, room), out > 0.0);
            let wave = 0.97 + 0.03 * noise(own / 200e-6, 14u).w;
            let high = min(2.0 * half.z - s.edge, s.lean * wide) * wave;
            let v = max(1.0 - out / wide, 0.0);
            let turns = 1.2 * s.lean * abs(room.x - room.y) / (l + CORNER) * (0.25 + 1.5 * sqrt(to.x * to.y));
            let small = min(wide, high);
            var hung = (1.0 - length(vec2f(v, 1.0 - z / high))) * small;
            if z >= high { hung = max(z - high, (1.0 - v) * small); }
            return min(0.6 * z, 0.8 / length(vec2f(1.0, turns)) * hung);
        }
        default: {
            if frame.film_there == 0u { return (at.z - s.b.z) * GENTLE; }
            return (at.z - film(at.xy).z) * GENTLE;
        }
    }
}
// The gap, and how far a ray can go before it might meet the surface: without end if it only moves away.
fn pace(s: Solid, at: vec3f, along: vec3f) -> vec2f {
    if frame.film_there == 0u || s.kind < 7u || s.kind == 8u || (s.kind == 7u && s.seam <= 0.0) { return vec2f(gap(s, at)); }
    let f = film(at.xy);
    var over = at.z - f.z;
    var g = 0.0;
    if s.kind == 9u {
        g = over * GENTLE;
    } else {
        // Ink has a level top, and only its rim is steep.
        let q = turned(s.turn, at - vec3f(s.a.xy, 0.0));
        let x = q.x - clamp(q.x, -s.b.x, s.b.x);
        let out = length(vec2f(x, q.y)) - s.b.y - s.rag * noise((at + frame.origin) / 28e-6, 13u).w;
        if out >= 0.0 { return vec2f(max(out * calm(s.rag / 28e-6), AIR)); }
        over -= s.seam;
        let u = 1.0 - min(-out / s.edge, 1.0);
        g = (over + s.seam * u * u) * SHARP;
    }
    if over < 0.0 { return vec2f(g); }
    // As steep as any place of the film, or as steep as the place below and bent upwards from there as much as any.
    let level = dot(along.xy, along.xy);
    let closing = frame.film.w * sqrt(level) - along.z;
    if closing <= 0.0 { return vec2f(g, FAR); }
    let here = dot(f.xy, along.xy) - along.z;
    let bent = 2.0 * over / (here + sqrt(here * here + 2.0 * frame.scan.y * level * over));
    return vec2f(g, max(max(g, over / closing), bent));
}
fn slope(s: Solid, at: vec3f) -> vec3f {
    if s.kind == 9u {
        if frame.film_there == 0u { return vec3f(0.0, 0.0, 1.0); }
        return normalize(vec3f(-film(at.xy).xy, 1.0));
    }
    // Wide enough that rounding does not show, narrow enough for the smallest edge.
    let e = 1.5e-6;
    // In a loop, so that `gap` is there only once: drivers put a copy of it wherever it is called.
    var g = vec3f(0.0);
    for (var k = 0u; k < 6u; k++) {
        let axis = vec3u(k >> 1u) == vec3u(0u, 1u, 2u);
        let off = select(vec3f(0.0), vec3f(e), axis);
        let d = gap(s, at + select(off, -off, (k & 1u) == 1u));
        g = select(g, select(vec3f(d), g - d, (k & 1u) == 1u), axis);
    }
    let l = length(g);
    return select(vec3f(0.0, 0.0, 1.0), g / l, l > 0.0);
}
fn through_hole(h: vec4f, origin: vec3f, along: vec3f) -> vec2f {
    //# tally[ray][3]++;
    let q = origin.xy - h.xy;
    if h.w < 0.0 { return disc(q, along.xy, h.z); }
    return both(slab(q.x, along.x, h.z), slab(q.y, along.y, h.w));
}
// The way out of the block of a solid that is walked, through whichever face is nearest.
fn beyond(s: Solid, at: vec3f) -> vec3f {
    let up = at.z - s.a.z > s.b.z - at.z;
    let e = beside(s, vec3f(turned(s.turn, at - vec3f(s.a.xy, 0.0)).xy, 0.0));
    if abs(select(at.z - s.a.z, s.b.z - at.z, up)) < abs(e.w) { return vec3f(0.0, 0.0, select(-1.0, 1.0, up)); }
    return back(s.turn, e.xyz);
}
// From opening to opening, walking in between.
fn stroll(i: u32, origin: vec3f, along: vec3f, left: Left, least: f32, far: f32, hit: ptr<function, Hit>) -> bool {
    //# tally[ray][2]++;
    let s = solids[i];
    let o = outer(s, origin, along);
    var t = o.x;
    var end = min(o.y, left.stop);
    if t >= end || t > far || end <= least { return false; }
    var face = vec3f(0.0);
    var cut = false;
    if starts(left, t, origin, s) { t = max(t, left.start); face = left.face; cut = true; }
    var buried = t < least;
    if buried { t = least; cut = false; }
    if end - t <= 1e-9 || t > far { return false; }
    let close = 4e-8 * (0.05 + min(t, 1.0) + length(origin));
    var count = 0u;
    if s.kind == 9u { count = s.holes.y; }
    let tiny = 1e-6 * (abs(t) + 1e-3);
    var steps = 0u;
    for (var round = 0u; round < 8u; round++) {
        var wall = false;
        for (var again = 0u; again < 4u; again++) {
            var moved = false;
            for (var k = s.holes.x; k < s.holes.x + count; k++) {
                let w = through_hole(holes[k], origin, along);
                if w.x <= t + tiny && w.y > t + tiny {
                    if w.y >= end - tiny || w.y > far { return false; }
                    t = w.y;
                    let h = holes[k];
                    face = lining(h, origin.xy - h.xy + along.xy * t);
                    wall = true;
                    cut = false;
                    moved = true;
                    buried = false;
                }
            }
            if !moved { break; }
        }
        var at: vec3f;
        var q: vec2f;
        var stop = end;
        var begun = false;
        var met = false;
        loop {
            at = origin + along * t;
            q = pace(s, at, along);
            if q.x < close { met = true; break; }
            if !begun {
                begun = true;
                for (var k = s.holes.x; k < s.holes.x + count; k++) {
                    let w = through_hole(holes[k], origin, along);
                    if w.x > t + tiny && w.y > w.x { stop = min(stop, w.x); }
                }
            }
            if steps >= 400u { break; }
            steps++;
            //# tally[ray][4]++;
            t += max(q.y, close);
            if t >= stop { break; }
            if t > far { return false; }
        }
        if met || t < stop {
            // Out of steps: a surface only if it is nearer than the air beside an edge ever says.
            if !met && q.x > 0.5 * AIR { return false; }
            if !begun && buried { return false; }
            let up = slope(s, at);
            var n = up;
            var shade = up;
            if !begun && cut { n = face; shade = face; }
            else if !begun && wall { n = face; shade = bend(face, up, -q.x, s.lip); }
            else if !begun && s.kind == 9u && q.x < -close { n = beyond(s, at); shade = n; }
            else if begun {
                for (var k = s.holes.x; k < s.holes.x + count; k++) {
                    let e = hole_beside(holes[k], at.xy);
                    if e.w < s.lip { shade = bend(up, e.xyz, e.w, s.lip); }
                }
            }
            *hit = Hit(t, i, n, select(0u, 1u, !begun && cut), shade, NONE);
            return true;
        }
        if stop >= end { return false; }
        t = stop;
        cut = false;
        buried = false;
    }
    return false;
}
// Set while the way out for an electron is searched: what the ray starts in is then met at once.
var<private> shut: bool;
// `shift` moves a part to its place in a lattice.
fn meet(i: u32, shift: vec2f, origin: vec3f, along: vec3f, free: Left, least: f32, far: f32, hit: ptr<function, Hit>) -> bool {
    //# tally[ray][2]++;
    let s = solids[i];
    var left = free;
    if SCAN && s.rag > 0.0 { left = uncut(origin, along, s.rag); }
    let here = origin - vec3f(shift, 0.0);
    let o = outer(s, here, along);
    var t = o.x;
    var end = o.y;
    if t >= end || t > far || end <= least { return false; }
    var face = vec3f(0.0);
    var cut = false;
    if starts(left, t, origin, s) { t = max(t, left.start); face = left.face; cut = true; }
    end = min(end, left.stop);
    // Where a cut runs along a face, rounding can leave a slice without thickness. It is not there.
    // Its thickness is taken across the cut.
    if (cut || end == left.stop) && (end - t) * left.rate <= fuzz(origin, s) { return false; }
    if t >= end || t > far { return false; }
    // The ray may start inside: in the material, or in the air of a hole.
    var buried = t < least;
    if buried {
        if end <= least { return false; }
        t = least;
    }
    var out = end;
    var side = vec3f(0.0);
    if s.holes.y > 0u {
        let tiny = 1e-6 * (abs(t) + length(here.xy - 0.5 * (s.a.xy + s.b.xy)));
        for (var round = 0u; round <= s.holes.y; round++) {
            var moved = false;
            for (var k = s.holes.x; k < s.holes.x + s.holes.y; k++) {
                //# tally[ray][3]++;
                let h = holes[k];
                let q = origin.xy - h.xy;
                let circle = h.w < 0.0;
                var w: vec2f;
                if circle { w = disc(q, along.xy, h.z); } else { w = both(slab(q.x, along.x, h.z), slab(q.y, along.y, h.w)); }
                if w.x <= t + tiny && w.y > t + tiny {
                    if w.y >= end - tiny || w.y > far { return false; }
                    t = w.y;
                    face = lining(h, q + along.xy * t);
                    cut = false;
                    moved = true;
                    buried = false;
                } else if buried && w.x > t && w.x < out && w.y > w.x {
                    // The nearest hole ahead, where a ray inside glass would come out.
                    out = w.x;
                    side = lining(h, q + along.xy * w.x);
                }
            }
            if !moved { break; }
        }
    }
    if buried {
        if SCAN {
            if shut { *hit = Hit(least, i, vec3f(0.0), 2u, vec3f(0.0), NONE); }
            return shut;
        }
        if !GLASS || matters[s.matter].kind != 2u || out > far { return false; }
        if all(side == vec3f(0.0)) { side = outward(s, here + along * out); }
        *hit = Hit(out, i, side, 2u, side, NONE);
        return true;
    }
    let wall = any(face != vec3f(0.0));
    if !wall { face = outward(s, here + along * t); }
    var shade = face;
    if !cut { shade = shaded(s, here + along * t, face, wall); }
    *hit = Hit(t, i, face, select(0u, 1u, cut), shade, NONE);
    return true;
}
// How far rounding can move a face along the ray.
fn blur(i: u32, origin: vec3f, t: f32) -> f32 {
    return 3e-7 * (min(abs(t), 10.0) + length(origin) + min(length(solids[i].a), length(solids[i].b)));
}
// Two faces in one place, as on a cut or where solids touch: the later matter is there.
fn first(fresh: Hit, old: Hit, slack: f32) -> bool {
    if solids[fresh.solid].matter > solids[old.solid].matter { return fresh.t <= old.t + slack; }
    return fresh.t < old.t - slack || (fresh.t < old.t && solids[fresh.solid].matter == solids[old.solid].matter);
}
// Which cell of a repeated group a place belongs to.
fn cell_at(i: u32, p: vec2f) -> u32 {
    let k = solids[i].holes.x;
    let place = holes[k];
    let own = vec2u(clamp(floor((p - place.xy) / place.zw) + holes[k + 2u].xy, vec2f(0.0), holes[k + 1u].xy - 1.0));
    return (own.x << 16u) | own.y;
}
// Walk from cell to cell of a repeated group until one of them stops the ray.
fn lattice(i: u32, origin: vec3f, along: vec3f, left: Left, least: f32, far: f32, hit: ptr<function, Hit>) -> bool {
    let s = solids[i];
    let o = outer(s, origin, along);
    let enter = max(o.x, max(least, left.start));
    let leave = min(o.y, min(far, left.stop));
    if enter > leave { return false; }
    // Corner of the base cell and the pitch; how many cells and which parts; the base cell's own place.
    let place = holes[s.holes.x];
    let many = holes[s.holes.x + 1u];
    let base = holes[s.holes.x + 2u].xy;
    let at = origin.xy + along.xy * enter;
    // Counted from the base cell, which lies near the eye's focus, so that small numbers stay exact there.
    var cell = clamp(floor((at - place.xy) / place.zw), -base, many.xy - 1.0 - base);
    let step = vec2f(way(along.x), way(along.y));
    var now = enter;
    let hair = 1e-6 * (length(origin) + min(abs(leave), 10.0));
    for (var n = 0u; n < 9216u; n++) {
        let side = place.xy + (cell + max(step, vec2f(0.0))) * place.zw;
        var out = (side - origin.xy) / along.xy;
        if along.x == 0.0 { out.x = FAR; }
        if along.y == 0.0 { out.y = FAR; }
        let shift = place.xy + cell * place.zw;
        var reach = far;
        var found = false;
        // The stretch of the ray inside this cell. Most parts lie beside it, and a glance at their boxes tells.
        let goes = min(leave, min(out.x, out.y));
        let a = origin + along * now - vec3f(shift, 0.0);
        let b = origin + along * goes - vec3f(shift, 0.0);
        let low = min(a, b) - hair;
        let high = max(a, b) + hair;
        now = goes;
        for (var part = 0u; part < u32(many.w); part++) {
            let box = s.holes.x + 3u + 2u * part;
            if any(high < holes[box].xyz) || any(low > holes[box + 1u].xyz) { continue; }
            let k = u32(many.z) + part;
            var h: Hit;
            if meet(k, shift, origin, along, left, least, reach, &h)
                && (h.t < reach || !found || solids[k].matter > solids[(*hit).solid].matter) {
                *hit = h;
                reach = h.t;
                found = true;
            }
        }
        if found {
            let own = vec2u(cell + base);
            (*hit).cell = (own.x << 16u) | own.y;
            return true;
        }
        if min(out.x, out.y) >= leave { return false; }
        if out.y < out.x { cell.y += step.y; } else { cell.x += step.x; }
        if any(cell < -base) || any(cell >= many.xy - base) { return false; }
    }
    return false;
}

// Where the ray enters a box, `FAR` if it does not.
fn crosses(low: vec3f, high: vec3f, origin: vec3f, inverse: vec3f, least: f32, far: f32) -> f32 {
    //# tally[ray][1]++;
    let a = (low - origin) * inverse;
    let b = (high - origin) * inverse;
    let l = min(a, b);
    let h = max(a, b);
    let near = max(max(l.x, l.y), max(l.z, least));
    let end = min(min(h.x, h.y), min(h.z, far));
    return select(FAR, near, near <= end + 1e-6 * abs(end));
}
// `any`: stop at the first thing met.
// `without`: a matter to look through, or NONE.
// Solids that have to be walked, put aside by `trace`. A search that also held the walk would be slow for every ray.
var<private> aside: array<u32, 12>;
var<private> put: u32;
// Boxes that a ray can put aside. Every ray pays for the room whether it needs it or not. No tree is deeper; see tree.rs.
const DEEPEST = 16u;
// `hidden`: 1 for light that has bounced, 2 for the eye, 3 below a film, where everything is plain.
fn trace(origin: vec3f, along: vec3f, least: f32, most: f32, any_hit: bool, without: u32, light: u32, hit: ptr<function, Hit>) -> bool {
    //# ray = select(select(2u, 3u, any_hit), select(1u, 0u, light == EYE), light != BOUNCED);
    //# tally[ray][0]++;
    let safe = select(along, vec3f(1e-20), abs(along) < vec3f(1e-20));
    let inverse = 1.0 / safe;
    // Boxes to look into later, and where the ray enters each.
    var stack: array<u32, DEEPEST>;
    var enters: array<f32, DEEPEST>;
    var top = 0u;
    let left = uncut(origin, along, 0.0);
    // Nothing ends before `near`, nothing begins after `far`.
    let near = max(least, left.start);
    var far = min(most, left.stop);
    if near > far { return false; }
    var found = false;
    put = 0u;
    var k = frame.roots[light];
    if k == NONE { return false; }
    loop {
        if (k >> 31u) == 0u {
            let n = nodes[k];
            let da = crosses(n.low, n.high, origin, inverse, near, far);
            let db = crosses(n.low_b, n.high_b, origin, inverse, near, far);
            // The nearer one first.
            let turn = db < da;
            k = select(n.a, n.b, turn);
            if max(da, db) < FAR {
                stack[top] = select(n.b, n.a, turn);
                enters[top] = max(da, db);
                top++;
            }
            if min(da, db) < FAR { continue; }
        } else {
            let i = k & 0x7fffffffu;
            let kind = solids[i].kind;
            if kind > 5u {
                if put < 12u { aside[put] = i; put++; }
            } else if solids[i].matter != without {
                var h: Hit;
                let slack = select(0.0, blur(i, origin, far), found);
                var met = false;
                var walk = false;
                if CELLS { walk = kind == 4u && holes[solids[i].holes.x + 1u].w > 0.0; }
                if CELLS { if walk { met = lattice(i, origin, along, left, least, far + slack, &h); } }
                if !walk {
                    met = meet(i, vec2f(0.0), origin, along, left, least, far + slack, &h);
                    // Nothing in the cells to be seen: the box is solid, and only tells which cell a place belongs to.
                    if met && kind == 4u { h.cell = cell_at(i, origin.xy + along.xy * h.t); }
                }
                if met && (!found || first(h, *hit, slack)) {
                    *hit = h;
                    far = h.t;
                    found = true;
                    if any_hit { return true; }
                }
            }
        }
        // The next one that does not lie behind what has been found since.
        var alive = false;
        while top > 0u && !alive {
            top--;
            k = stack[top];
            alive = enters[top] <= far + 1e-6 * abs(far);
        }
        if !alive { break; }
    }
    return found;
}

// What the eye sees along a ray where `trace` has already looked: walked shapes too.
fn walk(origin: vec3f, along: vec3f, before: bool, hit: ptr<function, Hit>) -> bool {
    var found = before;
    var far = select(FAR, (*hit).t, found);
    let left = uncut(origin, along, 0.0);
    for (var k = 0u; k < put; k++) {
        let i = aside[k];
        var h: Hit;
        let slack = select(0.0, blur(i, origin, far), found);
        if stroll(i, origin, along, left, 0.0, far + slack, &h) && (!found || first(h, *hit, slack)) {
            *hit = h;
            far = h.t;
            found = true;
        }
    }
    return found;
}
fn look(origin: vec3f, along: vec3f, hit: ptr<function, Hit>) -> bool {
    return walk(origin, along, trace(origin, along, 0.0, FAR, false, NONE, EYE, hit), hit);
}

fn metal(c: f32, eta: vec3f, k: vec3f) -> vec3f {
    let c2 = c * c;
    let s2 = 1.0 - c2;
    let e2 = eta * eta;
    let k2 = k * k;
    let t0 = e2 - k2 - s2;
    let ab = sqrt(t0 * t0 + 4.0 * e2 * k2);
    let t1 = ab + c2;
    let t2 = 2.0 * c * sqrt(max(0.5 * (ab + t0), vec3f(0.0)));
    let rs = (t1 - t2) / (t1 + t2);
    let t3 = c2 * ab + s2 * s2;
    let t4 = t2 * s2;
    return 0.5 * (rs + rs * (t3 - t4) / (t3 + t4));
}
// Reflectance and the cosine beyond.
fn clear(c: f32, index: f32) -> vec2f {
    let s2 = (1.0 - c * c) / (index * index);
    if s2 >= 1.0 { return vec2f(1.0, 0.0); }
    let t = sqrt(1.0 - s2);
    let rs = (c - index * t) / (c + index * t);
    let rp = (index * c - t) / (index * c + t);
    return vec2f(0.5 * (rs * rs + rp * rp), t);
}
fn spread(h: vec3f, a: f32) -> f32 {
    // 1 - c^2 written with the sideways part, which does not cancel for smooth surfaces.
    let q = h.z * h.z * a * a + dot(h.xy, h.xy);
    return a * a / (PI * q * q);
}
fn lambda(v: vec3f, a: f32) -> f32 {
    return 0.5 * (sqrt(1.0 + a * a * dot(v.xy, v.xy) / (v.z * v.z)) - 1.0);
}
fn skin_value(i: vec3f, o: vec3f, h: vec3f, a: f32) -> f32 {
    let x = lambda(i, a);
    let y = lambda(o, a);
    let g = select(1.0 / ((1.0 + x) * (1.0 + y)), 1.0 / (1.0 + x + y), frame.joint == 1u);
    return spread(h, a) * g / (4.0 * o.z);
}
fn measured(i: vec3f, o: vec3f) -> vec3f {
    let h = normalize(i + o);
    let theta = atan2(length(h.xy), h.z);
    let across = i - h * dot(i, h);
    let d = atan2(length(across), dot(i, h));
    let tilt = vec3f(0.0, 0.0, 1.0) - h * h.z;
    let l = length(tilt) * length(across);
    let phi = select(0.0, acos(clamp(dot(tilt, across) / l, -1.0, 1.0)), l > 1e-9);
    let size = frame.table.xyz;
    let x = clamp(vec3f(sqrt(max(theta, 0.0) / (PI / 2.0)), d / (PI / 2.0), phi / PI), vec3f(0.0), vec3f(1.0)) * vec3f(size - 1u);
    let low = min(vec3u(x), size - 2u);
    let f = x - vec3f(low);
    var out = vec3f(0.0);
    for (var c = 0u; c < 8u; c++) {
        let bit = vec3u(c & 1u, (c >> 1u) & 1u, (c >> 2u) & 1u);
        let w = mix(1.0 - f, f, vec3f(bit));
        let at = low + bit;
        let k = 3u * ((at.x * size.y + at.y) * size.z + at.z);
        out += w.x * w.y * w.z * vec3f(table[k], table[k + 1u], table[k + 2u]);
    }
    return out;
}
// Colour of a face under thin films, over the cosine of the angle and the thickness.
fn layered(m: Matter, c: f32) -> vec3f {
    let size = vec2u(m.a.xy);
    let x = clamp(vec2f(c, 0.5 + 0.5 * (m.kept - 1.0) / m.deep), vec2f(0.0), vec2f(1.0)) * vec2f(size - 1u);
    let low = min(vec2u(x), size - 2u);
    let f = x - vec2f(low);
    var out = vec3f(0.0);
    for (var n = 0u; n < 4u; n++) {
        let bit = vec2u(n & 1u, n >> 1u);
        let w = mix(1.0 - f, f, vec2f(bit));
        let at = low + bit;
        let k = u32(m.index) + 3u * (at.y * size.x + at.x);
        out += w.x * w.y * vec3f(table[k], table[k + 1u], table[k + 2u]);
    }
    return out;
}
fn value(m: Matter, i: vec3f, o: vec3f) -> vec3f {
    if i.z <= 0.0 || o.z <= 0.0 { return vec3f(0.0); }
    let h = normalize(i + o);
    switch m.kind {
        case 0u: { return m.a * i.z / PI; }
        case 1u: { return skin_value(i, o, h, m.rough) * metal(dot(i, h), m.a, m.b); }
        case 3u: {
            let skin = skin_value(i, o, h, m.rough) * clear(dot(i, h), m.index).x;
            let a = clear(i.z, m.index);
            let b = clear(o.z, m.index);
            let through = (1.0 - a.x) * (1.0 - b.x) * exp(-m.veil * (1.0 / a.y + 1.0 / b.y));
            let kept = m.kept * exp(-(m.inner.x + m.inner.y * m.veil) * m.veil / (1.0 + m.inner.z * m.veil));
            return skin + through * m.a * i.z / (PI * m.index * m.index * (1.0 - m.a * kept));
        }
        case 4u: {
            if MEASURED { return measured(i, o) * i.z; }
            return vec3f(0.0);
        }
        case 7u: {
            if SHEETS { return skin_value(i, o, h, m.rough) * layered(m, dot(i, h)); }
            return vec3f(0.0);
        }
        default: { return vec3f(0.0); }
    }
}
fn skin_share(m: Matter, o: vec3f) -> f32 {
    switch m.kind {
        case 1u, 7u: { return 1.0; }
        // More often than its share of the light: what it mirrors are lamps, and those are what is noisy.
        case 3u: { return 0.58 + 0.4 * clear(o.z, m.index).x; }
        case 4u: { return 0.4; }
        default: { return 0.0; }
    }
}
fn skin_density(o: vec3f, h: vec3f, rough: f32) -> f32 {
    return spread(h, rough) / ((1.0 + lambda(o, rough)) * 4.0 * o.z);
}
fn density(m: Matter, i: vec3f, o: vec3f) -> f32 {
    if i.z <= 0.0 || o.z <= 0.0 { return 0.0; }
    let p = skin_share(m, o);
    let h = normalize(i + o);
    if m.kind == 4u {
        return p * (skin_density(o, h, m.rough) + skin_density(o, h, m.deep)) + (1.0 - 2.0 * p) * i.z / PI;
    }
    var out = (1.0 - p) * i.z / PI;
    if p > 0.0 { out += p * skin_density(o, h, m.rough); }
    return out;
}
fn choose(m: Matter, o: vec3f, u: vec3f) -> vec3f {
    let phi = 2.0 * PI * u.y;
    let r = sqrt(u.x);
    var rough = m.rough;
    if u.z >= skin_share(m, o) {
        if m.kind != 4u || u.z >= 0.8 { return vec3f(r * cos(phi), r * sin(phi), sqrt(max(1.0 - u.x, 0.0))); }
        // The haze of a measured material.
        rough = m.deep;
    }
    let v = normalize(vec3f(rough * o.xy, o.z));
    let l = length(v.xy);
    let t = select(vec3f(1.0, 0.0, 0.0), vec3f(-v.y, v.x, 0.0) / l, l > 1e-6);
    let b = cross(v, t);
    let x = r * cos(phi);
    let s = 0.5 * (1.0 + v.z);
    let y = (1.0 - s) * sqrt(max(1.0 - x * x, 0.0)) + s * r * sin(phi);
    let n = t * x + b * y + v * sqrt(max(1.0 - x * x - y * y, 0.0));
    let h = normalize(vec3f(rough * n.xy, max(n.z, 1e-7)));
    return 2.0 * dot(o, h) * h - o;
}
fn sky(d: vec3f) -> vec3f { return mix(frame.level, select(frame.below, frame.above, d.z >= 0.0), min(abs(d.z), 1.0)); }

// What a place looks like once grain, cloth, plating and films are taken into account; see surface.rs.
struct Inside { glass: f32, runs: u32, thread: f32, tone: f32 }
fn thread_at(p: vec2f, size: f32) -> vec2f {
    let q = p / (1.13 * size);
    let cell = vec2i(floor(q));
    var best = FAR;
    var which = cell;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = vec3i(cell + vec2i(x, y), 0);
            let row = 0.5 * f32(c.y & 1);
            let m = vec2f(0.32 + 0.36 * knot(c, 31u) + row, 0.32 + 0.36 * knot(c, 32u));
            let d = length(q - vec2f(c.xy) - m);
            if d < best { best = d; which = c.xy; }
        }
    }
    return vec2f(clamp((0.5 / 1.13 - best) / 0.08 + 0.5, 0.0, 1.0), knot(vec3i(which, 0), 33u));
}
const STRAY = 0.12;
const CROSSINGS = 2.2;
fn cloth(p: vec3f) -> Inside {
    var out = Inside(0.0, 0u, 0.0, 1.0);
    for (var k = 0u; k < frame.cloths; k++) {
        let c = frame.cloth[2u * k];
        let e = frame.cloth[2u * k + 1u];
        if abs(p.z - c.x) > 1.2 * c.y { continue; }
        let sag = 0.16 * c.y * noise(vec3f(p.xy / 0.9e-3, c.x * 1e5), 23u).w;
        for (var runs = 0u; runs < 2u; runs++) {
            let across = 1u - runs;
            let own = c[2u + across];
            let other = c[2u + runs];
            let q = p[across] - e[2u + across];
            let l = p[runs] - e[2u + runs];
            let n = round(q / own);
            let g = noise(vec3f(l / (CROSSINGS * other), n * 7.3, c.x * 1e5 + f32(runs)), 21u);
            let stray = STRAY * own * g.w;
            let stout = 1.0 + 0.16 * clamp(g.x, -1.5, 1.5);
            let x = (q - n * own - stray) / (0.5 * e[across] * stout);
            if abs(x) >= 1.0 { continue; }
            let sign = select(-1.0, 1.0, ((i32(n) + i32(runs)) & 1) == 0);
            let high = 1.0 + 0.25 * clamp(g.y, -1.5, 1.5);
            let wave = 0.5 * c.y * sign * high * cos(PI * (l / other + 0.12 * g.z));
            let half = 0.5 * c.y * sqrt(1.0 - x * x * x * x) * (1.5 - 0.5 * stout);
            let z = p.z - c.x - wave - sag;
            let deep = min(1.0 - abs(z) / max(half, 1e-9), 1.0 - abs(x));
            if deep > 0.0 {
                let glass = min(deep / 0.18, 1.0);
                if glass > out.glass {
                    let f = thread_at(vec2f(q - stray, z), frame.thread[k].x);
                    out = Inside(glass, runs, select(0.0, f.x, deep > 0.16 * f.y), 0.2 + 1.6 * f.y);
                }
            }
        }
    }
    return out;
}
// The outermost cloth through a level face: how much glass, and which way the upper yarn runs.
fn mesh(p: vec2f) -> vec2f {
    let c = frame.cloth[0];
    let e = frame.cloth[1];
    let q = (p - e.zw) / c.zw;
    let n = round(q);
    let stray = STRAY * vec2f(noise(vec3f(q.y / CROSSINGS, n.x * 7.3, c.x * 1e5 + 1.0), 21u).w, noise(vec3f(q.x / CROSSINGS, n.y * 7.3, c.x * 1e5), 21u).w);
    let cover = smoothstep(vec2f(0.0), vec2f(1.0), (1.25 - abs(q - n - stray) * 2.0 * c.zw / e.xy) / 0.6);
    let over = max(cos(PI * (q - n)), vec2f(0.0));
    let sign = select(-1.0, 1.0, ((i32(n.x) + i32(n.y)) & 1) == 0);
    return vec2f(1.0 - (1.0 - cover.x) * (1.0 - cover.y), sign * over.x * over.y);
}
// How much of a detail of this size is left where a pixel covers `spread`.
fn kept_of(size: f32, spread: f32) -> f32 {
    if spread <= 0.0 { return 1.0; }
    return smoothstep(0.0, 1.0, (size / spread - 1.0) / 2.0);
}
const DEEP = vec3f(0.045, 0.05, 0.04);
const THERE_AND_BACK = 2.1;
const OPAQUE = 20.0;
const RESIN = vec3f(0.32, 0.225, 0.095);
const PACKED = vec3f(0.19, 0.145, 0.07);
const LYING = vec3f(0.42, 0.355, 0.215);
const STANDING = vec3f(0.60, 0.56, 0.45);
const OVER_GLASS = vec3f(0.386, 0.340, 0.140);
const OVER_GAP = vec3f(0.299, 0.256, 0.101);
const UNDER_COPPER = vec3f(0.958, 0.929, 0.618);
const SEAM = vec3f(0.10, 0.045, 0.025);

const POLISHED = 0.3;
const STEEPEST = 0.06;
fn askew(p: vec3f) -> vec3f {
    return vec3f(dot(vec3f(0.7364, 0.4243, -0.5270), p), dot(vec3f(-0.6184, 0.7373, -0.2716), p), dot(vec3f(0.2733, 0.5259, 0.8053), p));
}
const BALLS = array<f32, 5>(64e-6, 41e-6, 26e-6, 16e-6, 9.5e-6);
const BALL = vec3f(0.062, 0.063, 0.066);
const COVERS = 0.096;
const DOTS = 3.6e-6;
const CROWD = 75e-6;
const DOT = vec3f(0.055, 0.055, 0.06);
const COMPOUND = 3e-6;
const GREY = vec3f(0.40, 0.40, 0.43);
struct Face { m: Matter, normal: vec3f }
// A normal that at least grazes the eye.
fn facing(n: vec3f, own: vec3f, along: vec3f) -> vec3f {
    let c = -dot(n, along);
    if c >= 0.03 || all(n == own) { return n; }
    return normalize(n - along * (0.03 - c));
}
// The matter `k` at a place, with its grain, and the bumpy normal. `solid` may be NONE.
fn finish(k: u32, solid: u32, at: vec3f, n: vec3f, cut: bool, spread: f32) -> Face {
    var m = matters[k];
    if m.grained == 0.0 { return Face(m, n); }
    let p = at + frame.origin;
    var lost = 0.0;
    var slant = vec3f(0.0);
    for (var i = 0u; i < 2u; i++) {
        let size = m.bumps[2u * i];
        let steep = m.bumps[2u * i + 1u] * select(1.0, POLISHED, cut);
        if steep <= 0.0 { continue; }
        let w = kept_of(size, spread);
        lost += steep * steep * (1.0 - w * w);
        if w > 0.0 { slant += noise(p / size, 51u + i).xyz * (w * steep / STEEP); }
    }
    var shade = 1.0;
    let patch_left = kept_of(m.spots.x, spread);
    if m.spots.y > 0.0 && patch_left > 0.0 { shade += m.spots.y * select(1.0, POLISHED, cut) * patch_left * noise(p / m.spots.x, 61u).w; }
    var speck = 0.0;
    if m.spots.w > 0.0 {
        let w = kept_of(0.6 * m.spots.z, spread);
        speck = 0.08 * m.spots.w * (1.0 - w);
        if w > 0.0 {
            let q = p / m.spots.z;
            var deep = 0.0;
            if m.kind == 5u { deep = flake(q, m.spots.w, 71u); } else { deep = grain(q, m.spots.w, 71u); }
            speck += w * smoothstep(0.0, 1.0, 3.0 * deep);
        }
    }
    let kind = m.kind;
    if kind == 0u || kind == 3u { m.a = mix(m.a * shade, m.dust, speck); }
    if kind == 1u || kind == 3u { m.rough *= shade; }
    if kind == 7u { m.kept = shade; }
    m.rough = min(sqrt(m.rough * m.rough + 2.0 * lost), 1.0);
    if kind == 5u && speck > 0.5 && length(n.xy) < STEEPEST { m.kind = 0u; m.a = m.dust; }
    if (m.pattern == 1u || (m.pattern == 5u && abs(n.z) <= 0.7)) && kind == 3u {
        let level = abs(n.z) > 0.7 && frame.cloths > 0u;
        let strong = kept_of(260e-6, spread);
        var mean = OVER_GLASS;
        if !level { mean = mix(RESIN, mix(LYING, STANDING, 0.5), 0.6); }
        var here = mean;
        if strong > 0.0 && level {
            let c = mesh(p.xy);
            here = mix(OVER_GAP, OVER_GLASS, c.x) * (1.0 + 0.10 * c.y);
        } else if strong > 0.0 {
            let c = cloth(p);
            let near = kept_of(6e-6, spread);
            let threads = 0.75 + (c.thread - 0.75) * near;
            let tone = 1.0 + (c.tone - 1.0) * near;
            let bright = mix(LYING, STANDING, smoothstep(0.0, 1.0, abs(n[c.runs])));
            let glass = max(PACKED + (bright - PACKED) * tone, 0.5 * PACKED);
            here = mix(RESIN, mix(PACKED, glass, threads), c.glass);
        }
        m.a = mix(mean, here, strong) * shade;
        if n.z > 0.7 && frame.film_there == 2u {
            let out = m.a / (1.0 - m.a * m.kept) * (1.0 - UNDER_COPPER * copper_around(at.xy));
            m.a = out / (1.0 + out * m.kept);
        }
    } else if m.pattern == 2u && cut && solid != NONE {
        let s = solids[solid];
        var far = 1.0;
        if s.seam > 0.0 && p.z <= -s.seam { far = s.b.x - length(at.xy - s.a.xy); }
        if s.seam < 0.0 { far = abs(p.z - s.seam); }
        let wide = 0.55e-6 * (1.0 + 0.5 * noise(p / 9e-6, 81u).w);
        if far < max(wide, 0.35 * spread) {
            m.kind = 3u;
            m.a = SEAM;
            m.index = 1.5;
            m.rough = 0.4;
            m.kept = 0.5963;
            m.veil = vec3f(0.0);
        }
    }
    if m.pattern == 3u && cut && kind == 3u {
        var here = matters[k].a;
        for (var i = 0u; i < 5u; i++) {
            var sizes = BALLS;
            let size = sizes[i];
            let w = kept_of(0.6 * size, spread);
            var deep = 0.0;
            var own = 0.5;
            if w > 0.0 {
                let q = askew(p / size);
                deep = grain(q, 1.0, 101u + i);
                own = knot(vec3i(floor(q)), (101u + i) ^ 0x51u);
            }
            let clear = BALL * (0.35 + 1.3 * own);
            here = mix(here, clear, w * smoothstep(0.0, 1.0, 9.0 * deep) + (1.0 - w) * COVERS);
        }
        m.a = here;
    } else if m.pattern == 4u && cut && solid != NONE {
        let s = solids[solid];
        let crowd = 0.42 + 0.55 * noise(p / CROWD, 111u).w;
        let w = kept_of(DOTS, spread);
        var deep = 0.0;
        if w > 0.0 { deep = grain(askew(p / DOTS), crowd, 112u); }
        let high = min(at.z - s.a.z, s.b.z - at.z);
        let thick = COMPOUND * (1.0 + 0.8 * noise(p / 5e-6, 113u).w) * kept_of(5e-6, spread);
        let compound = s.kind == 3u && high < thick;
        if compound || w * deep > 0.25 {
            m.kind = 3u;
            m.a = select(DOT, GREY, compound);
            m.index = 1.5;
            m.rough = select(0.3, 0.2, compound);
            m.kept = 0.5963;
            m.veil = vec3f(0.0);
        }
    }
    if all(slant == vec3f(0.0)) { return Face(m, n); }
    return Face(m, normalize(n - (slant - n * dot(slant, n))));
}
// Share of light a surface throws back from below a film.
fn body(m: Matter) -> vec3f {
    switch m.kind {
        case 0u, 3u: { return m.a; }
        case 1u: { return metal(1.0, m.a, m.b); }
        default: { return DEEP; }
    }
}
struct Lamp { t: f32, cosine: f32, share: f32 }
fn lamp_at(l: Light, origin: vec3f, along: vec3f) -> Lamp {
    let n = cross(l.u, l.v);
    let c = -dot(along, n) / length(n);
    if c <= 0.0 { return Lamp(FAR, 0.0, 0.0); }
    let t = dot(l.at - origin, n) / dot(along, n);
    let q = origin + along * t - l.at;
    let x = vec2f(dot(q, l.u) / dot(l.u, l.u), dot(q, l.v) / dot(l.v, l.v));
    let inside = abs(x.x) <= 1.0 && abs(x.y) <= 1.0;
    return Lamp(select(FAR, t, t > 0.0 && inside), c, bright_at(l, x));
}
// A soft box is darker towards its edges.
fn bright_at(l: Light, x: vec2f) -> f32 { return (1.0 - l.fall * x.x * x.x) * (1.0 - l.fall * x.y * x.y); }

// What rays are sent for at every place that light comes to, in this order: for the other matter beside a cut, for what
// lies under a film, and to every lamp.
const BESIDE = 0u;
// How far a line on a cut strays, in waves of 31 and of 5.2 um: across at a drilled wall, up at the bonded side of a foil,
// and wherever something was etched, printed or soldered.
const WALL = vec2f(7e-6, 2e-6);
const TEETH = vec2f(1.5e-6, 3e-6);
const PLAIN = vec2f(1.5e-6, 0.7e-6);
const WAVES = vec2f(31e-6, 5.2e-6);
// Copper is this rough towards the laminate only, and the laminate not where the edge of a foil was etched.
fn meets(k: u32, high: f32, other: u32) -> bool {
    let own = matters[k].pattern;
    if own - 1u > 1u { return true; }
    let o = solids[other];
    let its = matters[o.matter].pattern;
    if own == 2u { return its - 1u < 2u; }
    return its != 2u || o.seam > 0.0 || high < o.a.z || high > o.b.z;
}
const BELOW = 1u;
const LAMP = 2u;
// One place in the program sends all of them, and one more the rays along the path. Drivers put a copy of the whole search
// wherever a ray is sent. With a place for each kind some needed more than a minute to translate the program.
// While the eye moves, light that found less than this share of what the first place sends on is still in the dark.
const DARK = 0.1;
fn strongest(c: vec3f) -> f32 { return max(c.x, max(c.y, c.z)); }
fn light(start: vec3f, first: vec3f) -> vec3f {
    var origin = start;
    var along = first;
    var out = vec3f(0.0);
    var left = vec3f(1.0);
    var last = -1.0;
    var least = 0.0;
    var whole = 1.0;
    for (var bounce = 0u; bounce < frame.bounces; bounce++) {
        var h: Hit;
        h.t = FAR;
        var met = trace(origin, along, least, FAR, false, NONE, select(BOUNCED, EYE, bounce == 0u), &h);
        if bounce == 0u { met = walk(origin, along, met, &h); }
        if frame.floor.y > 0.0 && along.z < 0.0 && origin.z > frame.floor.x {
            let t = (frame.floor.x - origin.z) / along.z;
            if t < h.t && (bounce > 0u || frame.floor.y >= 1.0 || roll() < frame.floor.y) {
                met = true;
                h = Hit(t, NONE, vec3f(0.0, 0.0, 1.0), 0u, vec3f(0.0, 0.0, 1.0), NONE);
            }
        }
        var lamp = Lamp(FAR, 0.0, 0.0);
        var which = 0u;
        for (var n = 0u; n < frame.lights; n++) {
            let l = lamp_at(frame.lamp[n], origin, along);
            if l.t < lamp.t { lamp = l; which = n; }
        }
        if lamp.t < h.t {
            let l = frame.lamp[which];
            let direct = lamp.t * lamp.t / (lamp.cosine * 4.0 * length(cross(l.u, l.v)));
            var w = 1.0;
            if last >= 0.0 { w = last * last / (last * last + direct * direct); }
            out += left * l.radiance * (lamp.share * w);
            break;
        }
        if !met {
            // The eye sees the backdrop, everything else the room.
            if bounce == 0u && frame.curtain.w > 0.0 {
                out = mix(frame.curtain.xyz, frame.high.xyz, min(2.4 * abs(along.z), 1.0));
            } else { out += left * sky(along); }
            break;
        }
        let at = origin + along * h.t;
        // The eye sees details down to its pixels, light that has bounced sees none.
        let spread = select(1.0, h.t * frame.pixel, bounce == 0u);
        let solid = h.solid;
        var k = frame.floor_matter;
        var plain = false;
        if solid != NONE {
            let cut = (h.flags & 1u) != 0u;
            k = solids[solid].matter;
            // A cut that runs along a solid's lower face takes away what lay on it and leaves the face.
            let bared = cut && h.normal.z < -0.9 && abs(at.z - solids[solid].a.z) < 5e-8;
            if (!cut || bared) && solids[solid].skin != NONE { k = solids[solid].skin; }
            let what = matters[k].kind;
            plain = what == 2u || (h.cell != NONE && what != 7u) || (frame.grained == 0u && what != 5u);
        }
        var film = false;
        var f: Face;
        // The face's axes, the way back in them, and where the next rays start.
        var t: vec3f;
        var b: vec3f;
        var o: vec3f;
        var clear_of: vec3f;
        // Beyond the first place one lamp stands for all while the eye moves, but not for light that is in the dark.
        let single = frame.lattice.w == 1u && bounce > 0u && frame.lights > 1u && strongest(out) > DARK * whole;
        var lone = 0u;
        var glass = false;
        // Not a `return` further down: from inside two loops that gave wrong colours for some pixels with Metal.
        var over = false;
        for (var goal = BESIDE; goal < LAMP + select(frame.lights, 1u, single); goal++) {
            // Where this ray goes, if there is one, and what it adds if it gets to its lamp.
            var sent = true;
            var here = at;
            var toward = along;
            var far = 0.0;
            var gain = vec3f(0.0);
            var bright = 0.0;
            if goal == BESIDE {
                sent = false;
                let close = vec2f(kept_of(WAVES.x, spread), kept_of(WAVES.y, spread));
                if !plain && solid != NONE && (h.flags & 1u) != 0u && matters[k].pattern != 0u && close.x > 0.0 {
                    // Two materials never meet in a perfect line. Look a little beside this place, along the cut.
                    let p = at + frame.origin;
                    let rough = matters[k].pattern <= 2u;
                    let drilled = matters[k].pattern == 1u || (rough && solids[solid].seam > 0.0);
                    let a = dot(close * select(PLAIN, WALL, drilled), vec2f(noise(p / WAVES.x, 41u).w, noise(p / WAVES.y, 42u).w));
                    let b = dot(close * select(PLAIN, TEETH, rough), vec2f(noise(p / WAVES.x, 43u).w, noise(p / WAVES.y, 44u).w));
                    var off = vec3f(a, a, b);
                    off -= h.normal * dot(off, h.normal);
                    sent = true;
                    here = at + off + h.normal * 1e-6;
                    toward = -h.normal;
                    far = 2e-6;
                }
            } else if goal == BELOW {
                if !film { continue; }
                // Into the film, and straight on to whatever lies under it.
                let c = -dot(along, f.normal);
                let t = clear(c, f.m.index).y;
                toward = normalize(along / f.m.index + f.normal * (c / f.m.index - t));
                far = f.m.deep / max(-dot(toward, h.normal), 0.2);
            } else {
                let n = lone + goal - LAMP;
                let l = frame.lamp[n];
                var u: vec2f;
                if bounce == 0u { u = dealt(LAMPS + n); } else { u = vec2f(roll(), roll()); }
                let x = 2.0 * u - 1.0;
                let span = l.at + l.u * x.x + l.v * x.y - at;
                let away = length(span);
                let d = span / away;
                let out_of = cross(l.u, l.v);
                let c = -dot(d, out_of) / length(out_of);
                let i = vec3f(dot(d, t), dot(d, b), dot(d, f.normal));
                if c <= 0.0 || i.z <= 0.0 || dot(d, h.normal) <= 0.0 { continue; }
                let direct = away * away / (c * 4.0 * length(out_of));
                let chance = density(f.m, i, o);
                let much = value(f.m, i, o) * direct / (direct * direct + chance * chance);
                if strongest(much) <= 0.0 { continue; }
                here = clear_of;
                toward = d;
                far = away * 0.99999;
                gain = left * much * l.radiance;
                bright = bright_at(l, x) * select(1.0, f32(frame.lights), single);
            }
            var g: Hit;
            var met = false;
            if sent {
                let to_lamp = goal >= LAMP;
                met = trace(here, toward, 0.0, far, to_lamp, select(NONE, k, goal == BELOW), select(ANY, BOUNCED, to_lamp), &g);
            }
            if goal >= LAMP {
                if !met { out += gain * bright; }
                continue;
            }
            // Now the face is known, or what lies below it: how it looks here.
            var what = k;
            var part = solid;
            var place = at;
            var shade = h.shade;
            var cut = (h.flags & 1u) != 0u;
            if goal == BELOW {
                part = g.solid;
                place = at + toward * g.t;
                shade = g.shade;
                cut = (g.flags & 1u) != 0u;
                if met { what = solids[part].matter; }
            } else if met && (g.flags & 1u) != 0u && g.cell == NONE && meets(k, at.z, g.solid) {
                part = g.solid;
                what = solids[part].matter;
            }
            var seen_so = Face(matters[what], shade);
            if !plain && (goal != BELOW || met) { seen_so = finish(what, part, place, shade, cut, spread); }
            if goal == BESIDE {
                f = seen_so;
                if plain && f.m.kind == 2u { f.normal = h.normal; } else { f.normal = facing(f.normal, h.normal, along); }
                if FILMED { film = !plain && f.m.kind == 5u && h.solid != NONE; }
                // To look through it from inside.
                if film { k = solids[h.solid].matter; }
            } else {
                f.m.kind = 3u;
                f.m.veil = min(f.m.a * select(0.0, g.t * -dot(toward, h.normal), met), vec3f(OPAQUE));
                f.m.a = f.m.b;
                if met { f.m.a = body(seen_so.m) + f.m.b * (exp(THERE_AND_BACK * f.m.veil) - 1.0); }
            }
            if film && goal == BESIDE { continue; }
            // While the eye moves, a ray that could have gone almost anywhere stands for all those ways. The mirror image
            // of a small lamp in a shiny part beside it would then be hit by one ray in thousands, and be a speck. So from
            // there no reflection is more than eight times as sharp as the choice that led to it. Its light stays, on a
            // wider place, though some gets lost: with four times a drilled hole was visibly too dark.
            if frame.lattice.w == 1u && last > 0.0 { f.m.rough = max(f.m.rough, min(sqrt(1.0 / (64.0 * PI * last)), 0.5)); }
            least = 3e-6 * (h.t + length(at));
            if GLASS { if f.m.kind == 2u { glass = true; break; } }
            // Rounding can put the place a hair inside the material, and a ray that starts there gets lost. Lift it out.
            // So lifted it cannot meet its own face again, and whatever lies close by in a corner must be met.
            clear_of = at + h.normal * (0.5 * least);
            least = 0.0;
            let side = select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 1.0, 0.0), abs(f.normal.x) > 0.9);
            t = normalize(cross(side, f.normal));
            b = cross(f.normal, t);
            o = -vec3f(dot(along, t), dot(along, b), dot(along, f.normal));
            if o.z <= 1e-6 { over = true; break; }
            let any_one = min(u32(roll() * f32(frame.lights)), frame.lights - 1u);
            if single { lone = any_one; }
        }
        if over { break; }
        if GLASS { if glass {
            let within = (h.flags & 2u) != 0u;
            if within { left *= exp(-f.m.a * h.t); }
            let n = select(h.normal, -h.normal, within);
            let index = select(f.m.index, 1.0 / f.m.index, within);
            let c = -dot(along, n);
            let s = clear(c, index);
            if roll() < s.x { along = normalize(along + 2.0 * c * n); }
            else {
                left *= index * index;
                along = normalize(along / index + n * (c / index - s.y));
            }
            origin = at;
            last = -1.0;
            continue;
        } }
        var u: vec2f;
        if bounce == 0u { u = dealt(ONWARD); } else { u = vec2f(roll(), roll()); }
        let i = choose(f.m, o, vec3f(u, roll()));
        let p = density(f.m, i, o);
        let next = normalize(t * i.x + b * i.y + f.normal * i.z);
        // A bump may send light into the solid. It is lost, as in other renderers.
        if i.z <= 0.0 || p <= 0.0 || dot(next, h.normal) <= 0.0 { break; }
        left *= value(f.m, i, o) / p;
        if frame.lattice.w == 1u && bounce + 1u == frame.bounces { return out + left * sky(next); }
        let much = strongest(left);
        if bounce == 0u { whole = much; }
        else if frame.lattice.w == 1u {
            // While the eye moves, light that can add little to what it has found seldom goes on, and then counts for
            // more. The mean stays the same. Inside a hole nothing is found for several bounces. There the search only
            // gets rarer once half the strength is gone: given up early, what little arrives makes blotches.
            let stay = clamp(much / max(strongest(out), 0.5 * whole), 0.2, 1.0);
            if roll() >= stay { break; }
            left /= stay;
        } else if bounce > 3u {
            let stay = min(much, 0.95);
            if roll() >= stay { break; }
            left /= stay;
        }
        origin = clear_of;
        along = next;
        last = p;
    }
    return out;
}

// The exponential integrals of order 2, 3 and 4: Abramowitz and Stegun 5.1.53, 5.1.54 and 5.1.14.
fn tails(x: f32) -> vec3f {
    let fall = exp(-x);
    var one = -log(max(x, 1e-9)) - 0.57721566 + x * (0.99999193 + x * (-0.24991055 + x * (0.05519968 + x * (-0.00976004 + x * 0.00107857))));
    if x > 1.0 { one = fall / x * (x * (x + 2.334733) + 0.250621) / (x * (x + 3.330657) + 1.681534); }
    let two = fall - x * one;
    let three = 0.5 * (fall - x * two);
    return vec3f(two, three, (fall - x * three) / 3.0);
}
fn anywhere() -> vec3f {
    let z = 1.0 - 2.0 * roll();
    let p = 2.0 * PI * roll();
    return vec3f(sqrt(max(1.0 - z * z, 0.0)) * vec2f(cos(p), sin(p)), z);
}
// Smooth random numbers from waves of `frame.level_at.w`, or a whole number of times finer, at a place counted from the origin.
fn waves(at: vec3f, fine: f32, salt: u32) -> f32 {
    let q = fine * (at / frame.level_at.w + frame.part.xyz);
    let low = floor(q);
    let f = q - low;
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let i = vec3i(low) + i32(fine) * frame.waves.xyz;
    var out = 0.0;
    for (var c = 0u; c < 8u; c++) {
        let bit = vec3u(c & 1u, (c >> 1u) & 1u, (c >> 2u) & 1u);
        let x = select(1.0 - w, w, bit == vec3u(1u));
        out += (2.0 * knot(i + vec3i(bit), salt) - 1.0) * x.x * x.y * x.z;
    }
    return out;
}
// What one electron of the beam knocks out of the place it meets; see crates/reference/src/electron.rs. The reference
// throws dice for all of it. Here a wide flat face is taken from its formula, and the dice only say what the shapes
// around the place change: a flat face without neighbours has no noise at all.
// Shares of the dice for the way down, and for what comes back up; the rest goes back down. More for the way down would
// be quieter at rest, but values below zero then get so frequent that the smoothed picture in motion comes out too bright.
const EVEN = 0.5;
const ABOVE = 0.3;
// What rays are sent for, in this order, all from one place in the program as in `light`: what the beam meets, the same
// again from close by, and two ways out for electrons from inside the solid.
const BEAM = 0u;
const AGAIN = 1u;
const STRAIGHT = 2u;
const SPREAD = 3u;
fn signal(from_eye: vec3f, along: vec3f) -> f32 {
    var start = from_eye;
    let slant = dot(along, frame.level_at.xyz);
    if frame.edge.w > 0.0 && abs(slant) > 0.05 {
        let t = dot(frame.edge.xyz - start, frame.level_at.xyz) / slant;
        let q = start + along * t;
        let w = frame.edge.w * kept_of(frame.level_at.w, t * frame.pixel);
        if w > 0.0 { start += w * vec3f(waves(q, 1.0, 94u), waves(q, 1.0, 95u), waves(q, 1.0, 96u)); }
    }
    var h: Hit;
    var at: vec3f;
    var c: f32;
    var grain = 1.0;
    var whole = 0.0;
    var escape: f32;
    var straight: f32;
    var reach: f32;
    var weight: vec2f;
    var change = vec2f(0.0);
    var done = false;
    for (var goal = BEAM; goal <= SPREAD; goal++) {
        var here = start;
        var toward = along;
        var near = 0.0;
        var far = FAR;
        // For the ways out: how much the detector favours the way, what a wide flat face would let through, how far such
        // electrons get, what the share counts for, and whether it is one of those that were spread out inside.
        var taken = 0.0;
        var plain = 0.0;
        var decay = 1.0;
        var by = 1.0;
        var wide = false;
        if goal == AGAIN {
            // From this far away rounding is coarser than the depths that count. Look again from close by.
            if h.t * 3e-7 <= 0.05 * escape { continue; }
            here = at;
            far = 1e-5 * h.t;
            near = -far;
        } else if goal >= STRAIGHT {
            // A place on the straight way chosen as if the face went on for ever, so that every electron counts the same.
            // Where the beam only grazes the face it seldom gets that deep, and evenly chosen places are better.
            let grazes = c < 1.5 * escape / straight;
            let sure = select(4.0 * c, 0.0, grazes);
            let bit = select(EVEN, 1.0 + EVEN, grazes) * escape / straight;
            var which = 0.0;
            if goal == SPREAD { which = roll(); }
            var out = anywhere();
            var deep = straight;
            decay = escape;
            if goal == STRAIGHT {
                if !grazes { out = normalize(h.normal + out * 0.99999); }
                let up = max(dot(out, h.normal), 1e-4);
                var path = -log(1.0 - roll());
                deep = path * escape * up / c;
                if grazes {
                    deep = straight * roll();
                    path = select(FAR, deep * c / (escape * up), dot(out, h.normal) > 0.0);
                }
                if deep >= straight { continue; }
                plain = exp(-min(path, 80.0));
            } else {
                var up = dot(out, h.normal);
                if which < EVEN {
                    deep = straight * roll();
                } else {
                    wide = true;
                    decay = reach;
                    let above = which < EVEN + ABOVE;
                    if (up > 0.0) != above { out = -out; up = -up; }
                    by = select(1.0 - EVEN - ABOVE, ABOVE, above);
                }
                plain = select(0.0, exp(-deep * c / (decay * max(up, 1e-6))), up > 0.0);
            }
            if !wide { by = sure * plain + bit; }
            taken = 1.0 + frame.tower.w * dot(out, frame.tower.xyz);
            here = at + along * deep;
            toward = -out;
            near = -frame.scan.x;
            far = 0.0;
        }
        var g: Hit;
        shut = goal >= STRAIGHT;
        var met = trace(here, toward, near, far, false, NONE, select(EYE, BOUNCED, shut), &g);
        shut = false;
        if goal == AGAIN {
            if met { at += along * g.t; }
        } else if goal >= STRAIGHT {
            // The share that gets out. Everything behind the first face that is met from outside counts as filled.
            var share = 0.0;
            if met && (g.flags & 2u) == 0u { share = exp(g.t / decay); }
            if wide { change.y += taken * (share - plain) * 0.5 / by; }
            else { change.x += taken * (share - plain) / by; }
        } else {
            met = walk(here, toward, met, &g);
            if !met { done = true; break; }
            h = g;
            let s = solids[h.solid];
            var k = s.matter;
            if (h.flags & 1u) == 0u && s.skin != NONE { k = s.skin; }
            escape = matters[k].a.x;
            straight = matters[k].a.y;
            reach = matters[k].a.z;
            weight = matters[k].b.xy;
            let n = h.normal;
            c = -dot(along, n);
            if c <= 1e-4 { done = true; break; }
            let d = frame.tower.w * dot(n, frame.tower.xyz);
            let close = tails(straight * c / escape);
            let broad = tails(straight * c / reach);
            let flat_face = 0.5 * vec2f((0.5 - close.y + d * (1.0 / 3.0 - close.z)) / c, broad.x + d * broad.y);
            if matters[k].b.z > 0.0 {
                let spread = h.t * frame.pixel;
                let size = frame.level_at.w;
                let q = start + along * h.t;
                let big = kept_of(size, spread);
                let small = kept_of(0.5 * size, spread);
                if big > 0.0 { grain += matters[k].b.z * big * waves(q, 1.0, 97u); }
                if small > 0.0 { grain += matters[k].b.z * 0.6 * small * waves(q, 2.0, 98u); }
            }
            whole = grain * dot(weight, flat_face);
            // Walked shapes are smooth over far more than an escape depth.
            if s.kind > 5u { done = true; break; }
            at = start + along * h.t;
        }
    }
    if done { return whole; }
    return whole + grain * dot(weight, change);
}

fn through(at: vec2f) -> vec3f {
    let p = at / vec2f(frame.size) * 2.0 - 1.0;
    return normalize(frame.into + frame.right * p.x - frame.up * p.y);
}
struct Beam { eye: vec3f, along: vec3f }
// A ray through a place of the pupil, blurred by diffraction there.
fn beam(at: vec2f) -> Beam {
    if frame.pupil <= 0.0 && frame.soft <= 0.0 { return Beam(frame.eye, through(at)); }
    let u = vec4f(dealt(LENS), dealt(BLUR));
    let far = frame.soft * 0.5 * f32(frame.size.x) * sqrt(-2.0 * log(1.0 - u.z));
    let along = through(at + far * vec2f(cos(2.0 * PI * u.w), sin(2.0 * PI * u.w)));
    let sharp = dot(frame.sharp - frame.eye, frame.across) / dot(along, frame.across);
    if !(sharp > 0.0) { return Beam(frame.eye, along); }
    let r = frame.pupil * sqrt(u.x);
    let off = normalize(frame.right) * (r * cos(2.0 * PI * u.y)) + normalize(frame.up) * (r * sin(2.0 * PI * u.y));
    // Not from the sharp point minus the lens: both are far away, and their difference is not.
    return Beam(frame.eye + off, normalize(along * sharp - off));
}
// What lies behind the middle of a pixel: its distance; its entity, with bit 31 where the face looks up and bit 30
// where it was made by a cut; its normal; its cell in a lattice.
fn name(pixel: u32, at: vec2u) {
    var h: Hit;
    seen[pixel] = vec4f(-1.0, 0.0, 0.0, 0.0);
    if look(frame.eye, through(vec2f(at) + 0.5), &h) {
        let id = solids[h.solid].id | ((h.flags & 1u) << 30u) | select(0u, 1u << 31u, h.normal.z >= 0.0);
        seen[pixel] = vec4f(h.t, bitcast<f32>(id), bitcast<f32>(pack2x16snorm(h.normal.xy)), bitcast<f32>(h.cell));
    }
}
// The row that comes `y` rows after the first of this frame. A frame at rest may only have time for some of the rows. Spread
// over the picture they cost as much as the next ones, wherever the dear parts lie.
fn next_row(y: u32) -> u32 {
    let next = y + frame.start;
    if frame.lattice.x != 1u { return next; }
    return 8u * (next / 8u * frame.roots.w % ((frame.size.y + 7u) / 8u)) + next % 8u;
}
// The names come before the first samples of a picture: all of them, or those of the rows that are drawn next.
@compute @workgroup_size(8, 8)
fn names(@builtin(global_invocation_id) here: vec3u) {
    let id = vec2u(here.x, next_row(here.y));
    if all(id < frame.size) { name(id.y * frame.size.x + id.x, id); }
}
// For the outline of what is selected. `solids` and `nodes` hold nothing but that part here. `frame.samples` is its name
// if the names of this very picture are there already: where it is what one sees, no ray needs to look for it again.
@compute @workgroup_size(8, 8)
fn single(@builtin(global_invocation_id) here: vec3u) {
    if any(here.xy >= frame.size) { return; }
    var h: Hit;
    var out = vec2u(0u);
    let pixel = here.y * frame.size.x + here.x;
    let s = seen[pixel];
    let id = bitcast<u32>(s.y);
    if frame.samples != 0u && s.x >= 0.0 && (id & 0x3fffffffu) == frame.samples {
        out = vec2u(bitcast<u32>(select(-s.x, s.x, (id >> 31u) != 0u)), bitcast<u32>(s.z));
    } else if look(frame.eye, through(vec2f(here.xy) + 0.5), &h) {
        out = vec2u(bitcast<u32>(select(-h.t, h.t, h.normal.z >= 0.0)), pack2x16snorm(h.normal.xy));
    }
    alone[pixel] = out;
}
// The pixel that a thread draws, NONE outside the picture.
fn drawn(here: vec2u) -> vec2u {
    let id = vec2u(here.x, next_row(here.y)) * frame.lattice.x + frame.lattice.yz;
    return select(vec2u(NONE), id, all(id < frame.size));
}
// The dice and the ray for the sample `n`.
fn ray_for(id: vec2u, n: u32) -> Beam {
    dice = hash((id.y * frame.size.x + id.x) ^ hash(n ^ hash(frame.seed)));
    // The squares lie elsewhere in every frame.
    place = along_squares(id / frame.lattice.x + (vec2u(frame.seed, frame.seed >> 4u) & vec2u(15u)));
    return beam(vec2f(id) + dealt(PIXEL));
}
fn keep(id: vec2u, add: vec4f) {
    let pixel = id.y * frame.size.x + id.x;
    if frame.before == 0u { sum[pixel] = add; } else { sum[pixel] += add; }
    //# sum[pixel] = vec4f(f32(tally[COUNTED][0]), f32(tally[COUNTED][1]), f32(tally[COUNTED][2]), f32(tally[COUNTED][3]));
    //# seen[pixel] = vec4f(f32(tally[COUNTED][4]), 0.0, 0.0, 0.0);
}
// Samples of light.
@compute @workgroup_size(8, 8)
fn paint(@builtin(global_invocation_id) here: vec3u) {
    let id = drawn(here.xy);
    if id.x == NONE { return; }
    var add = vec4f(0.0);
    for (var k = 0u; k < frame.samples; k++) {
        let b = ray_for(id, frame.before + k);
        var c = light(b.eye, b.along);
        if !(c.x >= 0.0 && c.y >= 0.0 && c.z >= 0.0) { c = vec3f(0.0); }
        if frame.ceiling > 0.0 { c *= min(1.0, frame.ceiling / max(max(c.x, max(c.y, c.z)), 1e-9)); }
        add += vec4f(c, c.y * c.y);
    }
    keep(id, add);
}
// Samples of electrons.
@compute @workgroup_size(8, 8)
fn scan(@builtin(global_invocation_id) here: vec3u) {
    let id = drawn(here.xy);
    if id.x == NONE { return; }
    var add = vec4f(0.0);
    for (var k = 0u; k < frame.samples; k++) {
        let b = ray_for(id, frame.before + k);
        // Below zero now and then, so that the mean is right.
        var e = signal(b.eye, b.along);
        // One rare sample far above all others would drift through the moving picture as a blob. This takes about one part
        // in a hundred of the light with it.
        if frame.lattice.w == 1u { e = clamp(e, -12.0, 12.0); }
        add += vec4f(vec3f(e), e * e);
    }
    keep(id, add);
}
