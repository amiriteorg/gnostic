// Slow currents in a liquid whose surface lies still: what is warmer is lighter and rises, what is colder sinks. The steps of
// `flow.wgsl` have to be short enough for ripples; here the surface is a lid that lets everything slide along under it, and
// one step is as long as what flows needs for a part of a cube. Speeds and heat are those of `flow.wgsl`, in the same places
// and the same units, cubes per step of that, so that either can go on where the other stopped.
struct Drift {
  n: vec3u, count: u32,
  // How many steps of `flow.wgsl` one step here is; viscosity and weight for such a step; what the pressure of the last step
  // has to be multiplied with because this one is longer or shorter.
  long: f32, thick: f32, weight: f32, scale: f32,
  // Heat where the table begins, and how many places in it one heat of fusion is.
  from_: f32, per: f32,
  // 1 if the lowest layer stands on the bench.
  base: u32, p0: u32,
}
@group(0) @binding(0) var<uniform> D: Drift;
@group(0) @binding(1) var<storage, read> phi: array<f32>;
@group(0) @binding(2) var<storage, read> went: array<vec4f>;
@group(0) @binding(3) var<storage, read_write> goes: array<vec4f>;
// The first two are for `press.wgsl`; the others belong to `flow.wgsl`, whose next step wants to find them as they were.
@group(0) @binding(4) var<storage, read_write> work: array<vec4f>;
@group(0) @binding(5) var<storage, read_write> press: array<f32>;
@group(0) @binding(6) var<storage, read_write> note: array<atomic<u32>>;
// By which share the liquid is lighter than on average, and how much thicker it flows, for each heat.
@group(0) @binding(7) var<storage, read> floats: array<vec2f>;
// What is in a cube, or 0 before anyone has looked.
@group(0) @binding(8) var<storage, read_write> kinds: array<u32>;

const WET = 1u;
// Nothing slides along what is solid.
const SOLID = 2u;
const AIR = 3u;
const TOP = 2u;
const FAST = 19u;
const PLACES = 256u;
const X = vec3i(1, 0, 0);
const Y = vec3i(0, 1, 0);
const Z = vec3i(0, 0, 1);
fn axis(k: i32) -> vec3i { return vec3i(vec3(k) == vec3(0, 1, 2)); }
fn at(q: vec3i) -> u32 { return u32(q.x) + D.n.x * (u32(q.y) + D.n.y * u32(q.z)); }
fn outside(q: vec3i) -> bool { return any(q < vec3i(0)) || any(q >= vec3i(D.n)); }
fn kind(q: vec3i) -> u32 {
  if (outside(q)) { return select(AIR, SOLID, q.z < 0 && (D.base & 1u) != 0u); }
  return kinds[at(q)];
}
fn table(heat: f32) -> vec2f {
  let x = clamp((heat - D.from_) * D.per, 0.0, f32(PLACES - 1u) - 1e-3);
  let i = u32(x);
  return mix(floats[i], floats[i + 1u], x - f32(i));
}

// What is in every cube now.
@compute @workgroup_size(4, 4, 4)
fn sort(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= D.n)) { return; }
  let c = at(vec3i(id));
  press[c] *= D.scale;
  kinds[c] = select(select(AIR, select(SOLID, WET, went[c].w >= 0.5), phi[c] < 0.0), SOLID, work[c].w > 0.0);
}

// Nothing but what lifts it, where it stands.
@compute @workgroup_size(4, 4, 4)
fn lift(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= D.n)) { return; }
  let q = vec3i(id);
  if (kind(q) != WET || kind(q - Z) != WET) { return; }
  let c = at(q);
  goes[c].z += 0.5 * D.weight * (table(goes[c].w).x + table(goes[at(q - Z)].w).x);
}
// How fast the liquid passes the lower face of a cube along this axis.
fn passes(q: vec3i, a: i32) -> f32 {
  if (kind(q) != WET) { return 0.0; }
  return enters(q, went[at(q)].xyz, a);
}
// The same for a cube that is known to be wet and to have this speed.
fn enters(q: vec3i, own: vec3f, a: i32) -> f32 {
  if (kind(q - axis(a)) != WET) { return 0.0; }
  return dot(own, vec3f(axis(a)));
}
// The same beside a face where it is `own`: under the open surface it goes on as it is.
fn beside(q: vec3i, a: i32, own: f32) -> f32 {
  let one = kind(q);
  let two = kind(q - axis(a));
  if (one == SOLID || two == SOLID) { return 0.0; }
  if (one == AIR || two == AIR) { return own; }
  return dot(went[at(q)].xyz, vec3f(axis(a)));
}
fn slide(b2: f32, b1: f32, a: f32, f1: f32, f2: f32, s: f32) -> f32 {
  let x = -abs(s);
  let back = select(vec2f(f1, f2), vec2f(b1, b2), s >= 0.0);
  let on = select(b1, f1, s >= 0.0);
  let m = x * x - 1.0;
  return -x * m / 6.0 * back.y + 0.5 * (x + 2.0) * x * (x - 1.0) * back.x - (0.5 * (x + 2.0) * m + 1.0) * a
    + (x + 2.0) * (x + 1.0) * x / 6.0 * on;
}
// Heat of what passes the face between `b` and `f`, with `b2` behind and `f2` beyond: of third order where it is smooth, and
// without new highs and lows where it is not (Koren 1993).
fn through(b2: f32, b: f32, f: f32, f2: f32, s: f32) -> f32 {
  let up = select(f, b, s >= 0.0);
  let down = select(b, f, s >= 0.0);
  let step = down - up;
  if (abs(step) < 1e-7) { return up; }
  let r = (up - select(f2, b2, s >= 0.0)) / step;
  let k = max(0.0, min(2.0 * r, min((1.0 + 2.0 * r) / 3.0, 2.0)));
  return up + 0.5 * k * (1.0 - abs(s)) * step;
}
fn warm(q: vec3i, own: f32) -> f32 {
  if (kind(q) != WET) { return own; }
  return went[at(q)].w;
}
// The liquid carries its speed and its heat along, rubs on itself and on what is solid, and is lifted or drawn down.
@compute @workgroup_size(4, 4, 4)
fn carry(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= D.n)) { return; }
  let q = vec3i(id);
  let c = at(q);
  let own = went[c];
  if (kind(q) != WET) { goes[c] = own; return; }
  var heat = own.w;
  var low = own.w;
  var high = own.w;
  var u = vec3f(0.0);
  // Nothing below asks again whether this cube is wet. Translated by the old compiler of Direct3D (FXC) for a card by AMD
  // (Radeon 890M, driver of June 2025) the same question got the answer no inside the loops, and the liquid lost its heat.
  let mine = vec3f(enters(q, own.xyz, 0), enters(q, own.xyz, 1), enters(q, own.xyz, 2));
  for (var a = 0; a < 3; a++) {
    let to_ = axis(a);
    // Heat through both faces along this axis.
    let b1 = warm(q - to_, own.w);
    let f1 = warm(q + to_, own.w);
    let b2 = warm(q - 2 * to_, b1);
    let f2 = warm(q + 2 * to_, f1);
    let comes = dot(mine, vec3f(to_)) * D.long;
    let leaves = passes(q + to_, a) * D.long;
    heat += comes * (through(b2, b1, own.w, f1, comes) - own.w) - leaves * (through(b1, own.w, f1, f2, leaves) - own.w);
    if (comes > 0.0) { low = min(low, b1); high = max(high, b1); }
    if (leaves < 0.0) { low = min(low, f1); high = max(high, f1); }
    // Speed through the lower face.
    if (kind(q - to_) != WET) { continue; }
    let v = dot(own.xyz, vec3f(to_));
    let here = 0.5 * (table(own.w) + table(b1));
    var next = v;
    var rubs = 0.0;
    var holds = 0.0;
    // How far a wall along this face is from its middle, in cubes, if there is one: both cubes beside the face are wet.
    let d = clamp(-0.5 * (work[c].w + work[at(q - to_)].w), 0.25, 1.0);
    for (var k = 0; k < 3; k++) {
      let way = axis(k);
      let one = beside(q - way, a, v);
      let two = beside(q + way, a, v);
      // Two cubes on, past a wall, nothing is known.
      let far1 = beside(q - 2 * way, a, one);
      let far2 = beside(q + 2 * way, a, two);
      var s = v;
      if (k != a) { s = 0.25 * (dot(mine, vec3f(way)) + passes(q + way, k) + passes(q - to_, k) + passes(q - to_ + way, k)); }
      next += slide(far1, one, v, two, far2, clamp(s * D.long, -0.9, 0.9));
      if (k == a) { rubs += one + two - 2.0 * v; continue; }
      // What is held by a wall goes faster along a curve that bends: from nothing there through this speed and the next.
      // Along a straight line it would slide too easily, and at a few cubes to a skin a quarter too much heat with it.
      let low = kind(q - way) == SOLID || kind(q - way - to_) == SOLID;
      let high = kind(q + way) == SOLID || kind(q + way - to_) == SOLID;
      if (low && high) { holds += 2.0 / d; continue; }
      if (low || high) {
        holds += 1.0 + 1.0 / d;
        rubs += d / (1.0 + d) * select(one, two, low);
      }
      if (!low) { rubs += one - v; }
      if (!high) { rubs += two - v; }
    }
    let thick = D.thick * here.y;
    next += thick * rubs;
    if (a == 2) { next += D.weight * here.x; }
    // What a wall holds back can be more than there is in one long step.
    u += next / (1.0 + thick * holds) * vec3f(to_);
  }
  goes[c] = vec4f(u, clamp(heat, low, high));
}
// What the pressure has to balance, for `press.wgsl`.
@compute @workgroup_size(4, 4, 4)
fn aim(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= D.n)) { return; }
  let q = vec3i(id);
  let c = at(q);
  if (kind(q) != WET) { work[c].y = 0.0; press[c] = 0.0; return; }
  var sum = 0.0;
  var gone = 0.0;
  for (var k = 0; k < 3; k++) {
    let way = axis(k);
    if (kind(q - way) == WET) { sum += 1.0; gone -= dot(goes[c].xyz, vec3f(way)); }
    if (kind(q + way) == WET) { sum += 1.0; gone += dot(goes[at(q + way)].xyz, vec3f(way)); }
  }
  work[c].x = select(-gone, 0.0, sum == 0.0);
  work[c].y = 1.0 / max(sum, 1.0);
}
@compute @workgroup_size(4, 4, 4)
fn turn(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= D.n)) { return; }
  let q = vec3i(id);
  let c = at(q);
  if (kind(q) != WET) { return; }
  var u = vec3f(0.0);
  for (var k = 0; k < 3; k++) {
    let way = axis(k);
    if (kind(q - way) != WET) { continue; }
    u += (dot(goes[c].xyz, vec3f(way)) - (press[c] - press[at(q - way)])) * vec3f(way);
  }
  goes[c] = vec4f(u, goes[c].w);
  atomicMax(&note[TOP], u32(1e6 * min(length(u), 1e3)));
}
@compute @workgroup_size(1)
fn count() { atomicStore(&note[FAST], bitcast<u32>(1e-6 * f32(atomicExchange(&note[TOP], 0u)))); }
