// What sunlight leaves behind as heat. Photons of all its wavelengths, each with the same share of its energy, are followed
// through the same things as the ones in sun.wgsl; here it counts where they end: in a surface that does not throw them back,
// or on the way through something that is not quite clear.
@group(0) @binding(0) var<uniform> V: View;
@group(0) @binding(1) var<storage, read> sides: array<Side>;
@group(0) @binding(2) var<storage, read> bodies: array<Body>;
@group(0) @binding(3) var<storage, read> state: array<vec4f>;
// As in sun.wgsl, but for the wavelengths of `slot` below.
@group(0) @binding(4) var<storage, read> optic: array<vec2f>;
@group(0) @binding(5) var melts: texture_3d<f32>;
@group(0) @binding(6) var soft: sampler;
@group(0) @binding(7) var inks: texture_3d<f32>;
@group(0) @binding(8) var<uniform> S: Sun;
// Micrometres between which the sun sends equal parts of its energy.
@group(0) @binding(9) var<storage, read> hues: array<f32>;
// One count for each body, for the bench and for what leaves, then one for each box of heat.
@group(0) @binding(10) var<storage, read_write> counts: array<atomic<u32>>;

const WHOLE = true;
const SUNNY = true;
override MELTS = true;
override WATER = true;
override INK = true;
const ONE = 1024.0;
// Parts of the spectrum.
const HUES = 128u;
// Counts before those of the boxes: as many bodies as there may be, the bench and the sky.
const SUMS = 32u;
const SKY = 31u;

fn add(at: u32, gain: f32) {
  let n = u32(gain * ONE + roll().x);
  if (n > 0u) { atomicAdd(&counts[at], n); }
}
fn holds(b: Body, q: vec3i) -> u32 {
  let c = vec3u(clamp(q, vec3i(0), vec3i(b.n) - 1));
  let at = b.cell + c.x + b.n.x * (c.y + b.n.y * c.z);
  return select(NONE, at, state[at].x > 0.0);
}
// Leaves heat in the box at a place of a body, `p` in its own directions; from a surface a little below it, where `up` leads
// out. A box that the surface hardly touches is part of one beside or below it.
fn leave(who: u32, p: vec3f, up: vec3f, gain: f32) {
  add(who, gain);
  let b = bodies[who];
  if (b.cell == NONE) { return; }
  let g = (p - b.lo) / b.step;
  var at = NONE;
  for (var k = 0u; k < 3u && at == NONE; k++) { at = holds(b, vec3i(floor(g - (0.1 + 0.4 * f32(k)) * up))); }
  for (var i = 0u; i < 27u && at == NONE; i++) {
    at = holds(b, vec3i(floor(g)) + vec3i(vec3u(i % 3u, (i / 3u) % 3u, i / 9u)) - 1);
  }
  if (at != NONE) { add(SUMS + at, gain); }
}
// Leaves heat all along a way through something clear, at one place of it by chance: where less light comes, less often.
// Says what is left.
fn fade(who: u32, o: vec3f, d: vec3f, far: f32, deep: f32, gain: f32) -> f32 {
  let left = exp(-min(deep, 60.0));
  // So little is rounded to nothing anyhow.
  if (1.0 - left < 1e-6) { return gain; }
  let r = roll().x;
  let t = select(-log(1.0 - r * (1.0 - left)) / deep, r, deep < 1e-3) * far;
  let b = bodies[who];
  let p = o + d * t;
  if (b.melt != 0u) { leave(who, p, vec3f(0.0), gain * (1.0 - left)); } else { leave(who, inner(b, p - b.at), vec3f(0.0), gain * (1.0 - left)); }
  return gain * left;
}
@compute @workgroup_size(64)
fn bask(@builtin(global_invocation_id) id: vec3u) {
  let from_ = photon(id.x);
  var o = from_.o;
  var d = from_.d;
  let hue = from_.hue * f32(HUES);
  let at = min(u32(hue), HUES - 1u);
  let um = vec4f(mix(hues[at], hues[at + 1u], fract(hue)));
  var gain = 1.0;
  var inside = NONE;
  var wet = NONE;
  var water = Index(vec4f(1.0), vec4f(0.0));
  if (WATER && V.liquid != NONE) { water = index(bodies[V.liquid].bare, um, 293.0); }
  var dye = 0.0;
  if (INK) { dye = index(V.dye, um, 293.0).k.x; }
  for (var turn = 0u; turn < 32u; turn++) {
    var far = FAR;
    if (inside == NONE && d.z < 0.0 && V.bare == 0u) { far = max(-o.z / d.z, 0.0); }
    let floor_ = far < FAR;
    let h = nearest(o, d, far, inside, wet);
    let deep = WATER && wet != NONE && inside == NONE;
    if (deep) {
      var k = water.k.x * h.t;
      if (INK) { k += dye * tint(bodies[wet], o, d, min(h.t, 100.0), roll().x); }
      gain = fade(wet, o, d, h.t, 4.0e4 * PI * k / um.x, gain);
    } else if (S.fog_n.w != 0u && inside == NONE) {
      let way = misty(o, d, h.t);
      let free = way.x - log(max(1.0 - roll().x, 1e-9)) / S.grain.w;
      if (free < way.y) {
        o += d * free;
        d = aside(d);
        continue;
      }
    }
    if (h.body == NONE) {
      if (!floor_) { break; }
      o += d * h.t;
      let m = vec4f(1.5) / select(vec4f(1.0), water.n, deep);
      let r = roll();
      if (r.z < glassy(m, -d.z).x) {
        d.z = -d.z;
      } else {
        let lost = gain * (1.0 - V.bench);
        add(V.bodies, lost);
        if (V.slab_n.w != 0u) {
          let g = floor((o.xy - V.slab.xy) / V.slab.zw);
          if (all(g >= vec2f(0.0)) && all(g < vec2f(V.slab_n.yz))) { add(SUMS + V.slab_n.x + u32(g.x) + V.slab_n.y * u32(g.y), lost); }
        }
        gain -= lost;
        d = evenly(vec3f(0.0, 0.0, 1.0), r.xy);
      }
    } else {
      var n = normal(h);
      let b = dressed(h, n);
      let up = inner(b, n);
      let out = h.body == select(inside, wet, deep);
      if (out) { n = -n; }
      if (dot(n, d) > -1e-3) { n = normalize(n - d * (dot(n, d) + 2e-3)); }
      let warm = warmth(b, h.p);
      var m = index(b.face, um, warm.x);
      if (warm.y > 0.0) { m = under(m, index(b.bare + 1u, um, warm.x), warm.y, um, clamp(-dot(n, d), 0.0, 1.0)); }
      let start = o;
      o += d * h.t;
      let c = clamp(-dot(n, d), 0.0, 1.0);
      if ((b.clear & 1u) != 0u) {
        var ratio = m.n.x;
        var next = wet;
        if (WATER && b.melt != 0u) {
          ratio = select(water.n.x, 1.0 / water.n.x, out);
          next = select(h.body, NONE, out);
        } else if (deep) { ratio = m.n.x / water.n.x; }
        if (inside != NONE) {
          var k = max(m.k.x, 0.0);
          if (INK) { k += dye * b.ink.x; }
          gain = fade(inside, start, d, h.t, 4.0e4 * PI * k / um.x * h.t, gain);
          ratio = 1.0 / m.n.x;
          if (WATER && V.liquid != NONE) {
            next = soaked(inside, o);
            if (next != NONE) { ratio *= water.n.x; }
          }
        }
        if (roll().x < glassy(vec4f(ratio), c).x) {
          d = reflect(d, n);
        } else {
          let e = 1.0 / ratio;
          d = normalize(e * d + (e * c - sqrt(max(1.0 - e * e * (1.0 - c * c), 0.0))) * n);
          wet = next;
          if (b.melt == 0u) { inside = select(NONE, h.body, inside == NONE); }
        }
      } else {
        // See `optics` in eye.rs.
        let white = max(-m.k.x, 0.0);
        m.k = max(m.k, vec4f(0.0));
        if (deep) { m = Index(m.n / water.n, m.k / water.n); }
        let r = roll();
        // One of the small mirrors that a rough surface is made of.
        let x = axes(n);
        let v = -d * x;
        let q = facet(v, max(b.rough, 1e-3), r.xy);
        let top = conductor(m, clamp(dot(v, q), 0.0, 1.0)).x;
        var kept = top;
        if (white > 0.0 && r.z >= top) {
          kept = white * (1.0 - conductor(m, sqrt(1.0 - r.x)).x);
          d = evenly(n, r.xy);
        } else {
          if (white > 0.0) { kept = 1.0; }
          var back = reflect(-v, q);
          // What is thrown down meets another of them.
          if (back.z <= 0.0) {
            back.z = max(-back.z, 1e-3);
            if (white == 0.0) { kept *= conductor(m, clamp(back.z, 0.0, 1.0)).x; }
          }
          d = normalize(x * back);
        }
        leave(h.body, h.p, up, gain * (1.0 - kept));
        gain *= kept;
      }
    }
    if (gain < 0.1) {
      if (roll().x > 2.0 * gain) { return; }
      gain = 0.5;
    }
  }
  add(SKY, gain);
}
