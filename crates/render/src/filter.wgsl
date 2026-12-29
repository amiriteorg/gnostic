// Smooths what is still noise and leaves alone what has settled: every pixel carries the variance of its own mean,
// and neighbours are only mixed in as far as that variance explains the difference. Off for measurements.
struct Params { size: vec2u, samples: u32, step: u32, together: u32, p0: u32, p1: u32, p2: u32 }
@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> sum: array<vec4f>;
@group(0) @binding(2) var<storage, read> seen: array<vec4f>;
@group(0) @binding(3) var<storage, read> source: array<vec4f>;
@group(0) @binding(4) var<storage, read_write> goal: array<vec4f>;

fn bright(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
struct Face { id: u32, normal: vec3f }
fn face(k: u32) -> Face {
    let s = seen[k];
    if s.x < 0.0 { return Face(0xffffffffu, vec3f(0.0, 0.0, 1.0)); }
    let bits = bitcast<u32>(s.y);
    let n = unpack2x16snorm(bitcast<u32>(s.z));
    let up = select(-1.0, 1.0, (bits >> 31u) == 1u);
    var id = bits & 0x7fffffffu;
    // Far above the cells, a pixel sees one of thousands. They count as one surface there.
    if params.together == 1u && bitcast<u32>(s.w) != 0xffffffffu { return Face(0x3fffffffu, vec3f(0.0, 0.0, 1.0)); }
    return Face(id, vec3f(n, up * sqrt(max(1.0 - dot(n, n), 0.0))));
}
fn alike(a: Face, b: Face) -> f32 {
    if a.id != b.id { return 0.0; }
    return pow(max(dot(a.normal, b.normal), 0.0), 48.0);
}

// The mean, and the variance of its brightness.
@compute @workgroup_size(8, 8)
fn begin(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= params.size) { return; }
    let k = id.y * params.size.x + id.x;
    let n = f32(params.samples);
    let own = face(k);
    let c = sum[k].xyz / n;
    var variance = max(sum[k].w / n - c.y * c.y, 0.0) / max(n - 1.0, 1.0);
    if params.samples < 12u {
        // Too few samples to know: take the spread among neighbours on the same surface.
        var m = vec2f(0.0);
        var w = 0.0;
        for (var y = -2; y <= 2; y++) {
            for (var x = -2; x <= 2; x++) {
                let q = clamp(vec2i(id.xy) + vec2i(x, y), vec2i(0), vec2i(params.size) - 1);
                let j = u32(q.y) * params.size.x + u32(q.x);
                let a = alike(own, face(j));
                let l = bright(sum[j].xyz / n);
                m += a * vec2f(l, l * l);
                w += a;
            }
        }
        m /= max(w, 1e-6);
        variance = max(max(m.y - m.x * m.x, 0.0), 0.02 * m.x * m.x / n);
    }
    goal[k] = vec4f(c, variance);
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
            let a = select(0.125, 0.0625, x != 0 && y != 0) * alike(own, face(j))
                * exp(-apart * apart / (6.0 * (here.w + there.w) + 1e-10));
            c += a * there.xyz;
            v += a * a * there.w;
            w += a;
        }
    }
    goal[k] = vec4f(c / w, v / (w * w));
}
