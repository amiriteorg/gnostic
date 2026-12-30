// The line around the selected part. It runs just outside, where the part ends or bends away below something else.
// What merely lies on it has no line: there the same face goes on underneath.
struct Show {
    into: vec3f, deep: f32,         // how far one sees into a film
    right: vec3f, p0: u32,
    up: vec3f, p1: u32,
    size: vec2f, out: vec2f,        // pixels of the picture and of the window
    corner: vec2f, films: vec2u,    // of the picture in the window; entities that are films
}
@group(0) @binding(0) var<uniform> show: Show;
// What each pixel of the picture shows: how far away, and its name.
@group(0) @binding(1) var<storage, read> seen: array<vec4f>;

// For each pixel, how far away its ray would meet the part if that stood alone, 0 for a miss and below zero for a face
// that looks down; and the normal.
@group(1) @binding(0) var<storage, read> alone: array<vec2u>;
// What is made of it: which of the five by five pixels around could give this one the line, a bit for each. It hangs
// on the part and the eye alone, so it is worked out once for a picture.
@group(1) @binding(1) var<storage, read_write> found: array<u32>;
// The line is drawn on the tiles of 8 x 8 pixels that have such bits and nowhere else. The others are never read, so
// they keep whatever they held.
struct Draw { corners: u32, tiles: atomic<u32>, first_corner: u32, first_tile: u32 }
@group(1) @binding(2) var<storage, read_write> draw: Draw;
@group(1) @binding(3) var<storage, read_write> listed: array<vec2u>;
@group(0) @binding(2) var<storage, read> edges: array<u32>;
@group(0) @binding(3) var<storage, read> tiles: array<vec2u>;
@group(0) @binding(4) var<storage, read> rays: array<vec2u>; // `alone`, once it is done
var<workgroup> any_here: atomic<u32>;
// The part alone on a tile and two pixels around it: each place counted from the eye, with its distance, and the normal.
const WIDE = 12u;
var<workgroup> places: array<vec4f, 144>;
var<workgroup> normals: array<vec3f, 144>;
// Whether some of them show the part, some do not, and some lie off the face that the tile's first pixel shows.
const SOME = 1u;
const NOT_ALL = 2u;
const BENT = 4u;
var<workgroup> kinds: atomic<u32>;

fn index(p: vec2i) -> u32 { return u32(p.y) * u32(show.size.x) + u32(p.x); }
// A place so far along the ray of a pixel, counted from the eye, and how far that is.
fn place(p: vec2i, far: f32) -> vec4f {
    let v = (vec2f(p) + 0.5) / show.size * 2.0 - 1.0;
    return vec4f(normalize(show.into + show.right * v.x - show.up * v.y) * far, far);
}
@compute @workgroup_size(8, 8)
fn edge(
    @builtin(global_invocation_id) at: vec3u,
    @builtin(workgroup_id) tile: vec3u,
    @builtin(local_invocation_id) local: vec3u,
    @builtin(local_invocation_index) k: u32,
) {
    // Left as it was by the tile before, since setting all of the shared memory to zero takes longer than the search.
    if k == 0u { atomicStore(&kinds, 0u); atomicStore(&any_here, 0u); }
    workgroupBarrier();
    let one = vec2i(tile.xy * 8u);
    let first = alone[index(one)];
    let mine = place(one, abs(bitcast<f32>(first.x)));
    let face = vec3f(unpack2x16snorm(first.y), 0.0);
    let up = vec3f(face.xy, sqrt(max(1.0 - dot(face, face), 0.0)) * sign(bitcast<f32>(first.x)));
    // Places one pixel apart are farther from each other than six times this.
    let hair = 0.08 * mine.w * 2.0 * length(show.right) / show.size.x;
    var kind = 0u;
    for (var i = k; i < WIDE * WIDE; i += 64u) {
        let p = vec2i(tile.xy * 8u + vec2u(i % WIDE, i / WIDE)) - 2;
        var a = vec2u(0u);
        if all(p >= vec2i(0)) && all(p < vec2i(show.size)) {
            a = alone[index(p)];
            kind |= select(NOT_ALL, SOME, a.x != 0u);
            let d = place(p, abs(bitcast<f32>(a.x))) - mine;
            if a.y != first.y || abs(dot(d.xyz, up)) > hair || d.w < -0.4 * mine.w { kind |= BENT; }
        }
        let n = unpack2x16snorm(a.y);
        let t = bitcast<f32>(a.x);
        places[i] = place(p, abs(t));
        normals[i] = vec3f(n, sqrt(max(1.0 - dot(n, n), 0.0)) * sign(t));
    }
    atomicOr(&kinds, kind);
    workgroupBarrier();
    // Nothing of the part, or one flat face of it: there is no line, and no need to look for one.
    let plain = atomicLoad(&kinds) == NOT_ALL || atomicLoad(&kinds) == SOME;
    if !plain && all(at.xy < vec2u(show.size)) {
        let here = (local.y + 2u) * WIDE + local.x + 2u;
        let own = places[here];
        var near = 0u;
        for (var i = 0u; i < 25u; i++) {
            let q = here + i % 5u - 2u + WIDE * (i / 5u) - 2u * WIDE;
            if i == 12u || places[q].w == 0.0 { continue; }
            if own.w > 0.0 {
                let d = own.xyz - places[q].xyz;
                if dot(normals[q], normals[here]) > 0.8 && abs(dot(d, normals[q])) < 0.5 * length(d) { continue; }
            }
            near |= 1u << i;
        }
        found[index(vec2i(at.xy))] = near;
        atomicOr(&any_here, near);
    }
    workgroupBarrier();
    if k == 0u && atomicLoad(&any_here) != 0u { listed[atomicAdd(&draw.tiles, 1u)] = tile.xy; }
}
// Whether the selected part is what one sees there, or lies just below a film.
fn open_at(p: vec2i) -> bool {
    let a = place(p, abs(bitcast<f32>(rays[index(p)].x)));
    let s = seen[index(p)];
    let id = bitcast<u32>(s.y) & 0x3fffffffu;
    if s.x < 0.0 || s.x >= a.w * (1.0 - 1e-5) { return true; }
    let film = id != 0u && any(show.films == vec2u(id));
    return film && s.x >= a.w - show.deep * a.w / max(abs(a.z), 1e-9);
}
// How much of the line lies on this place of the picture, from 0 to 1. `wide` and `soft` in pixels of the picture.
fn line_at(p: vec2f, wide: f32, soft: f32) -> f32 {
    let here = vec2i(floor(p));
    let bits = edges[index(here)];
    if bits == 0u || rays[index(here)].x != 0u && open_at(here) { return 0.0; }
    var nearest = 9.0;
    for (var left = bits; left != 0u; left &= left - 1u) {
        let k = i32(firstTrailingBit(left));
        let q = here + vec2i(k % 5, k / 5) - 2;
        let away = length(max(abs(p - (vec2f(q) + 0.5)) - 0.5, vec2f(0.0)));
        if away < nearest && open_at(q) { nearest = away; }
    }
    return clamp((wide - nearest) / soft + 0.5, 0.0, 1.0);
}
struct Tile { @builtin(position) at: vec4f, @location(0) @interpolate(flat) tile: vec2u }
@vertex
fn tile(@builtin(vertex_index) k: u32, @builtin(instance_index) n: u32) -> Tile {
    // A pixel of the window wider on every side, so that rounding leaves no gap; `outline` keeps to its own tile.
    let side = vec2f(vec2u(k & 1u, k >> 1u));
    let at = (vec2f(tiles[n]) + side) * 8.0 / show.size * show.out + 2.0 * side - 1.0;
    let v = at / show.out * 2.0 - 1.0;
    return Tile(vec4f(v.x, -v.y, 0.0, 1.0), tiles[n]);
}
@fragment
fn outline(in: Tile) -> @location(0) vec4f {
    let p = (in.at.xy - show.corner) / show.out * show.size;
    if any(vec2u(floor(p)) / 8u != in.tile) { return vec4f(0.0); }
    // As wide on the screen whatever the size of the picture.
    let scale = show.size.x / show.out.x;
    return vec4f(1.0, 0.698, 0.141, line_at(p, 1.7 * scale, scale));
}
