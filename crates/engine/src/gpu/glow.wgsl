// Heat that surfaces radiate at each other. Every piece of a surface looks around in a few random directions, more often
// straight ahead than sideways, and adds up what arrives. A surface sends what it glows with and throws back, in all
// directions, what it does not take.
// Everything is counted from what the room sends, which each body's own law already contains: where a way ends at no
// other body, nothing is added.
struct Look {
  bodies: u32, frame: u32, rays: u32, patches: u32,
  // Share of the new sum in the mean.
  keep: f32, room: f32, bare: u32, p0: u32,
  slab: vec4f, slab_n: vec4u,
  // Where the law of each body begins, the bench after the last one.
  laws: array<vec4u, 7>,
}
struct Patch {
  at: vec3f, cell: u32,
  out: vec3f, body: u32,
  // cm², and how many patches this one and the next ones make up for one box; only its first one says so.
  area: f32, run: u32,
  // m² per kg of its box, for each cm².
  weight: f32, p: u32,
}
@group(0) @binding(0) var<uniform> V: Look;
@group(0) @binding(1) var<storage, read> sides: array<Side>;
@group(0) @binding(2) var<storage, read> bodies: array<Body>;
@group(0) @binding(3) var<storage, read> state: array<vec4f>;
@group(0) @binding(4) var<storage, read> patches: array<Patch>;
@group(0) @binding(5) var<storage, read> law: array<f32>;
@group(0) @binding(6) var<storage, read_write> extra: array<vec4f>;
@group(0) @binding(7) var<storage, read_write> fresh: array<vec2f>;
@group(0) @binding(8) var melts: texture_3d<f32>;
@group(0) @binding(9) var soft: sampler;

const WHOLE = true;
const MELTS = true;
fn law_of(body: u32) -> u32 { return V.laws[body / 4u][body % 4u]; }
// Reflections that a way follows itself; what comes after them is known from the last pictures.
const TURNS = 8u;

struct Place { p: vec3f, n: vec3f, body: u32 }
// `warm` is its kelvin and its nanometres of oxide.
struct Seen { place: Place, warm: vec2f, cell: u32 }
// What lies in one direction before a surface: `u` picks the direction, more often straight ahead than sideways.
fn around(from_: Place, u: vec2f) -> Seen {
  let q = sqrt(u.x);
  let d = axes(from_.n) * vec3f(q * cos(2.0 * PI * u.y), q * sin(2.0 * PI * u.y), sqrt(1.0 - u.x));
  let o = from_.p;
  var best = Hit(FAR, NONE, NONE, vec3f(0.0));
  if (V.bare == 0u && from_.body != V.bodies && d.z < 0.0) {
    best = Hit(max(-o.z / d.z, 0.0), V.bodies, NONE, vec3f(0.0));
  }
  for (var i = 0u; i < V.bodies; i++) {
    // What touches this surface may begin a little below it; its own body begins above.
    if (i == from_.body) { within(i, o + from_.n * 5e-4, d, 0.0, false, &best); }
    else { within(i, o, d, -3e-3, false, &best); }
  }
  var s = Seen(Place(o + d * best.t, vec3f(0.0, 0.0, 1.0), best.body), vec2f(V.room, 0.0), NONE);
  if (best.body == NONE) { return s; }
  if (best.body == V.bodies) {
    s.place.p.z = 0.0;
    s.warm.x = stone(s.place.p.xy);
    let g = (s.place.p.xy - V.slab.xy) / V.slab.zw;
    if (all(g >= vec2f(0.0)) && all(g < vec2f(V.slab_n.yz))) { s.cell = V.slab_n.x + u32(g.x) + V.slab_n.y * u32(g.y); }
    return s;
  }
  let b = bodies[best.body];
  s.warm = warmth(b, best.p);
  var up: vec3f;
  if (best.side == SKIN) {
    up = melt_out(b, best.p);
  } else {
    let side = sides[best.side];
    up = normalize(gradient(side, best.p)) * select(1.0, -1.0, (side.kind & CUT) != 0u);
  }
  s.place.n = outer(b, up);
  if (b.cell != NONE) {
    // A box that the surface hardly touches is part of one beside or below it.
    for (var k = 0u; k < 3u; k++) {
      let c = clamp(vec3i(floor((best.p - (0.1 + 0.4 * f32(k)) * up * b.step - b.lo) / b.step)), vec3i(0), vec3i(b.n) - 1);
      s.cell = b.cell + u32(c.x) + b.n.x * (u32(c.y) + b.n.y * u32(c.z));
      if (extra[s.cell].z != 0.0) { break; }
    }
  }
  return s;
}

@compute @workgroup_size(64)
fn look(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= V.patches) { return; }
  let p = patches[id.x];
  let me = state[p.cell].xz;
  if (me.x <= 0.0) { fresh[id.x] = vec2f(0.0); return; }
  // Directions that fill the half space evenly in the long run (Roberts 2018), shifted differently for every piece.
  seed = vec4u(id.x, 5u, 77u, 0u);
  let shift = vec2u(roll().xy * 16777216.0) << vec2u(8u);
  let bench = p.body == V.bodies;
  var o = p.at;
  var n = p.out;
  if (!bench) {
    let b = bodies[p.body];
    o = b.at + outer(b, p.at);
    n = outer(b, p.out);
  }
  let mine = law_of(p.body);
  var sum = vec2f(0.0);
  for (var r = 0u; r < V.rays; r++) {
    let u = vec2f((shift + vec2u(3242174889u, 2447445414u) * (V.frame * V.rays + r)) >> vec2u(8u)) / 16777216.0;
    seed = vec4u(id.x, V.frame, r, 1u);
    var at = Place(o, n, p.body);
    var way = u;
    // Surfaces that the way came by, and how warm they are. Each throws back what it does not take, and how much that is
    // depends on the source that the way comes to in the end.
    var by: array<u32, TURNS>;
    var warm: array<vec2f, TURNS>;
    for (var turn = 0u; turn < TURNS; turn++) {
      let h = around(at, way);
      if (h.place.body == NONE) { break; }
      let whose = law_of(h.place.body);
      var sent = table_of(whose, GLOW, h.warm.x);
      if (h.warm.y > 0.0) { sent += film_glow(whose, h.warm.x, h.warm.y); }
      // And what the last surface throws back from farther on.
      if (turn + 1u == TURNS && h.cell != NONE) { sent += extra[h.cell].z - extra[h.cell].w; }
      for (var k = 0u; k < turn; k++) { sent *= 1.0 - takes(by[k], warm[k].x, h.warm.x, warm[k].y); }
      sum += vec2f(sent, sent * takes(mine, me.x, h.warm.x, me.y));
      by[turn] = whose;
      warm[turn] = h.warm;
      at = h.place;
      way = roll().xy;
    }
  }
  fresh[id.x] = sum / f32(V.rays);
}

@compute @workgroup_size(64)
fn gather(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= V.patches) { return; }
  let p = patches[id.x];
  if (p.run == 0u) { return; }
  var all_ = 0.0;
  var sum = vec2f(0.0);
  for (var i = 0u; i < p.run; i++) {
    let a = patches[id.x + i].area;
    all_ += a;
    sum += fresh[id.x + i] * a;
  }
  let was = extra[p.cell];
  let new_ = vec3f(sum.y * p.weight, sum / all_);
  extra[p.cell] = vec4f(was.x, mix(was.yzw, new_, V.keep));
}
