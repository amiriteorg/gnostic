// Stress in solid things: see strain.rs, which says the same with more digits. Ways are micrometres, forces newtons, lengths
// metres. Every face between two boxes knows how far matter has moved there; what holds it against that is worked out from
// the sixteen boxes around it, and conjugate gradients look for where all forces balance.
struct Block {
  // Boxes along x, y and z, and where its first one is.
  n: vec4u,
  // Of one box, and how much it holds.
  step: vec4f,
  // Lamé's numbers in Pa for a stretch of a millionth, Pa for one kelvin, kg/m³.
  stiff: vec4f,
  // How fast the whole body gets along its axes, and Kelvin from which on it bears nothing.
  speed: vec4f,
  // The same around them, and its temperature if that is the same everywhere.
  turn: vec4f,
  // The boxes that its heat is worked out in: corner, size, how many, and where the first one is.
  heat_lo: vec4f, heat_step: vec4f, heat_n: vec4u,
  // Corner of the first box here, and its place in the pictures.
  lo: vec4f, at: vec4u,
}
struct All { blocks: u32, boxes: u32, sums: u32,
  // The box that somebody asks for.
  p: u32,
  block: array<Block, 24> }
@group(0) @binding(0) var<uniform> A: All;
// Share of each box that is filled.
@group(0) @binding(1) var<storage, read> fill: array<f32>;
// How far matter has moved, and along which way it goes on. Last the share of the box that holds.
@group(0) @binding(2) var<storage, read_write> moved: array<vec4f>;
@group(0) @binding(3) var<storage, read_write> way: array<vec4f>;
// What lies on it, and how much warmer it is.
@group(0) @binding(4) var<storage, read_write> load: array<vec4f>;
// What is not held yet, what holds against `way`, and how stiffly each face is held.
@group(0) @binding(5) var<storage, read_write> rest: array<vec4f>;
@group(0) @binding(6) var<storage, read_write> back: array<vec4f>;
@group(0) @binding(7) var<storage, read_write> hold: array<vec4f>;
// How far to go, how much of the last way to keep, two sums; then how much there is to hold; then the sums of each 64 boxes.
@group(0) @binding(8) var<storage, read_write> sums: array<vec4f>;
@group(1) @binding(0) var<storage, read> state: array<vec4f>;
@group(1) @binding(1) var pulls: texture_storage_3d<rgba16float, write>;
@group(1) @binding(2) var shears: texture_storage_3d<rgba16float, write>;
// The hardest pull among each 64 boxes in MPa and which of them it is; then the stress in the one that somebody asks for.
@group(1) @binding(3) var<storage, read_write> most: array<vec4f>;

const NONE = 0xffffffffu;
var<workgroup> part: array<vec4f, 64>;

fn block_of(c: u32) -> u32 {
  var b = 0u;
  for (var i = 1u; i < A.blocks; i++) { if (A.block[i].n.w <= c) { b = i; } }
  return b;
}
struct Place { c: u32, p: vec3u, ok: bool }
fn place(c: u32, b: u32) -> Place {
  let n = A.block[b].n;
  let i = c - n.w;
  let p = vec3u(i % n.x, i / n.x % n.y, i / (n.x * n.y));
  return Place(c, p, c < A.boxes && p.z < n.z);
}
// Around a box. One step beyond the first or the last layer is the very first box, which is empty like all at the border.
struct Near { o: u32, x: u32, y: u32, z: u32, X: u32, Y: u32, Z: u32, Xy: u32, Xz: u32, Yx: u32, Yz: u32, Zx: u32, Zy: u32, xy: u32, xz: u32, yz: u32 }
fn near(q: Place, b: u32) -> Near {
  let n = A.block[b].n;
  let f = n.w;
  let c = q.c;
  let low = q.p > vec3u(0u);
  let high = q.p + 1u < n.xyz;
  let s = vec3u(1u, n.x, n.x * n.y);
  return Near(c,
    select(f, c - s.x, low.x), select(f, c - s.y, low.y), select(f, c - s.z, low.z),
    select(f, c + s.x, high.x), select(f, c + s.y, high.y), select(f, c + s.z, high.z),
    select(f, c + s.x - s.y, high.x && low.y), select(f, c + s.x - s.z, high.x && low.z),
    select(f, c + s.y - s.x, high.y && low.x), select(f, c + s.y - s.z, high.y && low.z),
    select(f, c + s.z - s.x, high.z && low.x), select(f, c + s.z - s.y, high.z && low.y),
    select(f, c - s.x - s.y, low.x && low.y), select(f, c - s.x - s.z, low.x && low.z), select(f, c - s.y - s.z, low.y && low.z));
}
struct Pull { force: vec3f, hold: vec3f }
// What pulls the three lower faces of a box back: `u` is how far matter has moved around it, `t` how much warmer the box is
// and those before it along x, y and z.
struct Around { o: vec4f, x: vec4f, y: vec4f, z: vec4f, X: vec4f, Y: vec4f, Z: vec4f, Xy: vec4f, Xz: vec4f, Yx: vec4f, Yz: vec4f, Zx: vec4f, Zy: vec4f, xy: f32, xz: f32, yz: f32 }
fn pull(u: Around, t: vec4f, b: u32) -> Pull {
  let k = A.block[b];
  let h = k.step.xyz;
  let s = k.stiff;
  // Stretched, in the box and in those before it.
  let e = vec3f(u.X.x - u.o.x, u.Y.y - u.o.y, u.Z.z - u.o.z) / h;
  let ex = vec3f(u.o.x - u.x.x, u.Yx.y - u.x.y, u.Zx.z - u.x.z) / h;
  let ey = vec3f(u.Xy.x - u.y.x, u.o.y - u.y.y, u.Zy.z - u.y.z) / h;
  let ez = vec3f(u.Xz.x - u.z.x, u.Yz.y - u.z.y, u.o.z - u.z.z) / h;
  let one = vec3f(1.0);
  let here = u.o.w * (2.0 * s.y * e + s.x * dot(e, one) - s.z * t.x);
  let before = vec3f(
    u.x.w * (2.0 * s.y * ex.x + s.x * dot(ex, one) - s.z * t.y),
    u.y.w * (2.0 * s.y * ey.y + s.x * dot(ey, one) - s.z * t.z),
    u.z.w * (2.0 * s.y * ez.z + s.x * dot(ez, one) - s.z * t.w));
  // Skewed, at three edges of its own and at those beyond it.
  let wxy = 0.25 * (u.o.w + u.x.w + u.y.w + u.xy);
  let wxz = 0.25 * (u.o.w + u.x.w + u.z.w + u.xz);
  let wyz = 0.25 * (u.o.w + u.y.w + u.z.w + u.yz);
  let wxY = 0.25 * (u.Y.w + u.Yx.w + u.o.w + u.x.w);
  let wXy = 0.25 * (u.X.w + u.o.w + u.Xy.w + u.y.w);
  let wxZ = 0.25 * (u.Z.w + u.Zx.w + u.o.w + u.x.w);
  let wXz = 0.25 * (u.X.w + u.o.w + u.Xz.w + u.z.w);
  let wyZ = 0.25 * (u.Z.w + u.Zy.w + u.o.w + u.y.w);
  let wYz = 0.25 * (u.Y.w + u.o.w + u.Yz.w + u.z.w);
  let gxy = wxy * ((u.o.x - u.y.x) / h.y + (u.o.y - u.x.y) / h.x);
  let gxz = wxz * ((u.o.x - u.z.x) / h.z + (u.o.z - u.x.z) / h.x);
  let gyz = wyz * ((u.o.y - u.z.y) / h.z + (u.o.z - u.y.z) / h.y);
  let gxY = wxY * ((u.Y.x - u.o.x) / h.y + (u.Y.y - u.Yx.y) / h.x);
  let gXy = wXy * ((u.X.x - u.Xy.x) / h.y + (u.X.y - u.o.y) / h.x);
  let gxZ = wxZ * ((u.Z.x - u.o.x) / h.z + (u.Z.z - u.Zx.z) / h.x);
  let gXz = wXz * ((u.X.x - u.Xz.x) / h.z + (u.X.z - u.o.z) / h.x);
  let gyZ = wyZ * ((u.Z.y - u.o.y) / h.z + (u.Z.z - u.Zy.z) / h.y);
  let gYz = wYz * ((u.Y.y - u.Yz.y) / h.z + (u.Y.z - u.o.z) / h.y);
  let across = s.y * vec3f(
    (gxy - gxY) / h.y + (gxz - gxZ) / h.z,
    (gxy - gXy) / h.x + (gyz - gyZ) / h.z,
    (gxz - gXz) / h.x + (gyz - gYz) / h.y);
  let force = k.step.w * ((before - here) / h + across);
  let hh = h * h;
  let held = k.step.w * ((2.0 * s.y + s.x) * (vec3f(u.o.w) + vec3f(u.x.w, u.y.w, u.z.w)) / hh
    + s.y * vec3f((wxy + wxY) / hh.y + (wxz + wxZ) / hh.z, (wxy + wXy) / hh.x + (wyz + wyZ) / hh.z, (wxz + wXz) / hh.x + (wyz + wYz) / hh.y));
  return Pull(force, held);
}
fn moved_around(a: Near) -> Around {
  return Around(moved[a.o], moved[a.x], moved[a.y], moved[a.z], moved[a.X], moved[a.Y], moved[a.Z], moved[a.Xy], moved[a.Xz], moved[a.Yx],
    moved[a.Yz], moved[a.Zx], moved[a.Zy], moved[a.xy].w, moved[a.xz].w, moved[a.yz].w);
}
fn way_around(a: Near) -> Around {
  return Around(way[a.o], way[a.x], way[a.y], way[a.z], way[a.X], way[a.Y], way[a.Z], way[a.Xy], way[a.Xz], way[a.Yx],
    way[a.Yz], way[a.Zx], way[a.Zy], way[a.xy].w, way[a.xz].w, way[a.yz].w);
}
fn eased(r: vec3f, h: vec3f) -> vec3f { return select(vec3f(0.0), r / max(h, vec3f(1e-30)), h > vec3f(0.0)); }
fn gather(i: u32, group: u32) {
  workgroupBarrier();
  if (i != 0u) { return; }
  var s = vec4f(0.0);
  for (var k = 0u; k < 64u; k++) { s += part[k]; }
  sums[2u + group] = s;
}

// Kelvin at a place of a body, between the middles of the boxes that hold something.
fn warmth(b: u32, p: vec3f) -> f32 {
  let k = A.block[b];
  if (k.heat_n.w == NONE) { return k.turn.w; }
  let g = (p - k.heat_lo.xyz) / k.heat_step.xyz - 0.5;
  let f = floor(g);
  let part_ = g - f;
  var sum = vec2f(0.0);
  for (var i = 0u; i < 8u; i++) {
    let o = vec3i(i32(i & 1u), i32((i >> 1u) & 1u), i32(i >> 2u));
    let c = clamp(vec3i(f) + o, vec3i(0), vec3i(k.heat_n.xyz) - 1);
    let t = state[k.heat_n.w + u32(c.x) + k.heat_n.x * (u32(c.y) + k.heat_n.y * u32(c.z))].x;
    let w = select(1.0 - part_, part_, o == vec3i(1));
    if (t > 0.0) { sum += vec2f(t, 1.0) * (w.x * w.y * w.z + 1e-6); }
  }
  if (sum.y > 0.0) { return sum.x / sum.y; }
  return k.turn.w;
}
// How warm every box is, and how much of it still holds.
@compute @workgroup_size(64)
fn warm(@builtin(global_invocation_id) id: vec3u) {
  let c = id.x;
  let b = block_of(c);
  let q = place(c, b);
  if (!q.ok) { return; }
  let f = fill[c];
  var t = 0.0;
  var w = f;
  if (f > 0.0) {
    let k = A.block[b];
    let kelvin = warmth(b, k.lo.xyz + (vec3f(q.p) + 0.5) * k.step.xyz);
    t = kelvin - k.turn.w;
    w = f * clamp((k.speed.w - kelvin) / 20.0, 0.005, 1.0);
  }
  load[c].w = t;
  moved[c].w = w;
  way[c].w = w;
}
// What is not held yet, from the start: forces, weight and warmth may have changed.
@compute @workgroup_size(64)
fn renew(@builtin(global_invocation_id) id: vec3u, @builtin(local_invocation_index) i: u32, @builtin(workgroup_id) g: vec3u) {
  let c = id.x;
  let b = block_of(c);
  let q = place(c, b);
  part[i] = vec4f(0.0);
  if (q.ok) {
    let a = near(q, b);
    let k = A.block[b];
    let warmer = vec4f(load[a.o].w, load[a.x].w, load[a.y].w, load[a.z].w);
    let m = pull(moved_around(a), warmer, b);
    let none = pull(Around(vec4f(0.0, 0.0, 0.0, way[a.o].w), vec4f(0.0, 0.0, 0.0, way[a.x].w), vec4f(0.0, 0.0, 0.0, way[a.y].w), vec4f(0.0, 0.0, 0.0, way[a.z].w),
      vec4f(0.0), vec4f(0.0), vec4f(0.0), vec4f(0.0), vec4f(0.0), vec4f(0.0), vec4f(0.0), vec4f(0.0), vec4f(0.0), 0.0, 0.0, 0.0), warmer, b);
    // The body as a whole gives way to what does not balance.
    let mass = 0.5 * k.step.w * k.stiff.w * (fill[a.o] + vec3f(fill[a.x], fill[a.y], fill[a.z]));
    let off = (vec3f(q.p) - 0.5 * vec3f(k.n.xyz)) * k.step.xyz;
    let half_ = 0.5 * k.step.xyz;
    let fast = k.speed.xyz + vec3f(
      k.turn.y * (off.z + half_.z) - k.turn.z * (off.y + half_.y),
      k.turn.z * (off.x + half_.x) - k.turn.x * (off.z + half_.z),
      k.turn.x * (off.y + half_.y) - k.turn.y * (off.x + half_.x));
    let all = load[c].xyz - mass * fast;
    let w = pull(way_around(a), vec4f(0.0), b);
    let r = select(vec3f(0.0), all - m.force, m.hold > vec3f(0.0));
    hold[c] = vec4f(m.hold, 0.0);
    rest[c] = vec4f(r, 0.0);
    back[c] = vec4f(w.force, 0.0);
    let z = eased(r, m.hold);
    let bears = all - none.force;
    part[i] = vec4f(dot(way[c].xyz, w.force), dot(bears, eased(bears, m.hold)), dot(z, w.force), dot(z, r));
  }
  gather(i, g.x);
}
@compute @workgroup_size(64)
fn pulls_back(@builtin(global_invocation_id) id: vec3u, @builtin(local_invocation_index) i: u32, @builtin(workgroup_id) g: vec3u) {
  let c = id.x;
  let b = block_of(c);
  let q = place(c, b);
  part[i] = vec4f(0.0);
  if (q.ok) {
    let w = pull(way_around(near(q, b)), vec4f(0.0), b);
    back[c] = vec4f(w.force, 0.0);
    part[i] = vec4f(dot(way[c].xyz, w.force), dot(way[c].xyz, rest[c].xyz), 0.0, 0.0);
  }
  gather(i, g.x);
}
@compute @workgroup_size(64)
fn give(@builtin(global_invocation_id) id: vec3u, @builtin(local_invocation_index) i: u32, @builtin(workgroup_id) g: vec3u) {
  let c = id.x;
  part[i] = vec4f(0.0);
  if (c < A.boxes) {
    let far = sums[0].x;
    let w = way[c].xyz;
    let q = back[c].xyz;
    moved[c] = vec4f(moved[c].xyz + far * w, moved[c].w);
    let r = rest[c].xyz - far * q;
    rest[c] = vec4f(r, 0.0);
    let z = eased(r, hold[c].xyz);
    part[i] = vec4f(dot(w, q), 0.0, dot(z, q), dot(z, r));
  }
  gather(i, g.x);
}
@compute @workgroup_size(64)
fn lead(@builtin(global_invocation_id) id: vec3u) {
  let c = id.x;
  if (c >= A.boxes) { return; }
  way[c] = vec4f(eased(rest[c].xyz, hold[c].xyz) + sums[0].y * way[c].xyz, way[c].w);
}
fn total(i: u32) -> vec4f {
  var s = vec4f(0.0);
  for (var k = i; k < A.sums; k += 64u) { s += sums[2u + k]; }
  part[i] = s;
  workgroupBarrier();
  s = vec4f(0.0);
  if (i == 0u) { for (var k = 0u; k < 64u; k++) { s += part[k]; } }
  return s;
}
// How much of the last way to keep, so that the next step spoils nothing that it won.
@compute @workgroup_size(64)
fn keep(@builtin(local_invocation_index) i: u32) {
  let s = total(i);
  if (i != 0u) { return; }
  sums[0] = vec4f(0.0, select(0.0, -s.z / max(s.x, 1e-30), s.x > 1e-30), s.x, s.w);
  if (s.y > 0.0) { sums[1] = vec4f(s.y, 0.0, 0.0, 0.0); }
}
// How far to go along the new one.
@compute @workgroup_size(64)
fn far(@builtin(local_invocation_index) i: u32) {
  let s = total(i);
  if (i != 0u) { return; }
  sums[0].x = select(0.0, s.y / max(s.x, 1e-30), s.x > 1e-30);
}
// The hardest pull of all directions, from the pulls along the axes and what skews across them (O. K. Smith, 1961).
fn pulled(u: vec3f, v: vec3f) -> f32 {
  let mean = (u.x + u.y + u.z) / 3.0;
  let d = u - mean;
  let p = sqrt((dot(d, d) + 2.0 * dot(v, v)) / 6.0);
  if (p < 1e-9) { return mean; }
  let a = d / p;
  let b = v / p;
  let r = a.x * (a.y * a.z - b.x * b.x) - b.z * (b.z * a.z - b.x * b.y) + b.y * (b.z * b.x - a.y * b.y);
  return mean + 2.0 * p * cos(acos(clamp(0.5 * r, -1.0, 1.0)) / 3.0);
}
// What a box that holds all of this says about the stress around it: nothing if the surface runs through it, little beside one
// of those.
fn says(c: u32, n: vec4u) -> f32 {
  if (fill[c] < WHOLE) { return 0.0; }
  let s = vec3i(1, i32(n.x), i32(n.x * n.y));
  var cut = false;
  for (var i = 0; i < 27; i++) {
    let d = vec3i(i % 3, i / 3 % 3, i / 9) - 1;
    if (abs(d.x) + abs(d.y) + abs(d.z) == 3) { continue; }
    let f = fill[u32(i32(c) + d.x * s.x + d.y * s.y + d.z * s.z)];
    cut = cut || (f > 0.0 && f < WHOLE);
  }
  return select(1.0, 0.25, cut);
}
const WHOLE: f32 = 0.98;
// Stress in MPa in the middle of every box that holds something. `rest` and `back` keep it: they are worked out anew before
// the next step.
@compute @workgroup_size(64)
fn tell(@builtin(global_invocation_id) id: vec3u) {
  let c = id.x;
  let b = block_of(c);
  let q = place(c, b);
  if (!q.ok) { return; }
  let k = A.block[b];
  let f = fill[c];
  if (f <= 0.0) {
    rest[c] = vec4f(0.0);
    back[c] = vec4f(0.0);
    return;
  }
  // None that is filled lies at the border.
  let sx = 1u;
  let sy = k.n.x;
  let sz = k.n.x * k.n.y;
  let h = k.step.xyz;
  let s = k.stiff;
  let soft = moved[c].w / f;
  let o = moved[c].xyz;
  let X = moved[c + sx].xyz;
  let Y = moved[c + sy].xyz;
  let Z = moved[c + sz].xyz;
  let x = moved[c - sx].xyz;
  let y = moved[c - sy].xyz;
  let z = moved[c - sz].xyz;
  let Xy = moved[c + sx - sy].xyz;
  let Xz = moved[c + sx - sz].xyz;
  let Yx = moved[c + sy - sx].xyz;
  let Yz = moved[c + sy - sz].xyz;
  let Zx = moved[c + sz - sx].xyz;
  let Zy = moved[c + sz - sy].xyz;
  let XY = moved[c + sx + sy].xyz;
  let XZ = moved[c + sx + sz].xyz;
  let YZ = moved[c + sy + sz].xyz;
  let e = vec3f(X.x - o.x, Y.y - o.y, Z.z - o.z) / h;
  let along = 2.0 * s.y * e + s.x * (e.x + e.y + e.z) - s.z * load[c].w;
  // The mean of the four edges around it: differences that lie two boxes apart.
  let gyz = 0.25 * ((Z.y - z.y + YZ.y - Yz.y) / h.z + (Y.z - y.z + YZ.z - Zy.z) / h.y);
  let gxz = 0.25 * ((Z.x - z.x + XZ.x - Xz.x) / h.z + (X.z - x.z + XZ.z - Zx.z) / h.x);
  let gxy = 0.25 * ((Y.x - y.x + XY.x - Xy.x) / h.y + (X.y - x.y + XY.y - Yx.y) / h.x);
  let top = vec3f(6e4);
  let u = clamp(along * soft * 1e-6, -top, top);
  let v = clamp(s.y * vec3f(gyz, gxz, gxy) * soft * 1e-6, -top, top);
  rest[c] = vec4f(u, says(c, k.n));
  back[c] = vec4f(v, 0.0);
}
// The same as it is seen, and 1 where there is something: the card mixes what lies between, and what counts is the one
// divided by the other. Boxes that the surface cuts say little about the stress in them. There it is what the whole ones
// around them say, as a plane laid through them.
fn shown(c: u32) -> f32 {
  let b = block_of(c);
  let q = place(c, b);
  if (!q.ok) { return 0.0; }
  let k = A.block[b];
  let at = q.p + vec3u(k.at.x, 0u, 0u);
  let f = fill[c];
  if (f <= 0.0) {
    textureStore(pulls, at, vec4f(0.0));
    textureStore(shears, at, vec4f(0.0));
    return 0.0;
  }
  var u = rest[c].xyz;
  var v = back[c].xyz;
  if (rest[c].w < 1.0) {
    var all = 0.0;
    var mid = vec3f(0.0);
    var wide = vec3f(0.0);
    var skew = vec3f(0.0);
    var u0 = vec3f(0.0); var ux = vec3f(0.0); var uy = vec3f(0.0); var uz = vec3f(0.0);
    var v0 = vec3f(0.0); var vx = vec3f(0.0); var vy = vec3f(0.0); var vz = vec3f(0.0);
    for (var i = 0; i < 125; i++) {
      let o = vec3i(i % 5, i / 5 % 5, i / 25) - 2;
      let p = vec3i(q.p) + o;
      if (any(p < vec3i(0)) || any(p >= vec3i(k.n.xyz))) { continue; }
      let j = k.n.w + u32(p.x) + k.n.x * (u32(p.y) + k.n.y * u32(p.z));
      let r = rest[j];
      if (r.w <= 0.0) { continue; }
      let d = vec3f(o);
      let w = r.w / (1.0 + dot(d, d));
      let g = w * back[j].xyz;
      let e = w * r.xyz;
      all += w;
      mid += w * d;
      wide += w * d * d;
      skew += w * d.yzx * d.zxy;
      u0 += e; ux += d.x * e; uy += d.y * e; uz += d.z * e;
      v0 += g; vx += d.x * g; vy += d.y * g; vz += d.z * g;
    }
    if (all > 0.5) {
      mid /= all;
      // No plane where there is too little to lay it on.
      let a = wide / all - mid * mid + 0.02;
      let s = skew / all - mid.yzx * mid.zxy;
      let x = vec3f(a.y * a.z - s.x * s.x, s.x * s.y - s.z * a.z, s.z * s.x - a.y * s.y);
      let y = vec3f(x.y, a.x * a.z - s.y * s.y, s.y * s.z - a.x * s.x);
      let z = vec3f(x.z, y.z, a.x * a.y - s.z * s.z);
      let t = vec3f(dot(x, mid), dot(y, mid), dot(z, mid)) / dot(x, vec3f(a.x, s.z, s.y));
      let one = 1.0 + dot(t, mid);
      u = (one * u0 - t.x * ux - t.y * uy - t.z * uz) / all;
      v = (one * v0 - t.x * vx - t.y * vy - t.z * vz) / all;
    }
  }
  textureStore(pulls, at, vec4f(u, 1.0));
  textureStore(shears, at, vec4f(v, 1.0));
  if (c == A.p) {
    most[A.sums] = vec4f(u, 1.0);
    most[A.sums + 1u] = vec4f(v, 0.0);
  }
  // Splinters at the surface, and the boxes that something touches, say more about the boxes than about the thing.
  let sx = 1u;
  let sy = k.n.x;
  let sz = k.n.x * k.n.y;
  let touched = any(load[c].xyz != vec3f(0.0)) || any(load[c + sx].xyz != vec3f(0.0)) || any(load[c + sy].xyz != vec3f(0.0)) || any(load[c + sz].xyz != vec3f(0.0));
  return select(pulled(u, v), 0.0, f < 0.5 || touched);
}
@compute @workgroup_size(64)
fn show(@builtin(global_invocation_id) id: vec3u, @builtin(local_invocation_index) i: u32, @builtin(workgroup_id) g: vec3u) {
  part[i] = vec4f(shown(id.x), 0.0, 0.0, 0.0);
  workgroupBarrier();
  if (i != 0u) { return; }
  var best = vec2f(0.0);
  for (var k = 0u; k < 64u; k++) { if (part[k].x > best.x) { best = vec2f(part[k].x, f32(k)); } }
  most[g.x] = vec4f(best, 0.0, 0.0);
}
