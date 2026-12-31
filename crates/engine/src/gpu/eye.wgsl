// Light as an instrument receives it. A way is followed backwards from the pixel; at every surface the measured index of
// refraction decides how much is thrown back, let through or swallowed, and what is swallowed is also what glows.
// Lengths are centimetres, wavelengths micrometres, radiance W/m²/sr/µm.
struct Lamp { mid: vec3f, area: f32, u: vec3f, bright: f32, v: vec3f, p0: f32, out: vec3f, p1: f32 }
struct View {
  eye: vec3f, lens: f32,
  into: vec3f, focus: f32,
  right: vec3f, room: f32,
  up: vec3f, ambient: f32,
  size: vec2u, frame: u32, samples: u32,
  bodies: u32, band: u32, bounces: u32, lamps: u32,
  low: f32, high: f32, bench: f32, bare: u32,
  lamp: array<Lamp, 3>,
  // Bodies that glow enough to light others, one bit each, and how many.
  hot: u32, hots: u32, p0: u32, p1: u32,
}
struct Side { a: vec3f, c: f32, m: vec3f, kind: u32, b: vec3f, p0: f32, tip: vec3f, p1: f32, way: vec3f, p2: f32 }
struct Body {
  x: vec3f, first: u32,
  y: vec3f, keep: u32,
  z: vec3f, sides: u32,
  at: vec3f, reach: f32,
  lo: vec3f, cell: u32,
  step: vec3f, kelvin: f32,
  n: vec3u, face: u32,
  rough: f32, edge: f32, clear: u32, xray: f32,
  mid: vec3f, p: f32,
  box_: vec3f, p1: f32,
}
@group(0) @binding(0) var<uniform> V: View;
@group(0) @binding(1) var<storage, read> sides: array<Side>;
@group(0) @binding(2) var<storage, read> bodies: array<Body>;
@group(0) @binding(3) var<storage, read> state: array<vec2f>;
@group(0) @binding(4) var<storage, read> optic: array<vec2f>;
@group(0) @binding(5) var<storage, read_write> fresh: array<vec4f>;
@group(0) @binding(6) var<storage, read_write> seen: array<vec4f>;

const PI = 3.14159265;
const NONE = 0xffffffffu;
const FAR = 1e9;
const CUT = 1u;
const LAST = 2u;
const TIP = 4u;
// Tables of the index: visible every 5 nm from 380 nm, heat every 0.1 µm from 7.5 µm, at 12 temperatures.
const SEEN = 81u;
const WARM = 61u;
const LEVELS = 12u;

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

struct Hit { t: f32, body: u32, side: u32, p: vec3f }
fn within(i: u32, o: vec3f, d: vec3f, start: f32, inside: bool, best: ptr<function, Hit>) {
  let b = bodies[i];
  // From the point closest to the body, so that far-away eyes do not cost digits.
  let near = dot(b.mid - o, d);
  let c = o + d * near;
  let off = c - b.mid;
  if (dot(off, off) > b.reach * b.reach || near + b.reach < start || near - b.reach > (*best).t) { return; }
  let p = inner(b, c - b.at);
  let w = inner(b, d);
  let m = border(b, p, w, start - near, inside);
  if (m.side != NONE && m.t + near < (*best).t) { *best = Hit(m.t + near, i, m.side, p + w * m.t); }
}
fn nearest(o: vec3f, d: vec3f, most: f32, inside: u32) -> Hit {
  var best = Hit(most, NONE, NONE, vec3f(0.0));
  // Two micrometres: less than any surface here is flat.
  let start = 2e-4;
  if (inside != NONE) { within(inside, o, d, start, true, &best); return best; }
  for (var i = 0u; i < V.bodies; i++) { within(i, o, d, start, false, &best); }
  return best;
}
// The surface's direction. Every real edge is a little round, and that is where it catches the light.
fn normal(h: Hit) -> vec3f {
  let b = bodies[h.body];
  let s = sides[h.side];
  let sign = select(1.0, -1.0, (s.kind & CUT) != 0u);
  let own = normalize(gradient(s, h.p)) * sign;
  var n = own;
  if (b.edge > 0.0 && (s.kind & 8u) == 0u) {
    for (var i = 0u; i < b.sides; i++) {
      let j = b.first + i;
      if (j == h.side) { continue; }
      let q = sides[j];
      let cut = (q.kind & CUT) != 0u;
      if ((q.kind & 8u) != 0u) { continue; }
      let away = abs(value(q, h.p));
      if (away >= b.edge) { continue; }
      let g = normalize(gradient(q, h.p)) * select(1.0, -1.0, cut);
      let turn = clamp(1.0 - dot(own, g), 0.0, 1.0);
      let k = (1.0 - away / b.edge) * 0.7071 * turn;
      n = n * sqrt(1.0 - k * k) + g * k;
    }
  }
  return normalize(outer(b, n));
}

// Kelvin inside a body, between the middles of the boxes that hold something.
fn warmth(b: Body, p: vec3f) -> f32 {
  if (b.cell == NONE) { return b.kelvin; }
  let g = (p - b.lo) / b.step - 0.5;
  let f = floor(g);
  let part = g - f;
  var sum = vec2f(0.0);
  for (var i = 0u; i < 8u; i++) {
    let o = vec3i(i32(i & 1u), i32((i >> 1u) & 1u), i32(i >> 2u));
    let c = clamp(vec3i(f) + o, vec3i(0), vec3i(b.n) - 1);
    let t = state[b.cell + u32(c.x) + b.n.x * (u32(c.y) + b.n.y * u32(c.z))].x;
    let w = select(1.0 - part, part, o == vec3i(1));
    let k = w.x * w.y * w.z + 1e-6;
    if (t > 0.0) { sum += vec2f(t, 1.0) * k; }
  }
  if (sum.y > 0.0) { return sum.x / sum.y; }
  // At the tip of a sliver that was joined to its neighbour: look one box around.
  for (var i = 0u; i < 27u; i++) {
    let o = vec3i(i32(i % 3u), i32((i / 3u) % 3u), i32(i / 9u)) - 1;
    let c = clamp(vec3i(round(g)) + o, vec3i(0), vec3i(b.n) - 1);
    let t = state[b.cell + u32(c.x) + b.n.x * (u32(c.y) + b.n.y * u32(c.z))].x;
    if (t > 0.0) { return t; }
  }
  return b.kelvin;
}

fn slot(um: vec4f) -> vec4f {
  if (V.band == 0u) { return clamp((um - 0.38) * 200.0, vec4f(0.0), vec4f(f32(SEEN) - 1.001)); }
  return clamp((um - 7.5) * 10.0, vec4f(0.0), vec4f(f32(WARM) - 1.001)) + f32(SEEN);
}
struct Index { n: vec4f, k: vec4f }
// Four numbers one after the other, not in a loop: the compiler of Direct3D cannot write to a part of a vector in one.
fn between(a: u32, row: u32, f: f32, g: f32) -> vec2f {
  return mix(mix(optic[a], optic[a + 1u], f), mix(optic[a + row], optic[a + row + 1u], f), g);
}
fn index(which: u32, um: vec4f, kelvin: f32) -> Index {
  let x = slot(um);
  let i = vec4u(x);
  let f = fract(x);
  let y = clamp((kelvin - 250.0) / 300.0, 0.0, f32(LEVELS) - 1.001);
  let l = u32(y);
  let g = fract(y);
  let row = SEEN + WARM;
  let at = which * LEVELS * row + l * row;
  let a = between(at + i.x, row, f.x, g);
  let b = between(at + i.y, row, f.y, g);
  let c = between(at + i.z, row, f.z, g);
  let d = between(at + i.w, row, f.w, g);
  return Index(vec4f(a.x, b.x, c.x, d.x), vec4f(a.y, b.y, c.y, d.y));
}
fn planck(um: vec4f, kelvin: f32) -> vec4f {
  let x = min(14387.769 / (um * kelvin), vec4f(80.0));
  let l2 = um * um;
  return 1.191042972e8 / (l2 * l2 * um * (exp(x) - 1.0)) * select(vec4f(1.0), vec4f(0.0), x >= vec4f(80.0));
}
fn conductor(m: Index, c: f32) -> vec4f {
  let s2 = 1.0 - c * c;
  let n2 = m.n * m.n;
  let k2 = m.k * m.k;
  let t0 = n2 - k2 - s2;
  let ab = sqrt(t0 * t0 + 4.0 * n2 * k2);
  let a = sqrt(max(0.5 * (ab + t0), vec4f(0.0)));
  let t1 = ab + c * c;
  let t2 = 2.0 * a * c;
  let rs = (t1 - t2) / (t1 + t2);
  let t3 = c * c * ab + s2 * s2;
  let t4 = t2 * s2;
  return clamp(0.5 * (rs + rs * (t3 - t4) / max(t3 + t4, vec4f(1e-20))), vec4f(0.0), vec4f(1.0));
}
// From a clear medium into another; `ratio` is the index behind over the index in front.
fn glassy(ratio: vec4f, c: f32) -> vec4f {
  let s2 = (1.0 - c * c) / (ratio * ratio);
  let t = sqrt(max(1.0 - s2, vec4f(0.0)));
  let rs = (c - ratio * t) / (c + ratio * t);
  let rp = (ratio * c - t) / (ratio * c + t);
  return select(0.5 * (rs * rs + rp * rp), vec4f(1.0), s2 >= vec4f(1.0));
}

// Trowbridge and Reitz's surface of small ellipsoids, with Smith's shadows.
fn spread(nh: f32, a2: f32) -> f32 {
  let d = nh * nh * (a2 - 1.0) + 1.0;
  return a2 / (PI * d * d);
}
fn lambda(c: f32, a2: f32) -> f32 { return 0.5 * (sqrt(1.0 + a2 * (1.0 / (c * c) - 1.0)) - 1.0); }
fn axes(n: vec3f) -> mat3x3f {
  let s = select(-1.0, 1.0, n.z >= 0.0);
  let a = -1.0 / (s + n.z);
  let b = n.x * n.y * a;
  return mat3x3f(vec3f(1.0 + s * n.x * n.x * a, s * b, -s * n.x), vec3f(b, s + n.y * n.y * a, -n.y), n);
}
// A small mirror as seen from `v` (Heitz 2018); all in the surface's own directions.
fn facet(v: vec3f, a: f32, u: vec2f) -> vec3f {
  let h = normalize(vec3f(a * v.x, a * v.y, v.z));
  let l = h.x * h.x + h.y * h.y;
  let t1 = select(vec3f(1.0, 0.0, 0.0), vec3f(-h.y, h.x, 0.0) / sqrt(l), l > 0.0);
  let t2 = cross(h, t1);
  let r = sqrt(u.x);
  let p = 2.0 * PI * u.y;
  let x = r * cos(p);
  let s = 0.5 * (1.0 + h.z);
  let y = (1.0 - s) * sqrt(max(1.0 - x * x, 0.0)) + s * r * sin(p);
  let n = x * t1 + y * t2 + sqrt(max(1.0 - x * x - y * y, 0.0)) * h;
  return normalize(vec3f(a * n.x, a * n.y, max(n.z, 0.0)));
}
// `grey` is the share that comes back from below the gloss; only the bench has that.
struct Surface { n: vec3f, back: vec3f, m: Index, a: f32, grey: f32 }
const COAT = 0.35;
// What comes back towards `back` from `d`, with the cosine, and how likely the surface itself sends a way there.
fn answer(s: Surface, d: vec3f) -> array<vec4f, 2> {
  let ni = dot(s.n, d);
  let no = dot(s.n, s.back);
  if (ni <= 0.0 || no <= 0.0) { return array(vec4f(0.0), vec4f(0.0)); }
  let h = normalize(d + s.back);
  let a2 = s.a * s.a;
  let dd = spread(dot(s.n, h), a2);
  let lo = lambda(no, a2);
  let f = conductor(s.m, clamp(dot(h, s.back), 0.0, 1.0));
  var light = f * dd / (4.0 * no * (1.0 + lo + lambda(ni, a2)));
  var chance = dd / (4.0 * no * (1.0 + lo));
  if (s.grey > 0.0) {
    light += (1.0 - conductor(s.m, no)) * (1.0 - conductor(s.m, ni)) * s.grey / PI * ni;
    chance = COAT * chance + (1.0 - COAT) * ni / PI;
  }
  return array(light, vec4f(chance));
}
fn day(um: vec4f) -> vec4f {
  let x = clamp((um - 0.38) * 200.0, vec4f(0.0), vec4f(f32(SEEN) - 1.001));
  let at = arrayLength(&optic) - 2u * SEEN;
  let i = at + 2u * vec4u(x) + 1u;
  let a = vec4f(optic[i.x].y, optic[i.y].y, optic[i.z].y, optic[i.w].y);
  let b = vec4f(optic[i.x + 2u].y, optic[i.y + 2u].y, optic[i.z + 2u].y, optic[i.w + 2u].y);
  return mix(a, b, fract(x));
}
// The room behind everything, and the lamps in it.
fn wall(d: vec3f, um: vec4f) -> vec4f {
  if (V.band == 1u) { return planck(um, V.room); }
  // As `walls` in room.rs.
  return V.ambient * (0.16 + 0.84 * smoothstep(-0.15, 0.85, d.z)) * (1.0 - 0.38 * dot(d.xy, vec2f(0.8, 0.6))) * day(um);
}
// As `grain` in room.rs; here in centimetres.
fn knot(i: vec2i, k: u32) -> f32 {
  var h = (u32(i.x) * 0x9e3779b1u) ^ (u32(i.y) * 0x85ebca77u) ^ (k * 0xc2b2ae3du);
  h ^= h >> 15u; h *= 0x2c1b3c6du;
  h ^= h >> 12u; h *= 0x297a2d39u;
  h ^= h >> 15u;
  return f32(h >> 8u) / 16777216.0;
}
fn noise(p: vec2f, size: f32, k: u32) -> f32 {
  let a = p / size;
  let i = floor(a);
  let f = a - i;
  let u = f * f * (3.0 - 2.0 * f);
  let c = vec2i(i);
  return mix(mix(knot(c, k), knot(c + vec2i(1, 0), k), u.x), mix(knot(c + vec2i(0, 1), k), knot(c + vec2i(1, 1), k), u.x), u.y);
}
fn grain(p: vec2f) -> f32 {
  return 0.78 + 0.16 * noise(p, 3.1, 1u) + 0.12 * noise(p, 0.7, 2u) + 0.14 * noise(p, 0.11, 3u) + 0.9 * pow(noise(p, 0.043, 4u), 9.0);
}
fn lamp_at(i: u32, o: vec3f, d: vec3f) -> f32 {
  let l = V.lamp[i];
  let c = -dot(d, l.out);
  if (c <= 1e-4) { return FAR; }
  let t = dot(o - l.mid, l.out) / c;
  let p = o + d * t - l.mid;
  if (t > 1e-3 && abs(dot(p, l.u)) <= dot(l.u, l.u) && abs(dot(p, l.v)) <= dot(l.v, l.v)) { return t; }
  return FAR;
}
fn lit(s: Surface, p: vec3f, um: vec4f) -> vec4f {
  let r = roll();
  let i = min(u32(r.x * f32(V.lamps)), V.lamps - 1u);
  let l = V.lamp[i];
  let q = l.mid + l.u * (2.0 * r.y - 1.0) + l.v * (2.0 * r.z - 1.0) - p;
  let far = length(q);
  let d = q / far;
  let c = -dot(d, l.out);
  if (c <= 0.0 || dot(d, s.n) <= 0.0) { return vec4f(0.0); }
  let a = answer(s, d);
  let chance = far * far / (c * l.area * f32(V.lamps));
  if (all(a[0] <= vec4f(0.0)) || nearest(p, d, far - 1e-3, NONE).body != NONE) { return vec4f(0.0); }
  // Both ways of finding the lamp count, each where it is good.
  let w = chance * chance / (chance * chance + a[1].x * a[1].x);
  return a[0] * l.bright * day(um) * w / chance;
}

// The sides of a body's box that can be seen from a point, in cm², and a place on them.
fn facing(b: Body, p: vec3f) -> vec3f {
  let size = sides_of(b);
  let q = inner(b, p - b.mid);
  let beyond = vec3f(abs(q) > 0.5 * size);
  return beyond * vec3f(size.y * size.z, size.z * size.x, size.x * size.y);
}
fn sides_of(b: Body) -> vec3f { return b.box_; }
// How likely the glow is looked for in the direction `d`, for a body that is met there.
fn chance_of(b: Body, p: vec3f, d: vec3f) -> f32 {
  let area = facing(b, p);
  let all_ = area.x + area.y + area.z;
  if (all_ <= 0.0) { return 0.0; }
  let half = 0.5 * b.box_;
  let q = inner(b, p - b.mid);
  let w = inner(b, d);
  // Where the way enters the box, and through which side.
  let t = (-sign(w) * half - q) / select(w, vec3f(1e-9), abs(w) < vec3f(1e-9));
  let far = max(max(t.x, t.y), t.z);
  var c = abs(w.z);
  if (far == t.x) { c = abs(w.x); } else if (far == t.y) { c = abs(w.y); }
  return far * far / (max(c, 1e-6) * all_ * f32(V.hots));
}
// Light that glowing bodies throw on a surface.
fn glowing(s: Surface, p: vec3f, um: vec4f, me: u32) -> vec4f {
  let r = roll();
  var skip = min(u32(r.x * f32(V.hots)), V.hots - 1u);
  var i = 0u;
  for (var k = 0u; k < V.bodies; k++) {
    if (((V.hot >> k) & 1u) == 0u) { continue; }
    if (skip == 0u) { i = k; break; }
    skip--;
  }
  if (i == me) { return vec4f(0.0); }
  let b = bodies[i];
  let area = facing(b, p);
  let all_ = area.x + area.y + area.z;
  if (all_ <= 0.0) { return vec4f(0.0); }
  let q = inner(b, p - b.mid);
  let which = r.y * all_;
  let u = roll();
  var at = (u.xyz - 0.5) * b.box_;
  if (which < area.x) { at.x = 0.5 * b.box_.x * sign(q.x); }
  else if (which < area.x + area.y) { at.y = 0.5 * b.box_.y * sign(q.y); }
  else { at.z = 0.5 * b.box_.z * sign(q.z); }
  let d = normalize(outer(b, at - q));
  if (dot(d, s.n) <= 0.0) { return vec4f(0.0); }
  let h = nearest(p, d, FAR, NONE);
  if (h.body != i) { return vec4f(0.0); }
  let a = answer(s, d);
  let chance = chance_of(b, p, d);
  let w = chance * chance / (chance * chance + a[1].x * a[1].x);
  return a[0] * shine(h, d, um) * w / max(chance, 1e-9);
}
// What an opaque body sends out by itself against the direction `d`.
fn shine(h: Hit, d: vec3f, um: vec4f) -> vec4f {
  let b = bodies[h.body];
  if ((b.clear & 1u) != 0u) { return vec4f(0.0); }
  var n = normal(h);
  if (dot(n, d) > -1e-3) { n = normalize(n - d * (dot(n, d) + 2e-3)); }
  let kelvin = warmth(b, h.p);
  let m = index(b.face, um, kelvin);
  var f = conductor(m, clamp(-dot(n, d), 0.0, 1.0));
  if (b.rough >= 0.004) { f = bounce(b, m, n, -d, roll().xy).f; }
  return (1.0 - f) * planck(um, kelvin);
}
struct Bounce { f: vec4f, d: vec3f, chance: f32 }
// One way off a rough surface: how much of the light takes it, where it goes, and how likely that was.
fn bounce(b: Body, m: Index, n: vec3f, back: vec3f, r: vec2f) -> Bounce {
  let x = axes(n);
  let v = back * x;
  let q = facet(v, b.rough, r);
  let next = reflect(-v, q);
  if (next.z <= 0.0) { return Bounce(vec4f(0.0), n, 0.0); }
  let a2 = b.rough * b.rough;
  let lo = lambda(v.z, a2);
  let f = conductor(m, clamp(dot(v, q), 0.0, 1.0)) * (1.0 + lo) / (1.0 + lo + lambda(next.z, a2));
  return Bounce(f, normalize(x * next), spread(q.z, a2) / (4.0 * v.z * (1.0 + lo)));
}

struct First { n: vec3f, t: f32, body: u32 }
fn follow(start: vec3f, way: vec3f, um: vec4f, first: ptr<function, First>) -> vec4f {
  var o = start;
  var d = way;
  var gain = vec4f(1.0);
  var sum = vec4f(0.0);
  // Chance of the last turn; negative if it was the only one possible.
  var chance = -1.0;
  var inside = NONE;
  for (var turn = 0u; turn <= V.bounces; turn++) {
    var most = FAR;
    var lamp = NONE;
    var floor_ = false;
    if (inside == NONE) {
      if (d.z < 0.0 && V.bare == 0u) { most = max(-o.z / d.z, 0.0); floor_ = most > 0.0; }
      if (V.band == 0u) {
        for (var i = 0u; i < V.lamps; i++) {
          let t = lamp_at(i, o, d);
          if (t < most) { most = t; lamp = i; floor_ = false; }
        }
      }
    }
    let h = nearest(o, d, most, inside);
    if (h.body == NONE) {
      if (inside != NONE) { return sum; }
      if (lamp != NONE) {
        var w = 1.0;
        if (chance >= 0.0) {
          let l = V.lamp[lamp];
          let other = most * most / (-dot(d, l.out) * l.area * f32(V.lamps));
          w = chance * chance / (chance * chance + other * other);
        }
        return sum + gain * V.lamp[lamp].bright * day(um) * w;
      }
      if (!floor_) { return sum + gain * wall(d, um); }
    }
    let p = o + d * h.t;
    if (h.body == NONE) {
      // The bench: grey and a little glossy. For a heat camera it is as black as painted wood.
      if (turn == 0u) { *first = First(vec3f(0.0, 0.0, 1.0), h.t, 0u); }
      if (V.band == 1u) { return sum + gain * planck(um, V.room); }
      var s: Surface;
      s.n = vec3f(0.0, 0.0, 1.0);
      s.back = -d;
      s.m = Index(vec4f(1.5), vec4f(0.0));
      s.a = 0.22;
      s.grey = V.bench * grain(p.xy);
      if (V.lamps > 0u) { sum += gain * lit(s, p, um); }
      if (V.hots > 0u) { sum += gain * glowing(s, p, um, NONE); }
      let r = roll();
      let local = s.back;
      var next: vec3f;
      if (r.x < COAT) {
        let m = facet(local, s.a, r.yz);
        next = reflect(-local, m);
      } else {
        let q = sqrt(r.y);
        next = vec3f(q * cos(2.0 * PI * r.z), q * sin(2.0 * PI * r.z), sqrt(1.0 - r.y));
      }
      let a = answer(s, next);
      if (a[1].x <= 0.0) { return sum; }
      gain *= a[0] / a[1].x;
      chance = a[1].x;
      o = p;
      d = normalize(next);
    } else {
      let b = bodies[h.body];
      var n = normal(h);
      if (inside != NONE) { n = -n; }
      if (dot(n, d) > -1e-3) { n = normalize(n - d * (dot(n, d) + 2e-3)); }
      let kelvin = warmth(b, h.p);
      if (turn == 0u) { *first = First(n, h.t, h.body + 1u); }
      let m = index(b.face, um, kelvin);
      if ((b.clear & (1u << V.band)) != 0u) {
        // Clear matter: some light is swallowed on the way, and there it also glows.
        var ratio = m.n;
        if (inside != NONE) {
          let fade = exp(-min(4.0e4 * PI * m.k / um * h.t, vec4f(60.0)));
          let deep = -log(1.0 - roll().x * (1.0 - fade.x) + 1e-9) / max(4.0e4 * PI * m.k.x / um.x, 1e-9);
          let q = o + d * clamp(h.t - deep, 0.0, h.t);
          sum += gain * (1.0 - fade) * planck(um, warmth(b, inner(b, q - b.at)));
          gain *= fade;
          ratio = 1.0 / m.n;
        }
        let c = -dot(n, d);
        let f = glassy(ratio, c);
        let p_ = clamp(dot(f, vec4f(0.25)), 0.02, 1.0);
        let back = select(p_, f.x, gain.y == 0.0);
        let r = roll().x;
        chance = -1.0;
        o = p;
        if (r < back) {
          gain *= f / back;
          d = reflect(d, n);
        } else {
          // Every colour is bent by a different angle, so only one of the four goes on.
          gain *= (1.0 - f) / (1.0 - back);
          if (gain.y != 0.0 || gain.z != 0.0) { gain = vec4f(4.0 * gain.x, 0.0, 0.0, 0.0); }
          let e = 1.0 / ratio.x;
          let c2 = sqrt(max(1.0 - e * e * (1.0 - c * c), 0.0));
          d = normalize(e * d + (e * c - c2) * n);
          inside = select(NONE, h.body, inside == NONE);
        }
      } else {
        // Nothing gets through: what is not thrown back is swallowed, and by the same share the surface glows.
        // Glow that was already looked for from the last surface counts by the share that this way deserves.
        var w = 1.0;
        if (V.band == 0u && chance >= 0.0 && ((V.hot >> h.body) & 1u) == 1u) {
          let other = chance_of(b, o, d);
          w = chance * chance / (chance * chance + other * other);
        }
        let glow = planck(um, kelvin) * w;
        if (b.rough < 0.004) {
          let f = conductor(m, clamp(-dot(n, d), 0.0, 1.0));
          sum += gain * (1.0 - f) * glow;
          gain *= f;
          d = reflect(d, n);
          chance = -1.0;
        } else {
          if (V.band == 0u) {
            let s = Surface(n, -d, m, b.rough, 0.0);
            if (V.lamps > 0u) { sum += gain * lit(s, p, um); }
            if (V.hots > 0u) { sum += gain * glowing(s, p, um, h.body); }
          }
          let g = bounce(b, m, n, -d, roll().xy);
          sum += gain * (1.0 - g.f) * glow;
          if (g.chance <= 0.0) { return sum; }
          gain *= g.f;
          chance = g.chance;
          d = g.d;
        }
        o = p;
      }
    }
    let left = max(max(gain.x, gain.y), max(gain.z, gain.w));
    if (left <= 0.0) { return sum; }
    if (turn > 3u) {
      let q = clamp(left, 0.05, 0.95);
      if (roll().x > q) { return sum; }
      gain /= q;
    }
  }
  return sum;
}
fn through(o: vec3f, d: vec3f) -> f32 {
  var sum = 0.0;
  for (var i = 0u; i < V.bodies; i++) {
    let b = bodies[i];
    let near = dot(b.mid - o, d);
    let c = o + d * near;
    if (dot(c - b.mid, c - b.mid) > b.reach * b.reach) { continue; }
    let p = inner(b, c - b.at);
    let w = inner(b, d);
    var at = -2.0 * b.reach;
    for (var k = 0u; k < 6u; k++) {
      let a = border(b, p, w, at, false);
      if (a.side == NONE) { break; }
      let e = border(b, p, w, a.t, true);
      sum += (e.t - a.t) * b.xray;
      at = e.t + 1e-5;
    }
  }
  return exp(-sum);
}

@compute @workgroup_size(8, 8)
fn look(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= V.size)) { return; }
  let at = id.x + V.size.x * id.y;
  seed = vec4u(id.xy, V.frame, 0u);
  var light = vec3f(0.0);
  var square = 0.0;
  var name = First(vec3f(0.0), FAR, NONE);
  for (var s = 0u; s < V.samples; s++) {
    let r = roll();
    let p = (vec2f(id.xy) + r.xy) / vec2f(V.size) * 2.0 - 1.0;
    let straight = V.into + V.right * p.x - V.up * p.y;
    var o = V.eye;
    var d = normalize(straight);
    if (V.band == 2u) {
      light += vec3f(through(o, d));
      continue;
    }
    if (V.lens > 0.0) {
      let q = sqrt(r.z) * V.lens;
      let shift = (normalize(V.right) * cos(2.0 * PI * r.w) + normalize(V.up) * sin(2.0 * PI * r.w)) * q;
      let sharp = o + straight * V.focus;
      o += shift;
      d = normalize(sharp - o);
    }
    let u = fract(roll().x + vec4f(0.0, 0.25, 0.5, 0.75));
    var first = First(vec3f(0.0), FAR, NONE);
    var got: vec3f;
    if (V.band == 0u) {
      // More of the colours that count for the eye: Radziszewski, Boryczko, Alda (2009).
      let lo = tanh(7.2 * (0.38 - 0.538));
      let hi = tanh(7.2 * (0.78 - 0.538));
      let t = lo + (hi - lo) * u;
      let um = 0.538 + atanh(t) / 7.2;
      let chance = 7.2 * (1.0 - t * t) / (hi - lo);
      let l = follow(o, d, um, &first) / chance * 0.25 * 683.0;
      let x = clamp((um - 0.38) * 200.0, vec4f(0.0), vec4f(f32(SEEN) - 1.001));
      let base = arrayLength(&optic) - 2u * SEEN;
      for (var c = 0u; c < 4u; c++) {
        let i = base + 2u * u32(x[c]);
        let f = fract(x[c]);
        got += l[c] * vec3f(mix(optic[i], optic[i + 2u], f), mix(optic[i + 1u].x, optic[i + 3u].x, f));
      }
    } else {
      let um = V.low + (V.high - V.low) * u;
      got = vec3f(dot(follow(o, d, um, &first), vec4f(0.25)) * (V.high - V.low));
    }
    if (s == 0u) { name = first; }
    if (all(got >= vec3f(0.0)) && all(got < vec3f(1e30))) {
      light += got;
      square += got.y * got.y;
    }
  }
  fresh[at] = vec4f(light, square) / f32(V.samples);
  seen[at] = vec4f(name.n.xy, name.t, select(f32((name.body << 1u) | u32(name.n.z >= 0.0)), -1.0, name.body == NONE));
}
