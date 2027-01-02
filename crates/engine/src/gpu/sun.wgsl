// Sunlight that comes in through an opening, followed forwards: an eye that looks backwards would hardly ever find the sun
// behind a prism. Every photon has one wavelength. Where it lands on the bench it is counted in a small cell; if there is
// mist, also along its way.
@group(0) @binding(0) var<uniform> V: View;
@group(0) @binding(1) var<storage, read> sides: array<Side>;
@group(0) @binding(2) var<storage, read> bodies: array<Body>;
@group(0) @binding(3) var<storage, read> state: array<vec4f>;
@group(0) @binding(4) var<storage, read> optic: array<vec2f>;
@group(0) @binding(5) var melts: texture_3d<f32>;
@group(0) @binding(6) var soft: sampler;
@group(0) @binding(7) var inks: texture_3d<f32>;
@group(0) @binding(8) var<uniform> S: Sun;
// Wavelengths, each as likely as it counts for the eye, and what light of it counts for X, Y and Z.
@group(0) @binding(9) var<storage, read> hues: array<vec4f>;
// Four counts for each cell: first the bench, then the wide piece of it, then the mist.
@group(0) @binding(10) var<storage, read_write> cells: array<atomic<u32>>;

const WHOLE = false;
override WATER = true;
override INK = true;
const ONE = 1024.0;
const HUES = 256.0;

// Counts whole numbers; what is left over counts by chance.
fn count(at: u32, w: vec4f) {
  let n = vec4u(w * ONE + roll());
  if (n.x > 0u) { atomicAdd(&cells[at], n.x); }
  if (n.y > 0u) { atomicAdd(&cells[at + 1u], n.y); }
  if (n.z > 0u) { atomicAdd(&cells[at + 2u], n.z); }
  if (n.w > 0u) { atomicAdd(&cells[at + 3u], n.w); }
}
// How much of the light mist throws into which direction: mostly on (Henyey and Greenstein, 1941).
fn onwards(c: f32) -> f32 {
  let g = 0.75;
  let s = 1.0 + g * g - 2.0 * g * c;
  return (1.0 - g * g) / (4.0 * PI * s * sqrt(s));
}
// One such direction by chance, for light that came along `d`.
fn aside(d: vec3f) -> vec3f {
  let g = 0.75;
  let r = roll();
  let k = (1.0 - g * g) / (1.0 - g + 2.0 * g * r.x);
  let c = clamp((1.0 + g * g - k * k) / (2.0 * g), -1.0, 1.0);
  let s = sqrt(1.0 - c * c);
  return axes(d) * vec3f(s * cos(2.0 * PI * r.y), s * sin(2.0 * PI * r.y), c);
}
// Counts how the mist along a way is lit, and says where it throws the light aside, if it does.
fn haze(o: vec3f, d: vec3f, far: f32, w: vec3f) -> f32 {
  let way = misty(o, d, far);
  if (way.y <= way.x) { return FAR; }
  let free = way.x - log(max(1.0 - roll().x, 1e-9)) / S.grain.w;
  let g = (o - S.fog.xyz) * S.grain.xyz;
  let v = d * S.grain.xyz;
  let step = (min(way.y, free) - way.x) / 16.0;
  let r = roll().x;
  for (var i = 0.0; i < 16.0; i += 1.0) {
    let t = way.x + (i + r) * step;
    // Spread among the cells around it by chance, so softly that a thin sheet of light shows no steps.
    let q = vec3u(clamp(g + v * t + roll().xyz - roll().xyz, vec3f(0.0), vec3f(S.fog_n.xyz) - 1.0));
    let k = onwards(dot(d, normalize(V.eye - o - d * t))) * step;
    count(4u * (u32(S.plate.w * S.plate.w + S.wide.w * S.wide.w) + q.x + S.fog_n.x * (q.y + S.fog_n.y * q.z)), vec4f(w * k, 0.0));
  }
  return select(FAR, free, free < way.y);
}
// Shares what lands here among the four nearest cells of a piece of the bench, whose first is `from_`.
fn land(piece: vec4f, from_: u32, p: vec2f, w: vec4f) {
  let g = (p - piece.xy) * piece.z - 0.5;
  let c = floor(g);
  let f = g - c;
  let n = i32(piece.w);
  for (var i = 0u; i < 4u; i++) {
    let o = vec2u(i & 1u, i >> 1u);
    let s = vec2i(c) + vec2i(o);
    if (any(s < vec2i(0)) || any(s >= vec2i(n))) { continue; }
    let k = select(1.0 - f, f, o == vec2u(1u));
    count(4u * (from_ + u32(s.x + n * s.y)), w * k.x * k.y);
  }
}
@compute @workgroup_size(64)
fn send(@builtin(global_invocation_id) id: vec3u) {
  // Places that fill the opening evenly (Roberts 2018), another set of them in every picture, and each a little beside its
  // place, or the grid that they lie on would show. Every 64 photons share out the colours and the disc of the sun evenly,
  // and no two such groups in the same way: where a photon starts says nothing about its colour.
  seed = vec4u(S.first, 0u, 0u, 7u);
  let shift = roll().xy;
  seed = vec4u(S.first, id.x >> 6u, 0u, 8u);
  let group = roll().xyz;
  seed = vec4u(S.first + id.x, id.x, V.frame, 0u);
  let spot = fract(vec2f(id.x * vec2u(3242174889u, 2447445414u)) / 4294967296.0 + shift + (roll().xy - 0.5) / sqrt(f32(S.many)));
  let way = fract(vec3f(id.x * vec3u(3518319155u, 2882110345u, 2360945575u)) / 4294967296.0 + group);
  let r = vec4f(spot, way.xy);
  let r5 = way.z;
  var x: vec2f;
  if (S.round != 0u) {
    x = sqrt(r.x) * S.half.x * vec2f(cos(2.0 * PI * r.y), sin(2.0 * PI * r.y));
  } else {
    let k = r.x * f32(S.slits);
    x = vec2f((floor(k) - 0.5 * f32(S.slits - 1u)) * S.every + (2.0 * fract(k) - 1.0) * S.half.x, (2.0 * r.y - 1.0) * S.half.y);
  }
  var o = S.mid + S.u * x.x + S.v * x.y;
  let q = sqrt(r.w) * S.angle;
  var d = normalize(S.along + S.u * (q * cos(2.0 * PI * r5)) + S.v * (q * sin(2.0 * PI * r5)));
  let at = min(u32(r.z * HUES), u32(HUES) - 1u);
  let light = hues[at].yzw;
  let um = vec4f(mix(hues[at].x, hues[at + 1u].x, fract(r.z * HUES)));
  var gain = 1.0;
  var inside = NONE;
  var wet = NONE;
  var water = Index(vec4f(1.0), vec4f(0.0));
  if (WATER && V.liquid != NONE) { water = index(bodies[V.liquid].bare, um, 293.0); }
  var dye = 0.0;
  if (INK) { dye = index(V.dye.x, um, 293.0).k.x; }
  for (var turn = 0u; turn < 24u; turn++) {
    var far = FAR;
    if (inside == NONE && d.z < 0.0 && V.bare == 0u) { far = max(-o.z / d.z, 0.0); }
    let floor_ = far < FAR;
    let h = nearest(o, d, far, inside, wet);
    let deep = WATER && wet != NONE && inside == NONE;
    if (deep) {
      var k = water.k.x * h.t;
      if (INK) { k += dye * tint(bodies[wet], o, d, min(h.t, 100.0), roll().x); }
      gain *= exp(-min(4.0e4 * PI * k / um.x, 60.0));
    } else if (S.fog_n.w != 0u && inside == NONE) {
      let at = haze(o, d, h.t, light * gain);
      if (at < FAR) {
        o += d * at;
        d = aside(d);
        continue;
      }
    }
    if (h.body == NONE) {
      if (!floor_) { return; }
      let p = o + d * h.t;
      let m = Index(vec4f(1.5) / select(vec4f(1.0), water.n, deep), vec4f(0.0));
      let below = 1.0 - glassy(m.n, -d.z).x;
      // What the gloss throws towards the eye, as `answer` has it.
      let back = normalize(V.eye - p);
      let a2 = 0.22 * 0.22;
      let half = normalize(back - d);
      let gloss = glassy(m.n, clamp(dot(half, back), 0.0, 1.0)).x * spread(half.z, a2)
        / (4.0 * max(back.z, 1e-3) * -d.z * (1.0 + lambda(max(back.z, 1e-3), a2) + lambda(-d.z, a2)));
      let w = vec4f(light * below, light.y * min(gloss, 1e4)) * gain;
      land(S.plate, 0u, p.xy, w);
      land(S.wide, u32(S.plate.w * S.plate.w), p.xy, w);
      return;
    }
    var n = normal(h);
    let b = dressed(h, n);
    let out = h.body == select(inside, wet, deep);
    if (out) { n = -n; }
    if (dot(n, d) > -1e-3) { n = normalize(n - d * (dot(n, d) + 2e-3)); }
    let warm = warmth(b, h.p);
    var m = index(b.face, um, warm.x);
    if (warm.y > 0.0) { m = under(m, index(b.bare + 1u, um, warm.x), warm.y, um, clamp(-dot(n, d), 0.0, 1.0)); }
    o += d * h.t;
    if ((b.clear & 1u) != 0u) {
      var ratio = m.n.x;
      var next = wet;
      if (WATER && b.melt != 0u) {
        ratio = select(water.n.x, 1.0 / water.n.x, out);
        next = select(h.body, NONE, out);
      } else if (deep) { ratio = m.n.x / water.n.x; }
      if (inside != NONE) {
        var k = m.k.x;
        if (INK) { k += dye * b.ink.x; }
        gain *= exp(-min(4.0e4 * PI * k / um.x * h.t, 60.0));
        ratio = 1.0 / m.n.x;
        if (WATER && V.liquid != NONE) {
          next = soaked(o);
          if (next != NONE) { ratio *= water.n.x; }
        }
      }
      let c = -dot(n, d);
      if (roll().x < glassy(vec4f(ratio), c).x) {
        d = reflect(d, n);
      } else {
        let e = 1.0 / ratio;
        d = normalize(e * d + (e * c - sqrt(max(1.0 - e * e * (1.0 - c * c), 0.0))) * n);
        wet = next;
        if (b.melt == 0u) { inside = select(NONE, h.body, inside == NONE); }
      }
    } else {
      if (deep) { m = Index(m.n / water.n, m.k / water.n); }
      if (b.rough < 0.004) {
        gain *= conductor(m, clamp(-dot(n, d), 0.0, 1.0)).x;
        d = reflect(d, n);
      } else {
        let g = bounce(b.rough, m, n, -d, roll().xy);
        gain *= g.f.x;
        d = g.d;
      }
    }
    if (gain < 0.1) {
      if (roll().x > 2.0 * gain) { return; }
      gain = 0.5;
    }
  }
}
