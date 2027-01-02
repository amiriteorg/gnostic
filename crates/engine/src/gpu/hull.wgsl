// Where bodies are in the way of the air. Centimetres, as everywhere around solid.wgsl.
struct Hull {
  lo: vec3f, h: f32,
  grid: vec3u, bodies: u32,
  // What the programs in front of this one ask for.
  slab: vec4f, slab_n: vec4u,
  room: f32, bare: u32, p0: u32, p1: u32,
}
@group(0) @binding(0) var<uniform> V: Hull;
@group(0) @binding(1) var<storage, read> sides: array<Side>;
@group(0) @binding(2) var<storage, read> bodies: array<Body>;
@group(0) @binding(3) var<storage, read> state: array<vec4f>;
@group(0) @binding(4) var<storage, read_write> open: array<vec4f>;
@group(0) @binding(5) var melts: texture_3d<f32>;
@group(0) @binding(6) var soft: sampler;

const WHOLE = true;
const MELTS = true;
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
// Whether a body stands between the middles of two cubes, from one to the other along `e`: it closes what lies halfway. So does
// a wall that is thinner than a cube and nowhere near there; where its middle lies inside a cube, the lower side of that is
// closed, and not the upper one as well.
fn shuts(b: Body, from_: vec3f, e: vec3f) -> bool {
  if (b.melt != 0u) { return holds(b, from_ + 0.5 * V.h * e); }
  let o = inner(b, from_ - b.at);
  let d = inner(b, e);
  var inside = holds(b, from_);
  let first = inside;
  var comes = 0.0;
  var t = 0.0;
  for (var k = 0; k < 2; k++) {
    let m = border(b, o, d, t, inside);
    if (!inside) {
      if (m.t >= V.h) { return false; }
      comes = m.t;
    } else {
      t = m.t;
      break;
    }
    t = m.t + 1e-4 * V.h;
    inside = true;
  }
  if (first) { return t >= 0.5 * V.h; }
  return t < 1.5 * V.h || comes <= 0.5 * V.h;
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
        let p = mid + V.h * (0.25 * (s * (2.0 * f32(k & 1u) - 1.0) + t * (2.0 * f32(k >> 1u) - 1.0)) - e);
        if (shuts(b, p, e)) { free -= 0.25 * e; who = i + 1u; }
      }
    }
  }
  free = max(free, vec3f(0.0));
  if (id.z == 0u && V.bare == 0u) { free.z = 0.0; }
  open[at(id)] = vec4f(free, f32(who));
}
