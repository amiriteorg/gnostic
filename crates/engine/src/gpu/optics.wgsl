// What surfaces do with light, for the eye, which follows it backwards, and for the sun, whose light is followed forwards.
// Needs solid.wgsl, the table `optic`, ink in a picture `inks`, and the constants `WATER` and `INK`, and `SUNNY` for all that
// the sun sends instead of what an eye or a heat camera sees.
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
  dye: u32,
  // The picture falls into so many parts, tiles that lie spread all over it. Only those of `part` get new samples now, and the
  // last time that happened was `late` pictures ago.
  parts: u32, part: u32, late: u32,
  // The air that is worked out: its lower corner and how many of its cubes lie along a centimetre; how many there are.
  air: vec4f, air_n: vec4u,
}
// Tables of the index: visible every 5 nm from 380 nm, heat every 0.1 µm from 7.5 µm, at 12 temperatures.
const SEEN = 81u;
const WARM = 61u;
const LEVELS = 12u;
// How far the little mirrors of the polished bench lean, as `GLOSS` in room.rs.
const GLOSS = 0.08;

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
// The clear liquid at this place, where the way leaves the solid `from_`.
fn soaked(from_: u32, p: vec3f) -> u32 {
  var at = NONE;
  // A solid has no form of its own among the melts, so this always begins at V.liquid. Written like that, as the same for all
  // ways that the card follows at once, a driver of NVIDIA's for Vulkan (576.65) went round in it for ever.
  for (var i = select(V.bodies, V.liquid, bodies[from_].melt == 0u); i < V.bodies; i++) {
    let b = bodies[i];
    if (at == NONE && b.melt != 0u && (b.clear & 1u) == 1u) {
      let g = (p - b.lo) / b.step;
      if (all(g > vec3f(0.0)) && all(g < vec3f(b.n)) && melted(b, g).x < 0.0) { at = i; }
    }
  }
  return at;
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
  if (MELTS && h.side == SKIN) { return melt_out(b, h.p); }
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
  // From 0.3 to 4 µm, each row of the table as many percent farther on.
  if (SUNNY) { return clamp(log(um / 0.3) * (f32(SEEN + WARM) - 1.0) / 2.5902672, vec4f(0.0), vec4f(f32(SEEN + WARM) - 1.001)); }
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
// From here on a finish spreads light so far that an eye which looks backwards finds the sun in it.
const BROAD = 0.1;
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
fn day(um: vec4f) -> vec4f {
  let x = clamp((um - 0.38) * 200.0, vec4f(0.0), vec4f(f32(SEEN) - 1.001));
  let at = arrayLength(&optic) - 2u * SEEN;
  let i = at + 2u * vec4u(x) + 1u;
  let a = vec4f(optic[i.x].y, optic[i.y].y, optic[i.z].y, optic[i.w].y);
  let b = vec4f(optic[i.x + 2u].y, optic[i.y + 2u].y, optic[i.z + 2u].y, optic[i.w + 2u].y);
  return mix(a, b, fract(x));
}
// What the eye makes of a place in the table of wavelengths: X, Y, Z.
fn observer(x: f32) -> vec3f {
  let i = arrayLength(&optic) - 2u * SEEN + 2u * u32(x);
  let f = fract(x);
  return vec3f(mix(optic[i], optic[i + 2u], f), mix(optic[i + 1u].x, optic[i + 3u].x, f));
}
// How far it is from here to the opening for the sun, if this way leads through it.
fn opening(p: vec3f, d: vec3f) -> f32 {
  let c = dot(d, S.along);
  if (c > -1e-4) { return FAR; }
  let t = dot(S.mid - p, S.along) / c;
  if (t <= 0.0) { return FAR; }
  let q = p + d * t - S.mid;
  var x = dot(q, S.u);
  let y = dot(q, S.v);
  if (S.round != 0u) { return select(FAR, t, x * x + y * y < S.half.x * S.half.x); }
  // The nearest slit.
  let half = 0.5 * f32(S.slits - 1u);
  x -= (clamp(round(x / S.every + half), 0.0, 2.0 * half) - half) * S.every;
  return select(FAR, t, abs(x) < S.half.x && abs(y) < S.half.y);
}
// Which part of a way runs through mist: from where to where.
fn misty(o: vec3f, d: vec3f, far: f32) -> vec2f {
  let v = d * S.grain.xyz;
  let g = (o - S.fog.xyz) * S.grain.xyz;
  let one = 1.0 / select(v, vec3f(1e-9), abs(v) < vec3f(1e-9));
  let a = -g * one;
  let c = (vec3f(S.fog_n.xyz) - g) * one;
  let low = min(a, c);
  let high = max(a, c);
  return vec2f(max(max(low.x, low.y), max(low.z, 0.0)), min(min(high.x, high.y), min(high.z, far)));
}
