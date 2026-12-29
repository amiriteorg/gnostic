// The path tracer of crates/reference in single precision. Positions are counted from a nearby origin that the
// program subtracts in double precision before anything reaches this shader.
// `a` and `b`: opposite corners of an upright box or a lattice's frame (kinds 5 and 4). For the others the middle and
// the half sizes in x and y, and the lower and the upper end in z. Counted this way a face near the origin is exact
// even on a large solid.
struct Solid {
    a: vec3f, kind: u32,
    b: vec3f, matter: u32,
    turn: vec2f, holes: vec2u,
    id: u32, pad0: u32, pad1: u32, pad2: u32,
}
struct Node { low: vec3f, next: u32, high: vec3f, count: u32 }
struct Matter { a: vec3f, kind: u32, b: vec3f, rough: f32, index: f32, deep: f32, kept: f32, pad: f32 }
struct Light { at: vec3f, p0: f32, u: vec3f, p1: f32, v: vec3f, p2: f32, radiance: vec3f, p3: f32 }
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
    clip: array<Clip, 4>,
    lamp: array<Light, 4>,
}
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

const PI = 3.14159265358979;
const FAR = 1e30;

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
// Entry and exit of a solid without its holes.
fn outer(s: Solid, o: vec3f, along: vec3f) -> vec2f {
    let z = ends(s.a.z, s.b.z, o.z, along.z);
    if s.kind >= 4u {
        return both(both(ends(s.a.x, s.b.x, o.x, along.x), ends(s.a.y, s.b.y, o.y, along.y)), z);
    }
    let p = turned(s.turn, o - vec3f(s.a.xy, 0.0));
    let d = turned(s.turn, along);
    let half = s.b.xy;
    var r: vec2f;
    switch s.kind {
        case 0u: { r = both(slab(p.x, d.x, half.x), slab(p.y, d.y, half.y)); }
        case 1u: { r = disc(p.xy, d.xy, half.x); }
        case 2u: {
            let e = vec2f(half.x, 0.0);
            r = either(disc(p.xy - e, d.xy, half.y), disc(p.xy + e, d.xy, half.y));
            r = either(r, both(slab(p.x, d.x, half.x), slab(p.y, d.y, half.y)));
        }
        default: {
            let c = vec3f(p.xy, o.z - 0.5 * (s.a.z + s.b.z));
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
// The way out at a point of the outer surface: through whichever face is nearest.
fn outward(s: Solid, at: vec3f) -> vec3f {
    let up = at.z - s.a.z > s.b.z - at.z;
    let lid = select(at.z - s.a.z, s.b.z - at.z, up);
    var gap: f32;
    var side: vec3f;
    if s.kind >= 4u {
        let low = at.xy - s.a.xy;
        let high = s.b.xy - at.xy;
        let g = min(abs(low), abs(high));
        if g.x < g.y { gap = g.x; side = vec3f(select(-1.0, 1.0, low.x > high.x), 0.0, 0.0); }
        else { gap = g.y; side = vec3f(0.0, select(-1.0, 1.0, low.y > high.y), 0.0); }
    } else {
        let q = turned(s.turn, at - vec3f(s.a.xy, 0.0));
        let half = s.b.xy;
        switch s.kind {
            case 0u: {
                let g = half - abs(q.xy);
                if g.x < g.y { gap = g.x; side = vec3f(way(q.x), 0.0, 0.0); }
                else { gap = g.y; side = vec3f(0.0, way(q.y), 0.0); }
            }
            case 1u: { gap = half.x - length(q.xy); side = unit2(q.xy); }
            case 2u: {
                let e = vec2f(q.x - clamp(q.x, -half.x, half.x), q.y);
                gap = half.y - length(e);
                side = unit2(e);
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

struct Hit { t: f32, solid: u32, normal: vec3f, flags: u32, cell: u32 } // flags: 1 cut, 2 from within
const NONE = 0xffffffffu;
fn turned(s: vec2f, v: vec3f) -> vec3f { return vec3f(s.y * v.x + s.x * v.y, -s.x * v.x + s.y * v.y, v.z); }
fn back(s: vec2f, v: vec3f) -> vec3f { return vec3f(s.y * v.x - s.x * v.y, s.x * v.x + s.y * v.y, v.z); }

// The stretch of a ray that the cuts leave, and the cut it enters through.
struct Left { start: f32, stop: f32, rate: f32, face: vec3f }
fn uncut(origin: vec3f, along: vec3f) -> Left {
    var l = Left(-FAR, FAR, 0.0, vec3f(0.0));
    for (var k = 0u; k < frame.clips; k++) {
        let c = frame.clip[k];
        let gap = dot(origin - c.at, c.normal);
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
// The wall of a hole at a place counted from its middle. It faces the hole.
fn lining(h: vec4f, e: vec2f) -> vec3f {
    if h.w < 0.0 { return unit2(-e); }
    if h.z - abs(e.x) < h.w - abs(e.y) { return vec3f(-way(e.x), 0.0, 0.0); }
    return vec3f(0.0, -way(e.y), 0.0);
}
// `shift` moves a part to its place in a lattice.
fn meet(i: u32, shift: vec2f, origin: vec3f, along: vec3f, left: Left, least: f32, far: f32, hit: ptr<function, Hit>) -> bool {
    let s = solids[i];
    let here = origin - vec3f(shift, 0.0);
    let o = outer(s, here, along);
    var t = o.x;
    var end = o.y;
    if t >= end || t > far || end <= least { return false; }
    var face = vec3f(0.0);
    var cut = false;
    if left.start > t { t = left.start; face = left.face; cut = true; }
    end = min(end, left.stop);
    // Where a cut runs along a face, rounding can leave a slice without thickness. It is not there.
    // Its thickness is taken across the cut, and the error is that of places as far from the origin as these.
    if (cut || end == left.stop) && (end - t) * left.rate <= 3e-7 * (length(origin) + min(length(s.a), length(s.b))) { return false; }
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
        if matters[s.matter].kind != 2u || out > far { return false; }
        if all(side == vec3f(0.0)) { side = outward(s, here + along * out); }
        *hit = Hit(out, i, side, 2u, NONE);
        return true;
    }
    if all(face == vec3f(0.0)) { face = outward(s, here + along * t); }
    *hit = Hit(t, i, face, select(0u, 1u, cut), NONE);
    return true;
}
// How far rounding can move a face along the ray.
fn blur(i: u32, origin: vec3f, t: f32) -> f32 {
    return 3e-7 * (min(t, 10.0) + length(origin) + min(length(solids[i].a), length(solids[i].b)));
}
// Two faces in one place, as on a cut or where solids touch: the later matter is there.
fn first(fresh: Hit, old: Hit, slack: f32) -> bool {
    if solids[fresh.solid].matter > solids[old.solid].matter { return fresh.t <= old.t + slack; }
    return fresh.t < old.t - slack || (fresh.t < old.t && solids[fresh.solid].matter == solids[old.solid].matter);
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
    let hair = 1e-6 * (length(origin) + min(leave, 10.0));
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

fn crosses(n: Node, origin: vec3f, inverse: vec3f, least: f32, far: f32) -> f32 {
    let a = (n.low - origin) * inverse;
    let b = (n.high - origin) * inverse;
    let l = min(a, b);
    let h = max(a, b);
    let near = max(max(l.x, l.y), max(l.z, least));
    let end = min(min(h.x, h.y), min(h.z, far)) * 1.000001;
    return select(FAR, near, near <= end);
}
// `any`: stop at the first thing met.
fn trace(origin: vec3f, along: vec3f, least: f32, most: f32, any_hit: bool, hit: ptr<function, Hit>) -> bool {
    let safe = select(along, vec3f(1e-20), abs(along) < vec3f(1e-20));
    let inverse = 1.0 / safe;
    var stack: array<u32, 32>;
    var top = 0u;
    let left = uncut(origin, along);
    // Nothing ends before `near`, nothing begins after `far`.
    let near = max(least, left.start);
    var far = min(most, left.stop);
    if near > far { return false; }
    var found = false;
    var k = 0u;
    if arrayLength(&nodes) == 0u || crosses(nodes[0], origin, inverse, near, far) >= FAR { return false; }
    loop {
        let n = nodes[k];
        if n.count == 0u {
            var a = k + 1u;
            var b = n.next;
            var da = crosses(nodes[a], origin, inverse, near, far);
            var db = crosses(nodes[b], origin, inverse, near, far);
            if db < da { let x = a; a = b; b = x; let y = da; da = db; db = y; }
            if da < FAR {
                if db < FAR && top < 32u { stack[top] = b; top++; }
                k = a;
                continue;
            }
        } else {
            for (var i = n.next; i < n.next + n.count; i++) {
                var h: Hit;
                let slack = select(0.0, blur(i, origin, far), found);
                var met = false;
                if solids[i].kind == 4u { met = lattice(i, origin, along, left, least, far + slack, &h); }
                else { met = meet(i, vec2f(0.0), origin, along, left, least, far + slack, &h); }
                if met
                    && (!found || first(h, *hit, slack)) {
                    *hit = h;
                    far = h.t;
                    found = true;
                    if any_hit { return true; }
                }
            }
        }
        if top == 0u { break; }
        top--;
        k = stack[top];
        // It may lie behind what has been found since.
        if crosses(nodes[k], origin, inverse, near, far) >= FAR {
            var alive = false;
            while top > 0u {
                top--;
                k = stack[top];
                if crosses(nodes[k], origin, inverse, near, far) < FAR { alive = true; break; }
            }
            if !alive { break; }
        }
    }
    return found;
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
fn value(m: Matter, i: vec3f, o: vec3f) -> vec3f {
    if i.z <= 0.0 || o.z <= 0.0 { return vec3f(0.0); }
    let h = normalize(i + o);
    switch m.kind {
        case 0u: { return m.a * i.z / PI; }
        case 1u: { return skin_value(i, o, h, m.rough) * metal(dot(i, h), m.a, m.b); }
        case 3u: {
            let skin = skin_value(i, o, h, m.rough) * clear(dot(i, h), m.index).x;
            let through = (1.0 - clear(i.z, m.index).x) * (1.0 - clear(o.z, m.index).x);
            return skin + through * m.a * i.z / (PI * m.index * m.index * (1.0 - m.a * m.kept));
        }
        case 4u: { return measured(i, o) * i.z; }
        default: { return vec3f(0.0); }
    }
}
fn skin_share(m: Matter, o: vec3f) -> f32 {
    switch m.kind {
        case 1u: { return 1.0; }
        case 3u: { return 0.1 + 0.8 * clear(o.z, m.index).x; }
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
fn choose(m: Matter, o: vec3f) -> vec3f {
    let u = vec3f(roll(), roll(), roll());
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

// A mask shows what lies just below it, tinted. On its own edge it shows only itself.
fn seen_matter(k: u32, at: vec3f, normal: vec3f) -> Matter {
    var m = matters[k];
    if m.kind != 5u { return m; }
    var base = vec3f(0.5);
    var h: Hit;
    if abs(normal.z) > 0.5 && trace(at, -normal, 1e-3 * m.deep, m.deep, false, &h) {
        let b = matters[solids[h.solid].matter];
        switch b.kind {
            case 1u: { base = metal(1.0, b.a, b.b); }
            case 0u, 3u: { base = b.a; }
            default: {}
        }
    }
    m.kind = 3u;
    m.a = base * m.a;
    return m;
}

struct Lamp { t: f32, cosine: f32 }
fn lamp_at(l: Light, origin: vec3f, along: vec3f) -> Lamp {
    let n = cross(l.u, l.v);
    let c = -dot(along, n) / length(n);
    if c <= 0.0 { return Lamp(FAR, 0.0); }
    let t = dot(l.at - origin, n) / dot(along, n);
    let q = origin + along * t - l.at;
    let inside = abs(dot(q, l.u)) <= dot(l.u, l.u) && abs(dot(q, l.v)) <= dot(l.v, l.v);
    return Lamp(select(FAR, t, t > 0.0 && inside), c);
}

fn light(start: vec3f, first: vec3f) -> vec3f {
    var origin = start;
    var along = first;
    var out = vec3f(0.0);
    var left = vec3f(1.0);
    var last = -1.0;
    var least = 0.0;
    for (var bounce = 0u; bounce < frame.bounces; bounce++) {
        var h: Hit;
        h.t = FAR;
        let met = trace(origin, along, least, FAR, false, &h);
        var lamp = Lamp(FAR, 0.0);
        var which = 0u;
        for (var k = 0u; k < frame.lights; k++) {
            let l = lamp_at(frame.lamp[k], origin, along);
            if l.t < lamp.t { lamp = l; which = k; }
        }
        if lamp.t < h.t {
            let l = frame.lamp[which];
            let direct = lamp.t * lamp.t / (lamp.cosine * 4.0 * length(cross(l.u, l.v)));
            var w = 1.0;
            if last >= 0.0 { w = last * last / (last * last + direct * direct); }
            return out + left * l.radiance * w;
        }
        if !met {
            // The eye sees the curtain, everything else the room.
            if bounce == 0u && frame.curtain.w > 0.0 { return frame.curtain.xyz; }
            return out + left * sky(along);
        }
        let at = origin + along * h.t;
        let m = seen_matter(solids[h.solid].matter, at, h.normal);
        least = 3e-6 * (h.t + length(at));
        if m.kind == 2u {
            let within = (h.flags & 2u) != 0u;
            if within { left *= exp(-m.a * h.t); }
            let n = select(h.normal, -h.normal, within);
            let index = select(m.index, 1.0 / m.index, within);
            let c = -dot(along, n);
            let f = clear(c, index);
            if roll() < f.x { along = normalize(along + 2.0 * c * n); }
            else {
                left *= index * index;
                along = normalize(along / index + n * (c / index - f.y));
            }
            origin = at;
            last = -1.0;
            continue;
        }
        // Rounding can put the place a hair inside the material, and a ray that starts there gets lost. Lift it out.
        let clear_of = at + h.normal * (0.5 * least);
        // So lifted it cannot meet its own face again, and whatever lies close by in a corner must be met.
        least = 0.0;
        let side = select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 1.0, 0.0), abs(h.normal.x) > 0.9);
        let t = normalize(cross(side, h.normal));
        let b = cross(h.normal, t);
        let o = -vec3f(dot(along, t), dot(along, b), dot(along, h.normal));
        if o.z <= 1e-6 { break; }
        for (var k = 0u; k < frame.lights; k++) {
            let l = frame.lamp[k];
            let to = l.at + l.u * (2.0 * roll() - 1.0) + l.v * (2.0 * roll() - 1.0) - at;
            let far = length(to);
            let d = to / far;
            let n = cross(l.u, l.v);
            let c = -dot(d, n) / length(n);
            let i = vec3f(dot(d, t), dot(d, b), dot(d, h.normal));
            if c <= 0.0 || i.z <= 0.0 { continue; }
            let direct = far * far / (c * 4.0 * length(n));
            let chance = density(m, i, o);
            let f = value(m, i, o) * direct / (direct * direct + chance * chance);
            var shade: Hit;
            if max(f.x, max(f.y, f.z)) > 0.0 && !trace(clear_of, d, least, far * 0.99999, true, &shade) {
                out += left * f * l.radiance;
            }
        }
        let i = choose(m, o);
        let p = density(m, i, o);
        if i.z <= 0.0 || p <= 0.0 { break; }
        left *= value(m, i, o) / p;
        if bounce > 3u {
            let stay = min(max(left.x, max(left.y, left.z)), 0.95);
            if roll() >= stay { break; }
            left /= stay;
        }
        origin = clear_of;
        along = normalize(t * i.x + b * i.y + h.normal * i.z);
        last = p;
    }
    return out;
}

fn through(at: vec2f) -> vec3f {
    let p = at / vec2f(frame.size) * 2.0 - 1.0;
    return normalize(frame.into + frame.right * p.x - frame.up * p.y);
}
// What lies behind the middle of a pixel: its distance; its entity, with bit 31 where the face looks up and bit 30
// where it was made by a cut; its normal; its cell in a lattice.
fn name(pixel: u32, at: vec2u) {
    var h: Hit;
    seen[pixel] = vec4f(-1.0, 0.0, 0.0, 0.0);
    if trace(frame.eye, through(vec2f(at) + 0.5), 0.0, FAR, false, &h) {
        let id = solids[h.solid].id | ((h.flags & 1u) << 30u) | select(0u, 1u << 31u, h.normal.z >= 0.0);
        seen[pixel] = vec4f(h.t, bitcast<f32>(id), bitcast<f32>(pack2x16snorm(h.normal.xy)), bitcast<f32>(h.cell));
    }
}
@compute @workgroup_size(8, 8)
fn paint(@builtin(global_invocation_id) here: vec3u) {
    let id = vec2u(here.x, here.y + frame.start);
    if any(id >= frame.size) { return; }
    let pixel = id.y * frame.size.x + id.x;
    if frame.before == 0u { name(pixel, id); }
    var add = vec4f(0.0);
    for (var k = 0u; k < frame.samples; k++) {
        let n = frame.before + k;
        dice = hash(pixel ^ hash(n ^ hash(frame.seed)));
        var c = light(frame.eye, through(vec2f(id) + vec2f(roll(), roll())));
        if !(c.x >= 0.0 && c.y >= 0.0 && c.z >= 0.0) { c = vec3f(0.0); }
        if frame.ceiling > 0.0 { c *= min(1.0, frame.ceiling / max(max(c.x, max(c.y, c.z)), 1e-9)); }
        add += vec4f(c, c.y * c.y);
    }
    if frame.before == 0u { sum[pixel] = add; } else { sum[pixel] += add; }
}
