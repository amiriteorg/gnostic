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
  hot: u32, hots: u32,
  // The first body that is a clear liquid, or NONE.
  liquid: u32,
  // 1 while a liquid flows: then there is no time to look at each colour alone, and all take the way of one.
  hurry: u32,
  // The piece of the bench whose heat is worked out: its corner and the size of its boxes; its first box, how many there
  // are both ways, and whether there is one.
  slab: vec4f, slab_n: vec4u,
  // Where the dye stands among the surfaces.
  dye: vec4u,
  // The air that is worked out: its lower corner and how many of its cubes lie along a centimetre; how many there are.
  air: vec4f, air_n: vec4u,
}
@group(0) @binding(0) var<uniform> V: View;
@group(0) @binding(1) var<storage, read> sides: array<Side>;
@group(0) @binding(2) var<storage, read> bodies: array<Body>;
@group(0) @binding(3) var<storage, read> state: array<vec4f>;
@group(0) @binding(4) var<storage, read> optic: array<vec2f>;
@group(0) @binding(5) var<storage, read_write> fresh: array<vec4f>;
@group(0) @binding(6) var<storage, read_write> seen: array<vec4f>;
@group(0) @binding(7) var melts: texture_3d<f32>;
@group(0) @binding(8) var soft: sampler;
// Magnetic viewing films: which way the field runs along each, and how much the flakes in it are still in disorder.
@group(0) @binding(9) var films: texture_3d<f32>;
// The laser, how bodies move, and what swings in which way: see `Laser` in laser.rs.
@group(0) @binding(10) var<storage, read> laser: array<vec4f>;
// Milligrams of dye in a litre of each inked liquid, one above the other.
@group(0) @binding(11) var inks: texture_3d<f32>;
// Speeds of the air, and last how much lighter it is than in the room.
@group(0) @binding(12) var air: texture_3d<f32>;

const WHOLE = false;
// Whether there is any viewing film. What needs one is left out of the program otherwise: Windows' cards were up to a fifth
// slower for it.
override FILM = true;
// The same for clear liquids.
override WATER = true;
// And for dye in them, or in ice.
override INK = true;
// Tables of the index: visible every 5 nm from 380 nm, heat every 0.1 µm from 7.5 µm, at 12 temperatures.
const SEEN = 81u;
const WARM = 61u;
const LEVELS = 12u;

// `inside` is the solid that the way runs in, `wet` the liquid. Solids that lie in a liquid count, it ends at them.
fn nearest(o: vec3f, d: vec3f, most: f32, inside: u32, wet: u32) -> Hit {
  var best = Hit(most, NONE, NONE, vec3f(0.0));
  // Two micrometres: less than any surface here is flat.
  let start = 2e-4;
  // From inside only the body itself counts.
  let only = inside != NONE;
  let end = select(V.bodies, inside + 1u, only);
  for (var i = select(0u, inside, only); i < end; i++) { within(i, o, d, start, only || (WATER && i == wet), &best); }
  return best;
}
// The clear liquid at this place.
fn soaked(p: vec3f) -> u32 {
  for (var i = V.liquid; i < V.bodies; i++) {
    let b = bodies[i];
    if (b.melt == 0u || (b.clear & 1u) == 0u) { continue; }
    let g = (p - b.lo) / b.step;
    if (all(g > vec3f(0.0)) && all(g < vec3f(b.n)) && melted(b, g).x < 0.0) { return i; }
  }
  return NONE;
}
// Milligrams of dye in a litre, times the centimetres of a way through an inked liquid on which they are.
fn tint(b: Body, o: vec3f, d: vec3f, far: f32, r: f32) -> f32 {
  if (b.ink.y == 0.0) { return 0.0; }
  let size = vec3f(textureDimensions(inks));
  let all_ = vec3f(b.n) * b.ink.z;
  let g = (o - b.lo) / b.step * b.ink.z;
  let v = d / b.step * b.ink.z;
  let n = clamp(ceil(far * length(v) / 4.0), 1.0, 24.0);
  var sum = 0.0;
  for (var i = 0.0; i < n; i += 1.0) {
    let c = clamp(g + v * (far * (i + r) / n), vec3f(0.5), all_ - 0.5);
    sum += textureSampleLevel(inks, soft, vec3f(c.xy, c.z + b.ink.y - 1.0) / size, 0.0).x;
  }
  return sum * far / n;
}
// The surface's direction. Every real edge is a little round, and that is where it catches the light.
fn normal(h: Hit) -> vec3f {
  let b = bodies[h.body];
  if (h.side == SKIN) { return melt_out(b, h.p); }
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

// A body as it looks at this place, where `out` is what `normal` says. A melt is as smooth as a mirror and has lost
// whatever covered the solid.
fn dressed(h: Hit, out: vec3f) -> Body {
  var b = bodies[h.body];
  if (h.side == SKIN) {
    let m = melted(b, (h.p - b.lo) / b.step - 0.3 * out);
    b.rough = mix(mix(b.rough, 0.06, smoothstep(0.4, 0.9, m.z)), 0.012, smoothstep(0.3, 0.8, m.y));
    if (max(m.y, m.z) > 0.5) { b.face = b.bare; }
  }
  return b;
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
// A metal `m` under `nm` nanometres of the oxide `f`, seen at this cosine: what the metal throws back crosses the film
// twice and meets what the film's top throws back, in step or out of it (Airy, 1833). Both together answer like one
// surface with an index of its own, which is what this gives. Exact straight on; slanted, off by 1 of 100 on the whole,
// and by up to 12 where light all but grazes.
fn under(m: Index, f: Index, nm: f32, um: vec4f, c: f32) -> Index {
  let s2 = 1.0 - c * c;
  let u = f.n * f.n - f.k * f.k - s2;
  let v = 2.0 * f.n * f.k;
  let size = sqrt(u * u + v * v);
  let twice = 4e-3 * PI * nm / um;
  let fade = exp(-min(twice * sqrt(max(0.5 * (size - u), vec4f(0.0))), vec4f(60.0)));
  let lag = twice * sqrt(max(0.5 * (size + u), vec4f(0.0)));
  let d = f.n - m.n;
  let e = f.k - m.k;
  let s = f.n + m.n;
  let t = f.k + m.k;
  let whole = fade / (s * s + t * t);
  let x = (d * s + e * t) * whole;
  let y = (e * s - d * t) * whole;
  let back = x * cos(lag) - y * sin(lag);
  let side = x * sin(lag) + y * cos(lag);
  // (1 - b) / (1 + b) for the wave b that comes back inside the film.
  let one = 1.0 / ((1.0 + back) * (1.0 + back) + side * side);
  let p = (1.0 - back * back - side * side) * one;
  let q = -2.0 * side * one;
  let n = f.n * p - f.k * q;
  let k = f.n * q + f.k * p;
  // Slanted light is bent as the film bends it, not as this index would. Half way between what either half of the light
  // needs, the errors of both nearly cancel.
  let w = 0.7 * s2 * s2 * s2;
  let g = n * n - k * k + w * (1.0 - p * p + q * q);
  let h = 2.0 * (n * k - w * p * q);
  let far = sqrt(g * g + h * h);
  return Index(sqrt(max(0.5 * (far + g), vec4f(0.0))), sqrt(max(0.5 * (far - g), vec4f(0.0))));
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
// `grey` is the share that comes back from below the gloss: only the bench has that, and a viewing film. There flakes of
// nickel lie along `lie.xyz`, all the better the smaller `lie.w`.
struct Surface { n: vec3f, back: vec3f, m: Index, a: f32, grey: f32, lie: vec4f }
const COAT = 0.35;
// The flakes of a film: thin plates that turn freely around the field, but not across it. How such a cloud throws light:
// Heitz, Dupuy, Crassin, Dachsbacher (2015), after Jakob and others (2010). Per steradian and unit of light on the film.
fn flakes(s: Surface, l: vec3f, um: vec4f) -> vec4f {
  // Inside the clear foil every way is steeper.
  let u = (l - s.n * dot(l, s.n)) / 1.5;
  let v = (s.back - s.n * dot(s.back, s.n)) / 1.5;
  let ci = sqrt(1.0 - dot(u, u));
  let co = sqrt(1.0 - dot(v, v));
  let hl = normalize(u + v + s.n * (ci + co));
  let a2 = s.lie.w;
  let f = vec3f(dot(hl, s.lie.xyz), dot(u + s.n * ci, s.lie.xyz), dot(v + s.n * co, s.lie.xyz));
  let wide = sqrt(1.0 - (1.0 - a2) * f.yz * f.yz);
  let q = 1.0 + (1.0 / a2 - 1.0) * f.x * f.x;
  // Deep enough that hardly anything gets through where they lie flat.
  let past = wide.x * co + wide.y * ci;
  let some = (1.0 - exp(-FLAKES * past / (ci * co))) / past;
  // The colour of the foil is a chosen one, like that of the films one can buy. Nickel throws six tenths back.
  let off = (um - 0.545) / 0.05;
  let green = 0.06 + 0.94 * exp(-off * off);
  return green * (0.6 * 0.25 / PI / sqrt(a2) / (q * q) * some + 0.02);
}
const FLAKES = 2.0;
// What comes back towards `back` from `d`, with the cosine, and how likely the surface itself sends a way there.
fn answer(s: Surface, d: vec3f, um: vec4f) -> array<vec4f, 2> {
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
    var deep = vec4f(s.grey / PI);
    if (FILM && s.lie.w > 0.0) { deep = flakes(s, d, um); }
    light += (1.0 - conductor(s.m, no)) * (1.0 - conductor(s.m, ni)) * deep * ni;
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
  // Not `a - i`: a way that all but skims the bench meets it kilometres off, and there rounding would leave 0 to 1.
  let f = fract(a);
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
// A way from a rough surface to something that shines, and how much of that light would come back along the way that was
// followed. A lamp counts if nothing is in between (`body` is NONE), a glowing body if the way meets it.
struct Aside { d: vec3f, most: f32, gain: vec4f, chance: f32, body: u32 }
// Towards a lamp (`which` is 0) or a glowing body (1).
fn toward(which: u32, s: Surface, p: vec3f, um: vec4f, me: u32) -> Aside {
  let nothing = Aside(vec3f(0.0), 0.0, vec4f(0.0), 0.0, NONE);
  let r = roll();
  var i = NONE;
  var d: vec3f;
  var most = FAR;
  var bright = vec4f(1.0);
  var chance = 0.0;
  if (which == 0u) {
    let l = V.lamp[min(u32(r.x * f32(V.lamps)), V.lamps - 1u)];
    let q = l.mid + l.u * (2.0 * r.y - 1.0) + l.v * (2.0 * r.z - 1.0) - p;
    let far = length(q);
    d = q / far;
    let c = -dot(d, l.out);
    if (c <= 0.0) { return nothing; }
    chance = far * far / (c * l.area * f32(V.lamps));
    most = far - 1e-3;
    bright = l.bright * day(um);
  } else {
    var skip = min(u32(r.x * f32(V.hots)), V.hots - 1u);
    for (var k = 0u; k < V.bodies; k++) {
      if (((V.hot >> k) & 1u) == 0u) { continue; }
      if (skip == 0u) { i = k; break; }
      skip--;
    }
    if (i == me || i == NONE) { return nothing; }
    let b = bodies[i];
    let area = facing(b, p);
    let all_ = area.x + area.y + area.z;
    if (all_ <= 0.0) { return nothing; }
    let q = inner(b, p - b.mid);
    let side = r.y * all_;
    let u = roll();
    var at = (u.xyz - 0.5) * b.box_;
    if (side < area.x) { at.x = 0.5 * b.box_.x * sign(q.x); }
    else if (side < area.x + area.y) { at.y = 0.5 * b.box_.y * sign(q.y); }
    else { at.z = 0.5 * b.box_.z * sign(q.z); }
    d = normalize(outer(b, at - q));
  }
  if (dot(d, s.n) <= 0.0) { return nothing; }
  let a = answer(s, d, um);
  if (which == 0u) { bright *= both(chance, a[1].x) / chance; }
  return Aside(d, most, a[0] * bright, a[1].x, i);
}
// What shines can be found in two ways, by looking for it and by chance. Both count, each where it is good.
fn both(mine: f32, other: f32) -> f32 { return mine * mine / (mine * mine + other * other); }
struct Bounce { f: vec4f, d: vec3f, chance: f32 }
// One way off a rough surface: how much of the light takes it, where it goes, and how likely that was.
fn bounce(a: f32, m: Index, n: vec3f, back: vec3f, r: vec2f) -> Bounce {
  let x = axes(n);
  let v = back * x;
  let q = facet(v, a, r);
  let next = reflect(-v, q);
  if (next.z <= 0.0) { return Bounce(vec4f(0.0), n, 0.0); }
  let a2 = a * a;
  let lo = lambda(v.z, a2);
  let f = conductor(m, clamp(dot(v, q), 0.0, 1.0)) * (1.0 + lo) / (1.0 + lo + lambda(next.z, a2));
  return Bounce(f, normalize(x * next), spread(q.z, a2) / (4.0 * v.z * (1.0 + lo)));
}

struct First { n: vec3f, t: f32, body: u32 }
// The card has no functions: every call is one more copy of all that is in it, and drivers take seconds to translate them.
// So at every turn the same lines follow the way itself, a way towards a lamp and one towards something that glows:
// `nearest`, `normal`, `warmth` and `bounce` are each called in one place. Windows' own software card keeps 4096 values
// that outlive a branch; with more it writes past its table and crashes, or draws nonsense.
fn follow(start: vec3f, way: vec3f, um: vec4f, first: ptr<function, First>) -> vec4f {
  var o = start;
  var d = way;
  var gain = vec4f(1.0);
  var sum = vec4f(0.0);
  // Chance of the last turn; negative if it was the only one possible.
  var chance = -1.0;
  var inside = NONE;
  var wet = NONE;
  // What all clear liquids do with light.
  var water = Index(vec4f(1.0), vec4f(0.0));
  if (WATER && V.liquid != NONE) { water = index(bodies[V.liquid].bare, um, 293.0); }
  // And what one milligram of dye in a litre adds.
  var dye = vec4f(0.0);
  if (INK) { dye = index(V.dye.x, um, 293.0).k; }
  for (var turn = 0u; turn <= V.bounces; turn++) {
    // Where the way itself ends, what it meets there, and how it goes on.
    var p: vec3f;
    var s: Surface;
    var next = Bounce(vec4f(0.0), vec3f(0.0), 0.0);
    var me = NONE;
    // Whether lamps and glowing bodies shine on it: not if it is clear or a mirror.
    var rough = false;
    for (var k = 0u; k < 3u; k++) {
      let aside = k > 0u;
      var to_ = Aside(d, FAR, vec4f(1.0), chance, NONE);
      var lamp = NONE;
      var floor_ = false;
      if (aside) {
        if (!rough || (k == 1u && V.lamps == 0u) || (k == 2u && V.hots == 0u)) { continue; }
        to_ = toward(k - 1u, s, p, um, me);
        if (all(to_.gain <= vec4f(0.0))) { continue; }
      } else if (inside == NONE) {
        if (d.z < 0.0 && V.bare == 0u) { to_.most = max(-o.z / d.z, 0.0); floor_ = to_.most > 0.0; }
        if (V.band == 0u) {
          for (var i = 0u; i < V.lamps; i++) {
            let t = lamp_at(i, o, d);
            if (t < to_.most) { to_.most = t; lamp = i; floor_ = false; }
          }
        }
      }
      let from_ = select(o, p, aside);
      let v = to_.d;
      let h = nearest(from_, v, to_.most, select(inside, NONE, aside), wet);
      if (aside && h.body != to_.body) { continue; }
      let deep_ = WATER && wet != NONE && inside == NONE;
      if (deep_ && !aside) {
        var k = water.k * h.t;
        if (INK) { k += dye * tint(bodies[wet], o, d, min(h.t, 100.0), roll().x); }
        gain *= exp(-min(4.0e4 * PI * k / um, vec4f(60.0)));
      }
      if (h.body == NONE) {
        if (aside) { sum += gain * to_.gain; continue; }
        if (inside != NONE) { return sum; }
        if (lamp != NONE) {
          var w = 1.0;
          if (chance >= 0.0) {
            let l = V.lamp[lamp];
            w = both(chance, h.t * h.t / (-dot(d, l.out) * l.area * f32(V.lamps)));
          }
          return sum + gain * V.lamp[lamp].bright * day(um) * w;
        }
        if (!floor_) { return sum + gain * wall(d, um); }
        // The bench: grey and a little glossy. For a heat camera it is as black as painted wood.
        p = o + d * h.t;
        if (turn == 0u) { *first = First(vec3f(0.0, 0.0, 1.0), h.t, 0u); }
        let kelvin = stone(p.xy);
        if (V.band == 1u) { return sum + gain * planck(um, kelvin); }
        if (kelvin > 700.0) { sum += gain * (1.0 - V.bench) * planck(um, kelvin); }
        s = Surface(vec3f(0.0, 0.0, 1.0), -d, Index(vec4f(1.5) / select(vec4f(1.0), water.n, deep_), vec4f(0.0)), 0.22, V.bench * grain(p.xy), vec4f(0.0));
        rough = V.band == 0u;
        continue;
      }
      var n = normal(h);
      var b = dressed(h, n);
      // A film lies only on the top.
      var film = vec3f(0.0);
      if (FILM && (b.clear >> 4u) != 0u) {
        let q = h.p.z - b.lo.z;
        film = vec3f((h.p.xy - b.lo.xy) / b.box_.xy, (f32(b.clear >> 4u) - 0.5) / f32(textureDimensions(films).z));
        if (q < 0.997 * b.box_.z) { film.z = 0.0; b.face = b.bare; }
      }
      let out = h.body == select(inside, wet, deep_);
      if (!aside && out) { n = -n; }
      if (dot(n, v) > -1e-3) { n = normalize(n - v * (dot(n, v) + 2e-3)); }
      let warm = warmth(b, h.p);
      let kelvin = warm.x;
      var m = index(b.face, um, kelvin);
      // Its oxide comes right after a metal in the table. Where it is cut open for the eye, there is none.
      if (warm.y > 0.0 && (h.side == SKIN || (sides[min(h.side, arrayLength(&sides) - 1u)].kind & 8u) == 0u)) { m = under(m, index(b.bare + 1u, um, kelvin), warm.y, um, clamp(-dot(n, v), 0.0, 1.0)); }
      if (!aside) {
        p = o + d * h.t;
        me = h.body;
        if (turn == 0u) { *first = First(n, h.t, me + 1u); }
      }
      if ((b.clear & (1u << V.band)) != 0u) {
        if (aside) { continue; }
        // Clear matter: some light is swallowed on the way, and there it also glows.
        var ratio = m.n;
        var next_wet = wet;
        if (WATER && b.melt != 0u) {
          ratio = select(water.n, 1.0 / water.n, out);
          next_wet = select(h.body, NONE, out);
        } else if (deep_) { ratio = m.n / water.n; }
        if (inside != NONE) {
          if (INK) { m.k += dye * b.ink.x; }
          let fade = exp(-min(4.0e4 * PI * m.k / um * h.t, vec4f(60.0)));
          let deep = -log(1.0 - roll().x * (1.0 - fade.x) + 1e-9) / max(4.0e4 * PI * m.k.x / um.x, 1e-9);
          let q = o + d * clamp(h.t - deep, 0.0, h.t);
          sum += gain * (1.0 - fade) * planck(um, warmth(b, inner(b, q - b.at)).x);
          gain *= fade;
          ratio = 1.0 / m.n;
          if (WATER && V.liquid != NONE) {
            next_wet = soaked(p);
            if (next_wet != NONE) { ratio *= water.n; }
          }
        }
        let c = -dot(n, d);
        let f = glassy(ratio, c);
        let p_ = clamp(dot(f, vec4f(0.25)), 0.02, 1.0);
        let back = select(p_, f.x, gain.y == 0.0);
        next.chance = -1.0;
        if (roll().x < back) {
          next.f = f / back;
          next.d = reflect(d, n);
        } else {
          // Every colour is bent by a different angle, so only one of the four goes on.
          next.f = (1.0 - f) / (1.0 - back);
          if (V.hurry == 0u && (gain.y != 0.0 || gain.z != 0.0)) { next.f = vec4f(4.0 * next.f.x, 0.0, 0.0, 0.0); }
          let e = 1.0 / ratio.x;
          let c2 = sqrt(max(1.0 - e * e * (1.0 - c * c), 0.0));
          next.d = normalize(e * d + (e * c - c2) * n);
          wet = next_wet;
          if (b.melt == 0u) { inside = select(NONE, h.body, inside == NONE); }
        }
        continue;
      }
      if (deep_) { m = Index(m.n / water.n, m.k / water.n); }
      // Nothing gets through: what is not thrown back is swallowed, and by the same share the surface glows. Glow that is
      // looked for from the last surface as well counts by the share that this way deserves.
      var w = 1.0;
      if (V.band == 0u && to_.chance >= 0.0 && ((V.hot >> h.body) & 1u) == 1u) {
        let other = chance_of(b, from_, v);
        if (aside) { w = both(other, to_.chance) / max(other, 1e-9); } else { w = both(chance, other); }
      }
      var g: Bounce;
      if (b.rough < 0.004) {
        g = Bounce(conductor(m, clamp(-dot(n, v), 0.0, 1.0)), reflect(v, n), -1.0);
      } else {
        g = bounce(b.rough, m, n, -v, roll().xy);
      }
      sum += gain * to_.gain * (1.0 - g.f) * planck(um, kelvin) * w;
      if (!aside) {
        next = g;
        s = Surface(n, -d, m, b.rough, 0.0, vec4f(0.0));
        rough = V.band == 0u && b.rough >= 0.004;
        if (FILM && film.z > 0.0 && V.band == 0u) {
          let f = textureSampleLevel(films, soft, film, 0.0);
          s.grey = 1.0;
          // Every capsule has its own flakes.
          s.lie = vec4f(normalize(outer(b, f.xyz) + vec3f(1e-6)), clamp(f.w, 0.03, 1.0) * (0.7 + 0.6 * knot(vec2i(film.xy * b.box_.xy * 80.0), 5u)));
        }
      }
    }
    if (s.grey > 0.0) {
      let r = roll();
      if (r.x < COAT) {
        next.d = reflect(-s.back, facet(s.back, s.a, r.yz));
      } else {
        let q = sqrt(r.y);
        next.d = vec3f(q * cos(2.0 * PI * r.z), q * sin(2.0 * PI * r.z), sqrt(1.0 - r.y));
      }
      next.d = normalize(next.d);
      let a = answer(s, next.d, um);
      next.chance = a[1].x;
      next.f = a[0] / max(a[1].x, 1e-20);
    }
    if (next.chance == 0.0) { return sum; }
    o = p;
    d = next.d;
    chance = next.chance;
    gain *= next.f;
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
// Centimetres that a way runs inside something that melts.
fn melt_way(b: Body, o: vec3f, d: vec3f) -> f32 {
  let g = (o - b.lo) / b.step;
  let v = d / b.step;
  let one = 1.0 / select(v, vec3f(1e-12), abs(v) < vec3f(1e-12));
  let a = -g * one;
  let c = (vec3f(b.n) - g) * one;
  let from_ = max(max(min(a.x, c.x), min(a.y, c.y)), max(min(a.z, c.z), 0.0));
  let end = min(min(max(a.x, c.x), max(a.y, c.y)), max(a.z, c.z));
  if (end <= from_) { return 0.0; }
  let steps = ceil(1.6 * (end - from_) / b.step.x);
  let h = (end - from_) / steps;
  var sum = 0.0;
  for (var i = 0.0; i < steps; i += 1.0) {
    let t = from_ + (i + 0.5) * h;
    var f = melted(b, g + v * t).x;
    if (b.sides > 0u) { f = max(f, -value(sides[b.first], o + d * t) / b.step.x); }
    sum += clamp(0.5 - f, 0.0, 1.0) * h;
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
    if (b.melt != 0u) { sum += b.xray * melt_way(b, o, d); continue; }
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

// The way from the eye through a place in a pixel.
fn pixel(id: vec2u, r: vec2f) -> vec3f {
  let p = (vec2f(id) + r) / vec2f(V.size) * 2.0 - 1.0;
  return V.into + V.right * p.x - V.up * p.y;
}

// X-rays, in a program of their own: they share nothing with light, and `look` is slow enough to translate.
@compute @workgroup_size(8, 8)
fn expose(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= V.size)) { return; }
  let at = id.x + V.size.x * id.y;
  seed = vec4u(id.xy, V.frame, 0u);
  var sum = 0.0;
  for (var s = 0u; s < V.samples; s++) { sum += through(V.eye, normalize(pixel(id.xy, roll().xy))); }
  fresh[at] = vec4f(vec3f(sum / f32(V.samples)), 0.0);
  seen[at] = vec4f(0.0, 0.0, FAR, -1.0);
}

// Light from a mirror runs level through the air, all of it the same way, and another mirror throws it together behind. There
// a blade covers half of it. Air of uneven warmth bends light, and so more of it passes the blade, or less. Here `low` says
// how much more for how much of a slope.
fn lighter(p: vec3f) -> f32 {
  return textureSampleLevel(air, soft, (p - V.air.xyz) * V.air.w / (vec3f(V.air_n.xyz) + 1.0), 0.0).w;
}
@compute @workgroup_size(8, 8)
fn bend(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= V.size)) { return; }
  let at = id.x + V.size.x * id.y;
  seed = vec4u(id.xy, V.frame, 0u);
  let d = V.into;
  seen[at] = vec4f(0.0, 0.0, FAR, -1.0);
  // What is solid lets none through: lenses and glasses throw it far past the second mirror.
  var free = 0.0;
  for (var i = 0u; i < 4u; i++) {
    let r = (vec2f(vec2u(i & 1u, i >> 1u)) + roll().xy) * 0.5;
    let p = (vec2f(id.xy) + r) / vec2f(V.size) * 2.0 - 1.0;
    let o = V.eye + V.focus * (V.right * p.x - V.up * p.y);
    if (V.bare == 0u && o.z < 0.0) { continue; }
    if (nearest(o, d, FAR, NONE, NONE).side == NONE) { free += 0.25; }
  }
  var turned = 0.0;
  if (free > 0.0 && V.air_n.w == 1u) {
    let p = (vec2f(id.xy) + 0.5) / vec2f(V.size) * 2.0 - 1.0;
    let o = V.eye + V.focus * (V.right * p.x - V.up * p.y);
    let size = vec3f(V.air_n.xyz) / V.air.w;
    let way = 1.0 / select(d, vec3f(1e-9), abs(d) < vec3f(1e-9));
    let a = (V.air.xyz - o) * way;
    let b = (V.air.xyz + size - o) * way;
    let from_ = max(max(min(a.x, b.x), min(a.y, b.y)), min(a.z, b.z));
    let to_ = min(min(max(a.x, b.x), max(a.y, b.y)), max(a.z, b.z));
    if (to_ > from_) {
      let steps = ceil((to_ - from_) * V.air.w);
      let h = (to_ - from_) / steps;
      let side = normalize(V.right) * 0.75 / V.air.w;
      let begin = roll().x;
      var sum = 0.0;
      for (var i = 0.0; i < steps; i += 1.0) {
        let q = o + d * (from_ + (i + begin) * h);
        // Where the worked-out air ends nothing may seem to end.
        let in_ = (q - V.air.xyz) * V.air.w;
        let share = in_ / vec3f(V.air_n.xyz);
        let close = min(share.xy, 1.0 - share.xy);
        let ends = smoothstep(0.0, 0.16, min(close.x, close.y)) * smoothstep(0.0, 0.12, 1.0 - share.z);
        sum += (lighter(q + side) - lighter(q - side)) * ends;
      }
      turned = V.low * sum * h * V.air.w / 1.5;
    }
  }
  // In place of a blade, which would soon stop all of it or none, a filter that gets darker evenly: that way even what bends
  // light far keeps its shades, and only what is solid is black.
  let light = 0.04 + 0.94 / (1.0 + exp(0.98 - 5.4 * turned));
  fresh[at] = vec4f(vec3f(light * free), 0.0);
}

// Light between two filters that let only light through that turns to one side: nothing gets past both, until something
// between them makes light slower that swings along a pull than light that swings across it. Everything lies as if in a bath
// that bends light just as much, so that all ways are straight.
// Three textures and tables have another meaning for this program: `inks` and `air` hold pulls along the axes of each body
// and across them in MPa, `laser` says where: first how large these pictures are, then for every body its lower corner and
// its place in the pictures, the size of its boxes, how many there are, and by how much each MPa along each centimetre sets
// one kind of light behind the other, in radians, every ten nanometres from 380 nm on.
const ROWS = 14u;
const HUES = 41.0;
fn turning(body: u32, nm: vec4f) -> vec4f {
  let x = clamp((nm - 380.0) * 0.1, vec4f(0.0), vec4f(HUES - 1.001));
  let i = vec4u(x);
  let f = fract(x);
  let at = 1u + ROWS * body + 3u;
  let j = i + 1u;
  let a = vec4f(laser[at + i.x / 4u][i.x % 4u], laser[at + i.y / 4u][i.y % 4u], laser[at + i.z / 4u][i.z % 4u], laser[at + i.w / 4u][i.w % 4u]);
  let b = vec4f(laser[at + j.x / 4u][j.x % 4u], laser[at + j.y / 4u][j.y % 4u], laser[at + j.z / 4u][j.z % 4u], laser[at + j.w / 4u][j.w % 4u]);
  return mix(a, b, f);
}
// What is left of the light of four colours in each part, as a point on a ball: its poles are light that turns to one side and
// to the other, its equator light that swings along a line.
struct Turn { a: vec4f, b: vec4f, c: vec4f }
fn turned(t: Turn, way: vec2f, by: vec4f) -> Turn {
  let s = sin(by);
  let c = cos(by);
  let along = (way.x * t.a + way.y * t.b) * (1.0 - c);
  return Turn(t.a * c + way.y * t.c * s + way.x * along, t.b * c - way.x * t.c * s + way.y * along, t.c * c + (way.x * t.b - way.y * t.a) * s);
}
@compute @workgroup_size(8, 8)
fn cross_(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= V.size)) { return; }
  let at = id.x + V.size.x * id.y;
  seed = vec4u(id.xy, V.frame, 0u);
  var got = vec3f(0.0);
  var faint = 0.0;
  for (var s = 0u; s < V.samples; s++) {
    let r = roll();
    let o = V.eye;
    let d = normalize(pixel(id.xy, r.xy));
    // Two ways across the light, the same all along it.
    let right = normalize(V.right - d * dot(V.right, d));
    let up = cross(d, right);
    let first = (vec4f(0.0, 1.0, 2.0, 3.0) + r.z) / 16.0;
    var nm: array<vec4f, 4>;
    for (var k = 0u; k < 4u; k++) { nm[k] = 400.0 + 300.0 * (first + f32(k) * 0.25); }
    var light: array<Turn, 4>;
    for (var k = 0u; k < 4u; k++) { light[k] = Turn(vec4f(0.0), vec4f(0.0), vec4f(1.0)); }
    var t = 0.0;
    var open = 1.0;
    for (var hop = 0u; hop < 16u; hop++) {
      let p = o + d * t;
      let h = nearest(p, d, FAR, NONE, NONE);
      if (h.side == NONE) { break; }
      let n = normal(h);
      let edge = 1.0 - abs(dot(n, d));
      let b = bodies[h.body];
      if ((b.clear & 1u) == 0u) {
        // Nobody would see what lets no light through: the room is not quite dark.
        faint += open * (0.006 + 0.03 * (1.0 - edge) * (0.6 + 0.4 * n.z));
        open = 0.0;
        break;
      }
      faint += 0.004 + 0.035 * edge * edge * edge;
      let start = t + h.t;
      let out = nearest(o + d * start, d, FAR, h.body, NONE);
      if (out.side == NONE) { t = start; continue; }
      let base = 1u + ROWS * h.body;
      if (laser[base + 1u].w > 0.0) {
        let size = laser[base + 1u].xyz;
        let lo = laser[base].xyz;
        let steps = clamp(ceil(out.t / (0.8 * min(size.x, min(size.y, size.z)))), 3.0, 48.0);
        let ds = out.t / steps;
        let u = inner(b, right);
        let v = inner(b, up);
        // How much more it is pulled one way than the other, seen along the light, and how much it is skewed.
        let along = u * u - v * v;
        let skew = vec3f(u.y * u.z - v.y * v.z, u.x * u.z - v.x * v.z, u.x * u.y - v.x * v.y) * 2.0;
        let along2 = 2.0 * u * v;
        let skew2 = 2.0 * vec3f(u.y * v.z + u.z * v.y, u.x * v.z + u.z * v.x, u.x * v.y + u.y * v.x);
        var per: array<vec4f, 4>;
        for (var k = 0u; k < 4u; k++) { per[k] = turning(h.body, nm[k]) * ds; }
        let q0 = inner(b, o + d * start - b.at);
        let w = inner(b, d);
        for (var i = 0.0; i < steps; i += 1.0) {
          let q = ((q0 + w * ((i + r.w) * ds) - lo) / size + vec3f(laser[base].w, 0.0, 0.0)) / laser[0].xyz;
          let pulls = textureSampleLevel(inks, soft, q, 0.0);
          let skews = textureSampleLevel(air, soft, q, 0.0);
          if (pulls.w < 0.02) { continue; }
          let x = (dot(pulls.xyz, along) + dot(skews.xyz, skew)) / pulls.w;
          let y = (dot(pulls.xyz, along2) + dot(skews.xyz, skew2)) / pulls.w;
          let m = length(vec2f(x, y));
          if (m < 1e-7) { continue; }
          for (var k = 0u; k < 4u; k++) { light[k] = turned(light[k], vec2f(x, y) / m, per[k] * m); }
        }
      }
      // On from where it came in, not from where it goes out: what touches this may reach a hair into it.
      t = start;
    }
    if (open > 0.0) {
      var sum = vec3f(0.0);
      var white = 0.0;
      let base = arrayLength(&optic) - 2u * SEEN;
      for (var k = 0u; k < 4u; k++) {
        let past = 0.5 - 0.5 * light[k].c;
        for (var c = 0u; c < 4u; c++) {
          let x = (nm[k][c] - 380.0) * 0.2;
          let i = base + 2u * u32(x);
          let f = fract(x);
          let day_ = mix(optic[i + 1u].y, optic[i + 3u].y, f);
          let eye = vec3f(mix(optic[i], optic[i + 2u], f), mix(optic[i + 1u].x, optic[i + 3u].x, f)) * day_;
          sum += eye * past[c];
          white += eye.y;
        }
      }
      got += sum / white;
    }
  }
  // The outlines have the white of daylight.
  let all = (got + faint * vec3f(0.9505, 1.0, 1.089)) / f32(V.samples);
  fresh[at] = vec4f(all, 0.0);
  seen[at] = vec4f(0.0, 0.0, FAR, -1.0);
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
    let straight = pixel(id.xy, r.xy);
    var o = V.eye;
    var d = normalize(straight);
    if (V.lens > 0.0) {
      let q = sqrt(r.z) * V.lens;
      let shift = (normalize(V.right) * cos(2.0 * PI * r.w) + normalize(V.up) * sin(2.0 * PI * r.w)) * q;
      let sharp = o + straight * V.focus;
      o += shift;
      d = normalize(sharp - o);
    }
    let u = fract(roll().x + vec4f(0.0, 0.25, 0.5, 0.75));
    var first = First(vec3f(0.0), FAR, NONE);
    var um = V.low + (V.high - V.low) * u;
    var chance = vec4f(1.0);
    if (V.band == 0u) {
      // More of the colours that count for the eye: Radziszewski, Boryczko, Alda (2009).
      let lo = tanh(7.2 * (0.38 - 0.538));
      let hi = tanh(7.2 * (0.78 - 0.538));
      let t = lo + (hi - lo) * u;
      um = 0.538 + atanh(t) / 7.2;
      chance = 7.2 * (1.0 - t * t) / (hi - lo);
    }
    let way = follow(o, d, um, &first);
    var got: vec3f;
    if (V.band == 0u) {
      let l = way / chance * 0.25 * 683.0;
      let x = clamp((um - 0.38) * 200.0, vec4f(0.0), vec4f(f32(SEEN) - 1.001));
      let base = arrayLength(&optic) - 2u * SEEN;
      for (var c = 0u; c < 4u; c++) {
        let i = base + 2u * u32(x[c]);
        let f = fract(x[c]);
        got += l[c] * vec3f(mix(optic[i], optic[i + 2u], f), mix(optic[i + 1u].x, optic[i + 3u].x, f));
      }
    } else {
      got = vec3f(dot(way, vec4f(0.25)) * (V.high - V.low));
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

// How one tone moves a place of its body, both halves of it, for the shape that begins at `at`.
struct Moves { a: vec3f, b: vec3f }
fn moves(at: u32, p: vec3f) -> Moves {
  let head = laser[at];
  let where_ = laser[at + 1u];
  if (head.x > 0.5) {
    // Round: a table of the slice, and waves around the axis.
    let axis = u32(where_.x);
    let q = select(select(p.xyz, p.zxy, axis == 1u), p.yzx, axis == 0u);
    let r = length(q.xy);
    let wide = u32(head.w);
    let x = clamp(vec2f(r * where_.z, (q.z - where_.y) * where_.w), vec2f(0.0), vec2f(head.w - 1.001));
    let i = vec2u(x);
    let f = fract(x);
    let k = at + 3u + i.x * wide + i.y;
    let u = mix(mix(laser[k], laser[k + 1u], f.y), mix(laser[k + wide], laser[k + wide + 1u], f.y), f.x).xyz;
    let out = select(vec2f(1.0, 0.0), q.xy / max(r, 1e-9), r > 1e-6);
    let turn = head.z * atan2(out.y, out.x);
    let c = cos(turn);
    let s = select(sin(turn), 1.0, head.z < 0.5);
    let one = vec3f(out * (u.x * c) + vec2f(-out.y, out.x) * (u.y * s), u.z * c);
    let other = vec3f(out * (u.x * s) - vec2f(-out.y, out.x) * (u.y * c), u.z * s) * select(1.0, 0.0, head.z < 0.5);
    return Moves(select(select(one, one.yzx, axis == 1u), one.zxy, axis == 0u),
      select(select(other, other.yzx, axis == 1u), other.zxy, axis == 0u));
  }
  // Products of Legendre's polynomials along the three directions of the box.
  let x = clamp((p - where_.xyz) * laser[at + 2u].xyz, vec3f(-1.0), vec3f(1.0));
  var table: array<vec3f, 64>;
  table[0] = vec3f(1.0);
  table[1] = x;
  let top = min(u32(head.z), 63u);
  for (var n = 1u; n < top; n++) {
    let k = f32(n);
    table[n + 1u] = ((2.0 * k + 1.0) * x * table[n] - k * table[n - 1u]) / (k + 1.0);
  }
  var sum = vec3f(0.0);
  let count = u32(head.y);
  for (var i = 0u; i < count; i++) {
    let t = laser[at + 3u + i];
    let o = u32(t.w);
    sum += t.xyz * (table[o & 63u].x * table[(o >> 6u) & 63u].y * table[(o >> 12u) & 63u].z);
  }
  return Moves(sum, vec3f(0.0));
}
// The mean of a light whose phase swings to and fro by `x`: Bessel's function of the order 0, by its series, and where that
// gets long by the waves that it becomes.
fn bessel(x: f32) -> f32 {
  if (x < 5.0) {
    let q = -0.25 * x * x;
    var term = 1.0;
    var sum = 1.0;
    for (var k = 1.0; k < 14.0; k += 1.0) {
      term *= q / (k * k);
      sum += term;
    }
    return sum;
  }
  let y = 1.0 / (x * x);
  let p = 1.0 - y * (0.0703125 - y * 0.112152099609);
  let q = -(0.125 - y * (0.0732421875 - y * 0.227108001709)) / x;
  return sqrt(2.0 / (PI * x)) * (p * cos(x - 0.25 * PI) - q * sin(x - 0.25 * PI));
}
// By the light of a laser that stands beside the camera. Everything is dusted white, as in the laboratory: a mirror or a
// clear glass would send most of the light elsewhere.
@compute @workgroup_size(8, 8)
fn shine(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= V.size)) { return; }
  let at = id.x + V.size.x * id.y;
  seed = vec4u(id.xy, V.frame, 0u);
  var sum = 0.0;
  var square = 0.0;
  var name = First(vec3f(0.0), FAR, NONE);
  for (var s = 0u; s < V.samples; s++) {
    var o = V.eye;
    var way = normalize(pixel(id.xy, roll().xy));
    let look_ = way;
    var most = FAR;
    if (way.z < 0.0 && V.bare == 0u) { most = max(-o.z / way.z, 0.0); }
    var bright = 0.0;
    // First what the camera sees, then whether the laser reaches it.
    for (var k = 0u; k < 2u; k++) {
      let h = nearest(o, way, most, NONE, NONE);
      if (k == 1u) {
        if (h.body != NONE) { bright = 0.0; }
        break;
      }
      if (h.body == NONE && h.t >= FAR) { break; }
      let p = o + way * h.t;
      var n = vec3f(0.0, 0.0, 1.0);
      if (h.body != NONE) {
        n = normal(h);
      }
      if (s == 0u) { name = First(n, h.t, select(h.body + 1u, 0u, h.body == NONE)); }
      let to_ = laser[0].xyz - p;
      let far = length(to_);
      let l = to_ / far;
      // A lens spreads the beam; its brightness falls off sideways like a bell.
      let c = -dot(l, laser[1].xyz);
      let side = (1.0 - c * c) / max(c * c, 1e-4) / (laser[1].w * laser[1].w);
      bright = max(dot(n, l), 0.0) * laser[2].w / (far * far) * exp(-2.0 * side) * select(0.0, 1.0, c > 0.0);
      if (h.body == NONE) { bright *= V.bench * grain(p.xy); } else {
        bright *= 0.85;
        let b = bodies[h.body];
        // How much the way from the laser to the camera grows for each centimetre that this place moves.
        let grows = (l - look_) * laser[0].w;
        // What moves as a whole while the shutter is open smears its own light out.
        let row = 4u + 3u * h.body;
        let drift = 0.5 * laser[2].z * dot(grows, laser[row + 1u].xyz + cross(laser[row + 2u].xyz, p - laser[row].xyz));
        var mean = select(sin(drift) / drift, 1.0, abs(drift) < 1e-3);
        for (var j = 0u; j < u32(laser[2].x); j++) {
          let tone = laser[2].y;
          let which = laser[u32(tone) + 2u * j];
          if (u32(which.x) != h.body) { continue; }
          let u = moves(u32(which.y), h.p);
          let far_ = laser[u32(tone) + 2u * j + 1u];
          let g = vec2f(dot(grows, outer(b, u.a)), dot(grows, outer(b, u.b)));
          mean *= bessel(length(g.x * far_.xy + g.y * far_.zw));
        }
        bright *= mean * mean;
      }
      if (bright <= 1e-6) { break; }
      o = p + n * 1e-3;
      way = l;
      most = far;
    }
    sum += bright;
    square += bright * bright;
  }
  fresh[at] = vec4f(vec3f(sum), square) / f32(V.samples);
  seen[at] = vec4f(name.n.xy, name.t, select(f32((name.body << 1u) | u32(name.n.z >= 0.0)), -1.0, name.body == NONE));
}
