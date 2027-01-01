// Where bodies are in the way of the air, and the heat that they give it. Centimetres, as everywhere around solid.wgsl.
struct Hull {
  lo: vec3f, h: f32,
  grid: vec3u, bodies: u32,
  // What the programs in front of this one ask for.
  slab: vec4f, slab_n: vec4u,
  room: f32, bare: u32, patches: u32,
  // How much wider one watt makes the air in one cube, per second.
  each: f32,
  // Seconds in a step.
  dt: f32, p0: f32, p1: f32, p2: f32,
}
struct Patch { at: vec3f, cell: u32, out: vec3f, body: u32, area: f32, run: u32, weight: f32, p: u32 }
@group(0) @binding(0) var<uniform> V: Hull;
@group(0) @binding(1) var<storage, read> sides: array<Side>;
@group(0) @binding(2) var<storage, read> bodies: array<Body>;
@group(0) @binding(3) var<storage, read> state: array<vec4f>;
@group(0) @binding(4) var<storage, read> patches: array<Patch>;
// W/m² that go off into the air, for every body at even steps of its temperature, those of the bench last.
@group(0) @binding(5) var<storage, read> warms: array<f32>;
@group(0) @binding(6) var<storage, read_write> open: array<vec4f>;
@group(0) @binding(7) var<storage, read_write> heats: array<atomic<i32>>;
@group(0) @binding(8) var<storage, read> was: array<f32>;
@group(0) @binding(9) var melts: texture_3d<f32>;
@group(0) @binding(10) var soft: sampler;

const WHOLE = true;
const STEPS = 2025u;
const COLD = 200.0;
const HOT = 4248.0;
fn at(q: vec3u) -> u32 { let m = V.grid + 1u; return q.x + m.x * (q.y + m.y * q.z); }
fn holds_side(s: Side, p: vec3f) -> bool {
  return value(s, p) <= 0.0 && ((s.kind & TIP) == 0u || dot(p - s.tip, s.way) >= 0.0);
}
// Whether a place in the room is inside a body.
fn holds(b: Body, room: vec3f) -> bool {
  if (b.melt != 0u) {
    let g = (room - b.lo) / b.step;
    return all(g >= vec3f(0.0)) && all(g <= vec3f(b.n)) && melted(b, g).x < 0.0;
  }
  let p = inner(b, room - b.at);
  for (var i = 0u; i < b.keep; i++) {
    if (!holds_side(sides[b.first + i], p)) { return false; }
  }
  var all_ = true;
  for (var i = b.keep; i < b.sides; i++) {
    let s = sides[b.first + i];
    if ((s.kind & 8u) != 0u) { continue; }
    all_ = all_ && holds_side(s, p);
    if ((s.kind & LAST) != 0u) {
      if (all_) { return false; }
      all_ = true;
    }
  }
  return true;
}
@compute @workgroup_size(4, 4, 4)
fn stand(@builtin(global_invocation_id) id: vec3u) {
  if (any(id > V.grid)) { return; }
  var free = vec3f(1.0);
  var who = 0u;
  let mid = V.lo + (vec3f(id) + 0.5) * V.h;
  for (var i = 0u; i < V.bodies; i++) {
    let b = bodies[i];
    if (distance(mid, b.mid) > b.reach + V.h) { continue; }
    for (var a = 0u; a < 3u; a++) {
      let e = vec3f(vec3(a) == vec3(0u, 1u, 2u));
      let s = vec3f(vec3((a + 1u) % 3u) == vec3(0u, 1u, 2u));
      let t = vec3f(vec3((a + 2u) % 3u) == vec3(0u, 1u, 2u));
      for (var k = 0u; k < 4u; k++) {
        let p = mid + V.h * (0.25 * (s * (2.0 * f32(k & 1u) - 1.0) + t * (2.0 * f32(k >> 1u) - 1.0)) - 0.5 * e);
        if (holds(b, p)) { free -= 0.25 * e; who = i + 1u; }
      }
    }
  }
  free = max(free, vec3f(0.0));
  if (id.z == 0u && V.bare == 0u) { free.z = 0.0; }
  open[at(id)] = vec4f(free, f32(who));
}
// A cube that air can get into.
fn airy(q: vec3u) -> bool {
  let o = open[at(q)].xyz;
  return o.x + o.y + o.z + open[at(q + vec3u(1u, 0u, 0u))].x + open[at(q + vec3u(0u, 1u, 0u))].y + open[at(q + vec3u(0u, 0u, 1u))].z > 0.0;
}
@compute @workgroup_size(64)
fn give(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= V.patches) { return; }
  let s = patches[id.x];
  let kelvin = state[s.cell].x;
  if (kelvin <= 0.0) { return; }
  var p = s.at;
  var n = s.out;
  if (s.body != V.bodies) {
    let b = bodies[s.body];
    p = b.at + outer(b, p);
    n = outer(b, n);
  }
  let x = clamp((kelvin - COLD) * f32(STEPS - 1u) / (HOT - COLD), 0.0, f32(STEPS) - 1.001);
  let i = s.body * STEPS + u32(x);
  let watts = mix(warms[i], warms[i + 1u], fract(x)) * 1e-4 * s.area;
  if (watts == 0.0) { return; }
  // How much lighter air gets that is as warm as this, and how much lighter a cube gets in one step at most.
  let end = 1.0 - V.room / kelvin;
  let soon = 0.6 * watts / s.area * V.h * V.h * V.each * V.dt;
  // Into the cubes just outside, by how close they are.
  let g = (p + 0.75 * V.h * n - V.lo) / V.h - 0.5;
  let corner = vec3i(floor(g));
  let f = g - floor(g);
  var w: array<f32, 8>;
  var sum = 0.0;
  for (var k = 0; k < 8; k++) {
    let o = vec3i(k & 1, (k >> 1u) & 1, k >> 2u);
    let q = corner + o;
    if (any(q < vec3i(0)) || any(q >= vec3i(V.grid)) || !airy(vec3u(q))) { continue; }
    let v = select(1.0 - f, f, o == vec3i(1));
    w[k] = v.x * v.y * v.z;
    sum += w[k];
  }
  if (sum < 0.02) { return; }
  for (var k = 0; k < 8; k++) {
    if (w[k] == 0.0) { continue; }
    let q = vec3u(corner + vec3i(k & 1, (k >> 1u) & 1, k >> 2u));
    let c = q.x + V.grid.x * (q.y + V.grid.y * q.z);
    // Air that is nearly as warm as the surface takes hardly any more, and never gets warmer.
    var room = 1.0;
    if (soon * end > 0.0) { room = clamp((end - was[c]) * sign(end) / max(abs(soon), 0.1 * abs(end)), 0.0, 1.0); }
    atomicAdd(&heats[c], i32(round(1048576.0 * watts * V.each * room * w[k] / sum)));
  }
}
