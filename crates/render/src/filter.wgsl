// Smooths what is still noise and leaves alone what has settled: every pixel carries the variance of its own mean,
// and neighbours are only mixed in as far as that variance explains the difference. Off for measurements.
struct Params {
    size: vec2u, samples: u32, step: u32,
    // Cells smaller than pixels count as one surface. Whether `source` holds a picture to start from. Side of the
    // blocks in which only one pixel is new, 0 if none is. What fills the space between such cells, 0 if it stays apart.
    together: u32, prior: u32, side: u32, between: u32,
    sharp: vec4f, span: vec4f,
    into: vec4f, right: vec4f, up: vec4f,
    // The eye that `was` and its light were taken with, counted from the eye of now.
    old_eye: vec4f, old_into: vec4f, old_right: vec4f, old_up: vec4f,
    // Which pixel of a block is new; size of the old picture.
    new_one: vec2u, old_size: vec2u,
    // Samples behind each old pixel, 0 if every one carries its own number; and the most that are believed.
    old_samples: u32, most: f32, p1: u32, p2: u32,
}
@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> sum: array<vec4f>;
@group(0) @binding(2) var<storage, read> seen: array<vec4f>;
@group(0) @binding(3) var<storage, read> source: array<vec4f>;
@group(0) @binding(4) var<storage, read_write> goal: array<vec4f>;
// What the last picture saw; for `agree` what `news` found, and for `renew` what `agree` made of it.
@group(0) @binding(5) var<storage, read> was: array<vec4f>;

// Samples at rest until nothing is left of the picture in motion.
const PRIOR = 96.0;
fn bright(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
struct Face { id: u32, normal: vec3f, blur: f32 }
// The surface that cells smaller than pixels make together.
const CELLS = 0x3fffffffu;
// Radius in pixels over which the lens spreads what a pixel shows, from its depth along the ray.
fn blur(k: u32, t: f32) -> f32 {
    if params.sharp.w == 0.0 { return 0.0; }
    let at = (vec2f(vec2u(k % params.size.x, k / params.size.x)) + 0.5) / vec2f(params.size) * 2.0 - 1.0;
    let p = vec2f(at.x, -at.y);
    let q = p * params.span.xy;
    let here = select(0.0, sqrt(1.0 + dot(q, q)) / t, t > 0.0);
    return params.sharp.w * abs(here - params.sharp.x - dot(params.sharp.yz, p));
}
fn face(k: u32) -> Face { return named(seen[k], blur(k, seen[k].x)); }
fn named(s: vec4f, r: f32) -> Face {
    if s.x < 0.0 { return Face(0xffffffffu, vec3f(0.0, 0.0, 1.0), r); }
    let bits = bitcast<u32>(s.y);
    let n = unpack2x16snorm(bitcast<u32>(s.z));
    let up = select(-1.0, 1.0, (bits >> 31u) == 1u);
    var id = bits & 0x7fffffffu;
    // Far above the cells, a pixel sees one of thousands. They count as one surface there.
    if params.together == 1u && (bitcast<u32>(s.w) != 0xffffffffu || (params.between > 0u && (bits & 0x3fffffffu) == params.between)) {
        return Face(CELLS, vec3f(0.0, 0.0, 1.0), r); }
    return Face(id, vec3f(n, up * sqrt(max(1.0 - dot(n, n), 0.0))), r);
}
// How much what pixel `k` shows belongs to the same surface, from 0 to 1.
fn alike(own: Face, k: u32) -> f32 {
    let s = seen[k];
    let there = named(s, 0.0);
    var same = 0.0;
    if there.id == own.id {
        let c = max(dot(own.normal, there.normal), 0.0);
        let c4 = c * c * c * c;
        let c16 = c4 * c4 * c4 * c4;
        same = c16 * c16 * c16;
    }
    if own.blur <= 1.0 { return same; }
    // Out of focus there are no edges to keep.
    return mix(same, 1.0, smoothstep(1.0, 3.0, min(own.blur, blur(k, s.x))));
}

// A picture that is carried along: its light, then the spread of a single sample and how many samples there are.
fn packed(spread: f32, n: f32) -> f32 { return bitcast<f32>(pack2x16float(vec2f(min(spread, 6e4), n))); }
fn unpacked(w: f32) -> vec2f { return unpack2x16float(bitcast<u32>(w)); }

// Weights of four neighbours for a smooth curve through all of them, and for a straight line.
fn curve(f: f32) -> vec4f {
    return vec4f(((-0.5 * f + 1.0) * f - 0.5) * f, (1.5 * f - 2.5) * f * f + 1.0, ((-1.5 * f + 2.0) * f + 0.5) * f, (0.5 * f - 0.5) * f * f);
}
fn line(f: f32) -> vec4f { return vec4f(0.0, 1.0 - f, f, 0.0); }

// One over the angle from which on old light counts half, where there is little noise. See `calm`.
const TURNED = 160.0;
// Take over what the last picture knew about the places that this one shows.
@compute @workgroup_size(8, 8)
fn carry(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= params.size) { return; }
    let k = id.y * params.size.x + id.x;
    let own = face(k);
    let far = seen[k].x;
    let p = (vec2f(id.xy) + 0.5) / vec2f(params.size) * 2.0 - 1.0;
    let along = normalize(params.into.xyz + params.right.xyz * p.x - params.up.xyz * p.y);
    // The place, seen from where the eye was. The backdrop has only a direction.
    var q = along;
    if far > 0.0 { q = along * far - params.old_eye.xyz; }
    let depth = dot(q, params.old_into.xyz) / dot(params.old_into.xyz, params.old_into.xyz);
    var c = vec3f(0.0);
    var spread = 0.0;
    var n = 0.0;
    if depth > 0.0 && params.old_size.x > 0u {
        let x = dot(q, params.old_right.xyz) / (depth * dot(params.old_right.xyz, params.old_right.xyz));
        let y = -dot(q, params.old_up.xyz) / (depth * dot(params.old_up.xyz, params.old_up.xyz));
        let size = vec2f(params.old_size);
        let at = (vec2f(x, y) * 0.5 + 0.5) * size - 0.5;
        let i = vec2i(floor(at));
        let f = at - floor(at);
        let pixel = 2.0 * params.span.x / size.x;
        let lines = array(line(f.x), line(f.y));
        let curves = array(curve(f.x), curve(f.y));
        // Off by this much from the plane of the place itself, a neighbour still belongs to it.
        let slack = 1.5 * pixel * max(far, 0.0);
        var straight = vec4f(0.0);
        var smooth_ = vec3f(0.0);
        var got = 0.0;
        var low = vec3f(1e30);
        var high = vec3f(0.0);
        var all_there = true;
        if all(at > vec2f(-1.0)) && all(at < size) {
            for (var b = -1; b <= 2; b++) {
                for (var a = -1; a <= 2; a++) {
                    let j = i + vec2i(a, b);
                    if any(j < vec2i(0)) || any(j >= vec2i(params.old_size)) { all_there = false; continue; }
                    let m = u32(j.y) * params.old_size.x + u32(j.x);
                    let s = was[m];
                    let there = named(s, own.blur);
                    var fits = there.id == own.id;
                    if fits && far > 0.0 {
                        let v = (vec2f(j) + 0.5) / size * 2.0 - 1.0;
                        let to = normalize(params.old_into.xyz + params.old_right.xyz * v.x - params.old_up.xyz * v.y) * s.x;
                        fits = abs(dot(to - q, own.normal)) < slack + 0.02 * length(to - q) && dot(there.normal, own.normal) > 0.5;
                    }
                    // Far out of focus everything flows into everything.
                    fits = fits || own.blur > 6.0;
                    let light = source[m];
                    var info = vec2f(sqrt(max(light.w, 0.0) * f32(params.old_samples)), f32(params.old_samples));
                    if params.old_samples == 0u { info = unpacked(light.w); }
                    if !fits || info.y <= 0.0 { all_there = false; continue; }
                    let w = lines[0][a + 1] * lines[1][b + 1];
                    straight += w * vec4f(light.xyz, 1.0);
                    spread += w * info.x;
                    n += w * info.y;
                    smooth_ += curves[0][a + 1] * curves[1][b + 1] * light.xyz;
                    if w > 0.0 { low = min(low, light.xyz); high = max(high, light.xyz); }
                }
            }
        }
        got = straight.w;
        if got > 0.02 {
            // The curve swings a little beyond its points. Taken over from frame to frame that would grow into stripes.
            c = select(straight.xyz / got, clamp(smooth_, low, high), all_there);
            spread /= got;
            n = min(n / got, params.most);
            // A corner that is mostly hidden is not worth as much.
            n *= smoothstep(0.0, 0.5, got);
        } else { n = 0.0; spread = 0.0; }
    }
    goal[k] = vec4f(c, packed(spread, n));
}
// Bring in the samples of this frame. A reflection does not travel with the surface that shows it, so what was carried
// along may be out of date. The new samples around a pixel tell: as far as they differ from the old light at the same
// places by more than chance, the old light is moved towards them.
// Every block has one new pixel, so the difference is worked out once for each block: `goal` gets it for the surface
// that the new pixel shows, with the chance of it, below zero where there is too little to tell. The weights fall off
// evenly to all sides: a plain average turns ripples of two thirds of its width around, so that they would grow from
// frame to frame.
@compute @workgroup_size(8, 8)
fn news(@builtin(global_invocation_id) id: vec3u) {
    let first = id.xy * params.side + params.new_one;
    if any(first >= params.size) { return; }
    let k = first.y * params.size.x + first.x;
    let m = f32(params.samples);
    let side = i32(params.side);
    let own = face(k);
    var fresh = vec3f(0.0);
    var square = 0.0;
    var w = 0.0;
    var w2 = 0.0;
    for (var y = -3; y <= 3; y++) {
        for (var x = -3; x <= 3; x++) {
            let q = vec2i(first) + side * vec2i(x, y);
            if any(q < vec2i(0)) || any(q >= vec2i(params.size)) { continue; }
            let j = u32(q.y) * params.size.x + u32(q.x);
            let s = source[j];
            if unpacked(s.w).y <= 0.0 { continue; }
            let a = alike(own, j) * f32((4 - abs(x)) * (4 - abs(y)));
            let d = sum[j].xyz / m - s.xyz;
            fresh += a * d;
            let l = bright(d);
            square += a * l * l;
            w += a;
            w2 += a * a;
        }
    }
    // As many samples of equal weight would tell as much.
    let count = w * w / max(w2, 1e-9);
    if count <= 6.0 { goal[k] = vec4f(0.0, 0.0, 0.0, -1.0); return; }
    let d = fresh / w;
    let l = bright(d);
    // What chance alone would make of the difference of the means.
    let spread = unpacked(source[k].w).x;
    goal[k] = vec4f(d, max(square / w - l * l, spread * spread / m) / count);
}
// Blocks from one of the windows below to the next.
const APART = 6;
// A reflection that wanders over a wide area changes it a little in every frame, too little for one window of `news` to
// tell from chance. Twenty-five of them together can tell. What they agree on is taken over first, then what the own
// window says beyond that, each less the more it could be chance. Here too the weights fall off evenly to all sides, or
// a pattern would grow from frame to frame. `goal` gets the change that counts, and the spread of a single sample over
// the light there, below zero where nobody can tell.
@compute @workgroup_size(8, 8)
fn agree(@builtin(global_invocation_id) id: vec3u) {
    let first = id.xy * params.side + params.new_one;
    if any(first >= params.size) { return; }
    let k = first.y * params.size.x + first.x;
    let own = face(k);
    var wide = vec3f(0.0);
    var chance = 0.0;
    var usual = 0.0;
    var level = 0.0;
    var spread = 0.0;
    var w = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let q = vec2i(first) + i32(params.side) * APART * vec2i(x, y);
            if any(q < vec2i(0)) || any(q >= vec2i(params.size)) { continue; }
            let j = u32(q.y) * params.size.x + u32(q.x);
            let there = was[j];
            if there.w < 0.0 { continue; }
            let a = alike(own, j) * f32((3 - abs(x)) * (3 - abs(y)));
            wide += a * there.xyz;
            chance += a * a * there.w;
            usual += a * there.w;
            let old = source[j];
            let one = unpacked(old.w).x;
            level += a * bright(old.xyz);
            spread += a * one * one;
            w += a;
        }
    }
    let here = was[k];
    // The own window alone has a weight of 9.
    if w <= 18.0 { wide = vec3f(0.0); } else { wide = beyond(wide / w, chance / (w * w)); }
    var known = w > 18.0;
    if here.w >= 0.0 {
        // A window that got no bright sample looks calmer than it is. Trusted as such it would only ever make the
        // picture darker, so it counts as at least half as noisy as those around it.
        wide += beyond(here.xyz - wide, max(here.w, 0.5 * usual / w));
        known = true;
    }
    goal[k] = vec4f(wide, select(-1.0, sqrt(spread * w) / max(level, 1e-9), known));
}
// What is left of a difference when chance alone would make one with this variance.
fn beyond(d: vec3f, chance: f32) -> vec3f {
    let l = bright(d);
    return d * max(1.0 - 4.0 * chance / max(l * l, 1e-12), 0.0);
}
// What was seen from another side mirrored something else, so it is not worth as much: by how much it turned since.
fn turned(id: vec2u, far: f32) -> f32 {
    // The backdrop has only a direction.
    if far <= 0.0 { return 0.0; }
    let p = (vec2f(id) + 0.5) / vec2f(params.size) * 2.0 - 1.0;
    let along = normalize(params.into.xyz + params.right.xyz * p.x - params.up.xyz * p.y);
    return length(cross(normalize(along * far - params.old_eye.xyz), along)) * TURNED;
}
// Where every sample is far off the mean, old light that is a little wrong is still better than few samples, and is kept
// longer. The noise has to be that of the whole surroundings: by its own noise a dark pixel would keep its light longer
// than a bright one, and the picture would get darker. There is an end to it, or one rare bright sample would stay too long.
// Among cells smaller than pixels the samples differ because the cells do, and that pattern moves with the eye.
fn calm(noisy: f32, own: u32) -> f32 { return select(max(1.0 / sqrt(1.0 + noisy * noisy), 0.4), 1.0, own == CELLS); }
const NEXT = array<vec2i, 9>(vec2i(0), vec2i(1, 0), vec2i(-1, 0), vec2i(0, 1), vec2i(0, -1), vec2i(1, 1), vec2i(1, -1), vec2i(-1, 1), vec2i(-1, -1));
@compute @workgroup_size(8, 8)
fn renew(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= params.size) { return; }
    let k = id.y * params.size.x + id.x;
    let old = source[k];
    var c = old.xyz;
    var spread = unpacked(old.w).x;
    var n = unpacked(old.w).y;
    let m = f32(params.samples);
    let side = i32(params.side);
    if n > 0.0 {
        let own = face(k);
        let first = (vec2i(id.xy) / side) * side + vec2i(params.new_one);
        var best = vec4f(0.0, 0.0, 0.0, -1.0);
        var most = 0.5;
        // The own block nearly always shows the same surface. Beside an edge one of the next ones does.
        for (var r = 0u; r < 9u && most < 0.9; r++) {
            var steps = NEXT;
            let q = first + side * steps[r];
            if any(q < vec2i(0)) || any(q >= vec2i(params.size)) { continue; }
            let j = u32(q.y) * params.size.x + u32(q.x);
            let there = was[j];
            if there.w < 0.0 { continue; }
            let a = alike(own, j);
            if a > most { most = a; best = there; }
        }
        if best.w >= 0.0 { c = max(c + best.xyz, vec3f(0.0)); }
        let t = turned(id.xy, seen[k].x) * calm(max(best.w, 0.0), own.id);
        n /= 1.0 + t * t;
    }
    if all(id.xy % params.side == params.new_one) {
        let own_light = sum[k].xyz / m;
        let share = m / (m + n);
        let d = bright(own_light) - bright(c);
        if n <= 0.0 { spread = bright(own_light); }
        else { spread = sqrt((1.0 - share) * spread * spread + share * d * d * m); }
        c = mix(c, own_light, share);
        n += m;
    }
    goal[k] = vec4f(c, packed(spread, n));
}
// What was carried along, with the variance of its mean. Where nothing is known yet the neighbours stand in.
@compute @workgroup_size(8, 8)
fn gather(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= params.size) { return; }
    let k = id.y * params.size.x + id.x;
    let here = source[k];
    let info = unpacked(here.w);
    if info.y >= 6.0 { goal[k] = vec4f(here.xyz, info.x * info.x / info.y); return; }
    let own = face(k);
    var all_of = vec4f(0.0);
    var square = 0.0;
    var any_of = vec4f(0.0);
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let q = vec2i(id.xy) + vec2i(x, y);
            // What lies further off would weigh next to nothing.
            if x * x + y * y > 5 || any(q < vec2i(0)) || any(q >= vec2i(params.size)) { continue; }
            let j = u32(q.y) * params.size.x + u32(q.x);
            let s = source[j];
            let n = unpacked(s.w).y;
            if n <= 0.0 { continue; }
            let w = n * alike(own, j) * exp(-0.25 * f32(x * x + y * y));
            let l = bright(s.xyz);
            all_of += w * vec4f(s.xyz, 1.0);
            square += w * l * l;
            any_of += n * vec4f(s.xyz, 1.0);
        }
    }
    if all_of.w <= 1e-4 {
        let c = any_of.xyz / max(any_of.w, 1e-6);
        goal[k] = vec4f(c, bright(c) * bright(c));
        return;
    }
    let mean = all_of.xyz / all_of.w;
    let l = bright(mean);
    let v = max(square / all_of.w - l * l, 0.02 * l * l);
    // The fewer samples a pixel has, the more it leans on those around it.
    goal[k] = vec4f(mix(mean, here.xyz, info.y / 6.0), max(v, info.x * info.x / max(info.y, 1.0)));
}
// The mean, and the variance of its brightness.
@compute @workgroup_size(8, 8)
fn begin(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= params.size) { return; }
    let k = id.y * params.size.x + id.x;
    let n = f32(params.samples);
    let c = sum[k].xyz / n;
    var variance = max(sum[k].w / n - c.y * c.y, 0.0) / max(n - 1.0, 1.0);
    if params.samples < 12u {
        // Too few samples to know: take the spread among neighbours on the same surface.
        let own = face(k);
        var m = vec2f(0.0);
        var w = 0.0;
        for (var y = -2; y <= 2; y++) {
            for (var x = -2; x <= 2; x++) {
                let q = vec2i(id.xy) + vec2i(x, y);
                if (x == 0 && y == 0) || any(q < vec2i(0)) || any(q >= vec2i(params.size)) { continue; }
                let j = u32(q.y) * params.size.x + u32(q.x);
                let a = alike(own, j);
                let l = bright(sum[j].xyz / n);
                m += a * vec2f(l, l * l);
                w += a;
            }
        }
        if w > 0.0 { m /= w; } else { m = vec2f(bright(c), 2.0 * bright(c) * bright(c)); }
        // One pixel that is unlike all others is a rare bright sample, not a thing.
        let off = bright(c) - m.x;
        variance = max(max(m.y - m.x * m.x, off * off * smoothstep(2.0, 6.0, w)), 0.02 * m.x * m.x / n);
    }
    // The picture that the eye came to rest with is smooth already. The samples begin on top of it, and it fades out
    // as they come in.
    var old = 0.0;
    if params.prior == 1u { old = min(unpacked(source[k].w).y, 10.0) * (1.0 - smoothstep(0.0, PRIOR, n)); }
    let share = n / (n + old);
    var out = c;
    if old > 0.0 { out = mix(source[k].xyz, c, share); }
    goal[k] = vec4f(out, variance * share * share);
}

@compute @workgroup_size(8, 8)
fn smoothen(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= params.size) { return; }
    let k = id.y * params.size.x + id.x;
    let own = face(k);
    let here = source[k];
    let l = bright(here.xyz);
    var c = here.xyz * 0.25;
    var v = here.w * 0.0625;
    var w = 0.25;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            if x == 0 && y == 0 { continue; }
            let q = vec2i(id.xy) + vec2i(x, y) * i32(params.step);
            if any(q < vec2i(0)) || any(q >= vec2i(params.size)) { continue; }
            let j = u32(q.y) * params.size.x + u32(q.x);
            let there = source[j];
            let apart = l - bright(there.xyz);
            let a = select(0.125, 0.0625, x != 0 && y != 0) * alike(own, j)
                * exp(-apart * apart / (6.0 * (here.w + there.w) + 1e-10));
            c += a * there.xyz;
            v += a * a * there.w;
            w += a;
        }
    }
    goal[k] = vec4f(c / w, v / (w * w));
}
