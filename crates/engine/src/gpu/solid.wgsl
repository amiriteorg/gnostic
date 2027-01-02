// Bodies as the card sees them, for every program that follows a way through the room. Lengths are centimetres.
// A program that puts this in front of itself has the bindings `sides`, `bodies` and `state`, the melts in a picture
// `melts` that `soft` reads between its points, a uniform `V` that knows the room and the bench, and says with `WHOLE`
// whether it looks past the cut that opens bodies for the eye, and with `MELTS` whether anything may have melted.
struct Side { a: vec3f, c: f32, m: vec3f, kind: u32, b: vec3f, p0: f32, tip: vec3f, p1: f32, way: vec3f, p2: f32 }
struct Body {
  x: vec3f, first: u32,
  // For something that melts: the cosines of the angles at which it meets what it lies on, while its edge creeps on and
  // while it draws back.
  y: vec3f, keep: u32,
  z: vec3f, sides: u32,
  at: vec3f, reach: f32,
  lo: vec3f, cell: u32,
  step: vec3f, kelvin: f32,
  n: vec3u, face: u32,
  rough: f32, edge: f32, clear: u32, xray: f32,
  // One more than the layer where its form begins among the melts, or 0 for a body with a formula.
  mid: vec3f, melt: u32,
  // The face that it has where it is or was molten.
  box_: vec3f, bare: u32,
  // Milligrams of dye in a litre of it. For an inked liquid one more than the layer where its ink begins, and how many cubes
  // of that lie along one of its own.
  ink: vec4f,
}
const PI = 3.14159265;
const NONE = 0xffffffffu;
const FAR = 1e9;
const CUT = 1u;
const LAST = 2u;
const TIP = 4u;
// Stands for the surface of something that melts, which has no formula.
const SKIN = 0xfffffffeu;
var<private> seed: vec4u;
fn roll() -> vec4f {
  // Jarzynski and Olano, Hash Functions for GPU Rendering (2020).
  seed.w += 1u;
  var v = seed * 1664525u + 1013904223u;
  v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
  v ^= v >> vec4u(16u);
  v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
  return vec4f(v >> vec4u(8u)) / 16777216.0;
}

fn value(s: Side, p: vec3f) -> f32 {
  return dot(s.a * p, p) + s.m.x * p.x * p.y + s.m.y * p.x * p.z + s.m.z * p.y * p.z + dot(s.b, p) + s.c;
}
fn gradient(s: Side, p: vec3f) -> vec3f {
  return 2.0 * s.a * p + vec3f(s.m.x * p.y + s.m.y * p.z, s.m.x * p.x + s.m.z * p.z, s.m.y * p.x + s.m.z * p.y) + s.b;
}
// Where a way is inside; the first number is larger than the second if nowhere.
fn span(s: Side, o: vec3f, d: vec3f) -> vec2f {
  let q = dot(s.a * d, d) + s.m.x * d.x * d.y + s.m.y * d.x * d.z + s.m.z * d.y * d.z;
  let half = 0.5 * dot(gradient(s, o), d);
  let c = value(s, o);
  if (abs(q) < 1e-7) {
    if (abs(half) < 1e-12) { return select(vec2f(1.0, -1.0), vec2f(-FAR, FAR), c <= 0.0); }
    let t = -c / (2.0 * half);
    return select(vec2f(t, FAR), vec2f(-FAR, t), half > 0.0);
  }
  let disc = half * half - q * c;
  if (disc < 0.0) { return vec2f(1.0, -1.0); }
  let r = -(half + select(-1.0, 1.0, half >= 0.0) * sqrt(disc));
  let u = r / q;
  let w = select(c / r, 0.0, r == 0.0);
  let t = vec2f(min(u, w), max(u, w));
  if (q > 0.0) {
    if ((s.kind & TIP) != 0u && dot(o + d * 0.5 * (t.x + t.y) - s.tip, s.way) < 0.0) { return vec2f(1.0, -1.0); }
    return t;
  }
  return select(vec2f(-FAR, t.x), vec2f(t.y, FAR), dot(d, s.way) >= 0.0);
}
struct Meet { t: f32, side: u32 }
// The next border of one body after `start`; the way is in the body's own directions.
fn border(b: Body, o: vec3f, d: vec3f, start: f32, inside: bool) -> Meet {
  let nothing = Meet(FAR, NONE);
  var t = vec2f(-FAR, FAR);
  var who = vec2u(b.first);
  for (var i = 0u; i < b.keep; i++) {
    let s = span(sides[b.first + i], o, d);
    if (s.x > t.x) { t.x = s.x; who.x = b.first + i; }
    if (s.y < t.y) { t.y = s.y; who.y = b.first + i; }
    if (t.x >= t.y) { return nothing; }
  }
  if (t.y <= start) { return nothing; }
  var cut: array<vec2f, 4>;
  var by: array<vec2u, 4>;
  var cuts = 0u;
  var c = vec2f(-FAR, FAR);
  var w = vec2u(0u);
  for (var i = b.keep; i < b.sides; i++) {
    if (WHOLE && (sides[b.first + i].kind & 8u) != 0u) { continue; }
    let s = span(sides[b.first + i], o, d);
    if (s.x > c.x) { c.x = s.x; w.x = b.first + i; }
    if (s.y < c.y) { c.y = s.y; w.y = b.first + i; }
    if ((sides[b.first + i].kind & LAST) != 0u) {
      if (c.x < c.y && cuts < 4u) { cut[cuts] = c; by[cuts] = w; cuts++; }
      c = vec2f(-FAR, FAR);
    }
  }
  if (inside) {
    var out = Meet(t.y, who.y);
    for (var i = 0u; i < cuts; i++) {
      if (cut[i].x > start && cut[i].x < out.t) { out = Meet(cut[i].x, by[i].x); }
    }
    return out;
  }
  var at = Meet(max(t.x, start), who.x);
  var open = t.x <= start;
  for (var k = 0u; k <= cuts; k++) {
    for (var i = 0u; i < cuts; i++) {
      if (cut[i].x <= at.t && cut[i].y > at.t) { at = Meet(cut[i].y, by[i].y); open = false; }
    }
  }
  if (open || at.t >= t.y) { return nothing; }
  return at;
}
fn inner(b: Body, v: vec3f) -> vec3f { return vec3f(dot(b.x, v), dot(b.y, v), dot(b.z, v)); }
fn outer(b: Body, v: vec3f) -> vec3f { return b.x * v.x + b.y * v.y + b.z * v.z; }

// Something that melts: how far a place, counted in cubes, is from its surface; how molten it is there, and ever was.
fn melted(b: Body, g: vec3f) -> vec4f {
  let size = vec3f(textureDimensions(melts));
  let c = clamp(g, vec3f(0.5), vec3f(b.n) - 0.5);
  var m = textureSampleLevel(melts, soft, vec3f(c.xy, c.z + f32(b.melt - 1u)) / size, 0.0);
  // Below the middles of the lowest cubes it goes on as it comes down to the bench.
  if (V.bare == 0u && g.z < 0.5) {
    let next = textureSampleLevel(melts, soft, vec3f(c.xy, c.z + f32(b.melt)) / size, 0.0).x;
    let lean = unpack2x16snorm(b.keep);
    m.x += clamp(next - m.x, lean.x, lean.y) * (g.z - 0.5);
  }
  return m;
}
// Which way is out, from a smooth surface through all cubes around (cubic B-splines): what shines shows every kink.
fn melt_out(b: Body, p: vec3f) -> vec3f {
  let g = (p - b.lo) / b.step - 0.5;
  let i = floor(g);
  let f = g - i;
  let o = 1.0 - f;
  var w: array<vec3f, 4>;
  var d: array<vec3f, 4>;
  w[0] = o * o * o / 6.0;
  w[1] = (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0;
  w[2] = (4.0 - 6.0 * o * o + 3.0 * o * o * o) / 6.0;
  w[3] = f * f * f / 6.0;
  d[0] = -0.5 * o * o;
  d[1] = 1.5 * f * f - 2.0 * f;
  d[2] = 2.0 * o - 1.5 * o * o;
  d[3] = 0.5 * f * f;
  let from_ = vec3i(i) - 1;
  let last = vec3i(b.n) - 1;
  let lean = unpack2x16snorm(b.keep);
  var n = vec3f(0.0);
  for (var z = 0; z < 4; z++) {
    let deep = from_.z + z;
    for (var y = 0; y < 4; y++) {
      for (var x = 0; x < 4; x++) {
        let q = clamp(from_ + vec3i(x, y, z), vec3i(0), last);
        var v = textureLoad(melts, q + vec3i(0, 0, i32(b.melt) - 1), 0).x;
        if (deep < 0 && V.bare == 0u) {
          v += clamp(textureLoad(melts, q + vec3i(0, 0, i32(b.melt)), 0).x - v, lean.x, lean.y) * f32(deep);
        }
        n += v * vec3f(d[x].x * w[y].y * w[z].z, w[x].x * d[y].y * w[z].z, w[x].x * w[y].y * d[z].z);
      }
    }
  }
  return normalize(n + vec3f(0.0, 0.0, 1e-9));
}
// The next surface of something that melts, after `start`; from inside, where the way comes out again.
fn melt_border(b: Body, o: vec3f, d: vec3f, start: f32, most: f32, inside: bool) -> Meet {
  let nothing = Meet(FAR, NONE);
  let g = (o - b.lo) / b.step;
  let v = d / b.step;
  // Through the box of cubes.
  let one = 1.0 / select(v, vec3f(1e-12), abs(v) < vec3f(1e-12));
  let a = -g * one;
  let c = (vec3f(b.n) - g) * one;
  let low = min(a, c);
  let high = max(a, c);
  var t = max(max(low.x, low.y), max(low.z, start));
  let end = min(min(high.x, high.y), min(high.z, most));
  if (t >= end) { return nothing; }
  let cut = !WHOLE && b.sides > 0u;
  // A way that starts on the surface has to leave it first.
  var free = false;
  var from_ = vec2f(t, 0.0);
  for (var i = 0u; i < 96u; i++) {
    var f = melted(b, g + v * t).x;
    var side = SKIN;
    if (cut) {
      let away = -value(sides[b.first], o + d * t) / b.step.x;
      if (away > f) { f = away; side = b.first; }
    }
    if (inside) { f = -f; }
    if (f < 0.0 && (free || f < -0.35)) {
      if (free) { t = mix(from_.x, t, from_.y / (from_.y - f)); }
      return Meet(max(t, start), side);
    }
    free = free || f > 0.02;
    from_ = vec2f(t, max(f, 0.0));
    if (t >= end) { return nothing; }
    t = min(t + max(0.9 * f, 0.12) * b.step.x, end);
  }
  return nothing;
}

struct Hit { t: f32, body: u32, side: u32, p: vec3f }
fn within(i: u32, o: vec3f, d: vec3f, start: f32, inside: bool, best: ptr<function, Hit>) {
  let b = bodies[i];
  // From the point closest to the body, so that far-away eyes do not cost digits.
  let near = dot(b.mid - o, d);
  let c = o + d * near;
  let off = c - b.mid;
  if (dot(off, off) > b.reach * b.reach || near + b.reach < start || near - b.reach > (*best).t) { return; }
  if (MELTS && b.melt != 0u) {
    let m = melt_border(b, o, d, start, (*best).t, inside);
    if (m.side != NONE && m.t < (*best).t) { *best = Hit(m.t, i, m.side, o + d * m.t); }
    return;
  }
  let p = inner(b, c - b.at);
  let w = inner(b, d);
  let m = border(b, p, w, start - near, inside);
  if (m.side != NONE && m.t + near < (*best).t) { *best = Hit(m.t + near, i, m.side, p + w * m.t); }
}
// Kelvin inside a body, between the middles of the boxes that hold something, and nanometres of oxide on it there.
fn warmth(b: Body, p: vec3f) -> vec2f {
  if (b.cell == NONE) { return vec2f(b.kelvin, 0.0); }
  let g = (p - b.lo) / b.step - 0.5;
  let f = floor(g);
  let part = g - f;
  var sum = vec3f(0.0);
  for (var i = 0u; i < 8u; i++) {
    let o = vec3i(i32(i & 1u), i32((i >> 1u) & 1u), i32(i >> 2u));
    let c = clamp(vec3i(f) + o, vec3i(0), vec3i(b.n) - 1);
    let t = state[b.cell + u32(c.x) + b.n.x * (u32(c.y) + b.n.y * u32(c.z))].xz;
    let w = select(1.0 - part, part, o == vec3i(1));
    let k = w.x * w.y * w.z + 1e-6;
    if (t.x > 0.0) { sum += vec3f(t, 1.0) * k; }
  }
  if (sum.z > 0.0) { return sum.xy / sum.z; }
  // At the tip of a sliver that was joined to its neighbour: look one box around.
  for (var i = 0u; i < 27u; i++) {
    let o = vec3i(i32(i % 3u), i32((i / 3u) % 3u), i32(i / 9u)) - 1;
    let c = clamp(vec3i(round(g)) + o, vec3i(0), vec3i(b.n) - 1);
    let t = state[b.cell + u32(c.x) + b.n.x * (u32(c.y) + b.n.y * u32(c.z))].xz;
    if (t.x > 0.0) { return t; }
  }
  return vec2f(b.kelvin, 0.0);
}

// Kelvin of the bench. Outside the piece that is worked out it is as warm as the room.
fn stone(p: vec2f) -> f32 {
  if (V.slab_n.w == 0u) { return V.room; }
  let g = (p - V.slab.xy) / V.slab.zw - 0.5;
  let n = vec2i(V.slab_n.yz);
  if (any(g < vec2f(-0.5)) || any(g > vec2f(n) - 0.5)) { return V.room; }
  let c = vec2i(floor(g));
  let f = g - floor(g);
  var sum = 0.0;
  for (var i = 0; i < 4; i++) {
    let o = vec2i(i & 1, i >> 1);
    let q = clamp(c + o, vec2i(0), n - 1);
    let w = select(1.0 - f, f, o == vec2i(1));
    sum += w.x * w.y * state[V.slab_n.x + u32(q.x + n.x * q.y)].x;
  }
  return sum;
}
fn axes(n: vec3f) -> mat3x3f {
  let s = select(-1.0, 1.0, n.z >= 0.0);
  let a = -1.0 / (s + n.z);
  let b = n.x * n.y * a;
  return mat3x3f(vec3f(1.0 + s * n.x * n.x * a, s * b, -s * n.x), vec3f(b, s + n.y * n.y * a, -n.y), n);
}
