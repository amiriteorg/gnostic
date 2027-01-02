// From grainy samples to a picture: samples of earlier frames are carried along to where their surface is now, and what
// is still grainy is smoothed among neighbours on the same surface, by no more than its own uncertainty.
struct Eye { eye: vec3f, p0: f32, into: vec3f, p1: f32, right: vec3f, p2: f32, up: vec3f, p3: f32 }
struct Settings {
  now: Eye,
  was: Eye,
  size: vec2u, step: u32, still: u32,
  // Most samples that a pixel remembers; the brightest single sample allowed.
  most: f32, cap: f32, fresh: f32,
  // Most samples that a pixel remembers where something flows: between these, in shares of the picture. 1 if nothing at
  // all is to be remembered there.
  brief: f32,
  // Size of the last picture, which may have been another.
  before: vec2u, forget: u32,
  // Clear bodies, one bit for each, while something moves that may be seen through them.
  clear: u32,
  stirs: vec4f,
}
@group(0) @binding(0) var<uniform> P: Settings;
@group(0) @binding(1) var<storage, read> a: array<vec4f>;
@group(0) @binding(2) var<storage, read> seen: array<vec4f>;
@group(0) @binding(3) var<storage, read> old: array<vec4f>;
@group(0) @binding(4) var<storage, read> old_seen: array<vec4f>;
@group(0) @binding(5) var<storage, read_write> out: array<vec4f>;
@group(0) @binding(6) var<storage, read_write> work: array<vec4f>;
@group(0) @binding(7) var<storage, read_write> square: array<f32>;
@group(0) @binding(8) var<storage, read> old_square: array<f32>;
// Where a place on each body was in the last picture: rows of a turn and a shift. What does not move stays where it is.
struct Back { x: vec4f, y: vec4f, z: vec4f }
@group(0) @binding(9) var<uniform> back: array<Back, 25>;

fn direction(s: vec4f) -> vec3f {
  let z = sqrt(max(1.0 - dot(s.xy, s.xy), 0.0));
  return vec3f(s.xy, select(-z, z, (u32(max(s.w, 0.0)) & 1u) == 1u));
}
fn place(e: Eye, id: vec2f, size: vec2u, t: f32) -> vec3f {
  let p = (id + 0.5) / vec2f(size) * 2.0 - 1.0;
  return e.eye + normalize(e.into + e.right * p.x - e.up * p.y) * t;
}

const REACH = 0.7;
// Which body a pixel shows; -1 for none.
fn whose(s: vec4f) -> i32 { return select(i32(s.w) >> 1u, -1, s.w < 0.0); }

// How uncertain the mean of so many samples still is.
fn doubt_of(square_: f32, mean: f32, count: f32) -> f32 {
  let unsure = max(square_ - mean * mean, 0.0) / max(count - 1.0, 1.0);
  return select(unsure, max(unsure, mean * mean / count), count < 8.0);
}
@compute @workgroup_size(8, 8)
fn blend(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= P.size)) { return; }
  let i = id.x + P.size.x * id.y;
  var new_ = a[i];
  if (new_.w < 0.0) {
    // Nothing new here: see `parts` in optics.wgsl. What was known stays as it is.
    out[i] = old[i];
    square[i] = old_square[i];
    work[i] = vec4f(old[i].xyz, doubt_of(old_square[i], old[i].y, old[i].w));
    return;
  }
  if (P.cap > 0.0 && new_.y > P.cap) { new_ *= vec4f(vec3f(P.cap / new_.y), (P.cap / new_.y) * (P.cap / new_.y)); }
  var past = vec4f(0.0);
  var past2 = 0.0;
  let s = seen[i];
  let here = (vec2f(id.xy) + 0.5) / vec2f(P.size);
  let stirs = all(here > P.stirs.xy) && all(here < P.stirs.zw);
  let lost = stirs && P.forget == 1u;
  // A pixel on the border of two bodies shows now one, now the other. While something moves its past would never fit; so
  // there any past will do that lies between what is around it now.
  var border = false;
  var low = vec3f(1e30);
  var high = vec3f(0.0);
  var same = vec4f(0.0);
  // What is seen through something clear does not move as that does, and its past stays behind.
  let glass = s.w >= 0.0 && ((P.clear >> (u32(s.w) >> 1u)) & 1u) == 1u;
  var mean = vec3f(0.0);
  var wide = vec3f(0.0);
  if (P.still == 0u) {
    for (var k = 0; k < 9; k++) {
      let g = vec2i(id.xy) + vec2i(k % 3, k / 3) - 1;
      if (any(g < vec2i(0)) || any(g >= vec2i(P.size))) { continue; }
      let j = u32(g.x) + P.size.x * u32(g.y);
      border = border || whose(seen[j]) != whose(s);
      low = min(low, a[j].xyz);
      high = max(high, a[j].xyz);
      if (whose(seen[j]) == whose(s)) { same += vec4f(a[j].xyz, 1.0); }
    }
    // Single samples are grainy, and what is said below would favour the dark ones: with its neighbours on the same body a
    // border knows better what to mix.
    if (border) {
      new_ = vec4f(same.xyz / same.w, 0.0);
      if (P.cap > 0.0 && new_.y > P.cap) { new_ *= P.cap / new_.y; }
      new_.w = new_.y * new_.y;
    }
  }
  if (P.still == 1u) {
    past = old[i];
    past2 = old_square[i];
  } else if (P.most > 0.0 && !lost) {
    // Where this spot was in the last picture.
    var q: vec3f;
    var n = vec3f(0.0);
    if (s.w >= 0.0) {
      let b = back[min(u32(s.w) >> 1u, 24u)];
      let p = vec4f(place(P.now, vec2f(id.xy), P.size, s.z), 1.0);
      let m = vec4f(direction(s), 0.0);
      q = vec3f(dot(b.x, p), dot(b.y, p), dot(b.z, p));
      n = vec3f(dot(b.x, m), dot(b.y, m), dot(b.z, m));
    } else { q = place(P.now, vec2f(id.xy), P.size, 1e4); }
    let v = q - P.was.eye;
    let z = dot(v, P.was.into) / dot(P.was.into, P.was.into);
    if (z > 0.0) {
      let x = vec2f(dot(v, P.was.right) / dot(P.was.right, P.was.right), -dot(v, P.was.up) / dot(P.was.up, P.was.up)) / z;
      let at = (x * 0.5 + 0.5) * vec2f(P.before) - 0.5;
      let c = floor(at);
      let f = at - c;
      var w = 0.0;
      for (var k = 0; k < 4; k++) {
        let g = vec2i(c) + vec2i(k & 1, k >> 1);
        if (any(g < vec2i(0)) || any(g >= vec2i(P.before))) { continue; }
        let j = u32(g.x) + P.before.x * u32(g.y);
        let o = old_seen[j];
        if (!border && whose(s) != whose(o)) { continue; }
        if (!border && s.w >= 0.0) {
          let r = place(P.was, vec2f(g), P.before, o.z) - q;
          if (abs(dot(r, n)) > 0.004 * s.z + 0.2 * length(r) || dot(n, direction(o)) < 0.8) { continue; }
        }
        let b = select(1.0 - f, f, vec2(k & 1, k >> 1) == vec2(1));
        let m = b.x * b.y;
        past += vec4f(old[j].xyz * m, old[j].w * m);
        past2 += old_square[j] * m;
        w += m;
      }
      if (w > 0.02) { past = vec4f(past.xyz / w, past.w / w * min(w * 1.5, 1.0)); past2 /= w; } else { past = vec4f(0.0); past2 = 0.0; }
      if (glass && !border) {
        for (var k = 0; k < 25; k++) {
          let g = clamp(vec2i(id.xy) + vec2i(k % 5, k / 5) - 2, vec2i(0), vec2i(P.size) - 1);
          let l = min(a[u32(g.x) + P.size.x * u32(g.y)].xyz, vec3f(select(1e30, P.cap, P.cap > 0.0)));
          mean += l / 25.0;
          wide += l * l / 25.0;
        }
        wide = REACH * sqrt(max(wide - mean * mean, vec3f(0.0)));
        past = vec4f(clamp(past.xyz, mean - wide, mean + wide), past.w);
      }
      if (border) { past = vec4f(clamp(past.xyz, low, high), past.w); past2 = past.y * past.y; }
    }
  }
  let have = min(past.w, max(select(P.most, P.brief, stirs), 0.0));
  let count = have + P.fresh;
  var light = (past.xyz * have + new_.xyz * P.fresh) / count;
  if (border && P.cap > 0.0) {
    // The film shows nearly the same white for bright and for very bright. To look half covered, a border has to be mixed as
    // it will be seen.
    let part = vec2f(have, P.fresh) / (1.0 + vec2f(past.y, new_.y) * 40.0 / P.cap);
    light = (past.xyz * part.x + new_.xyz * part.y) / (part.x + part.y);
  }
  let sq = (past2 * have + new_.w * P.fresh) / count;
  out[i] = vec4f(light, count);
  square[i] = sq;
  // Smoothing among neighbours of the same body would make a border jagged again: less than nothing says so.
  work[i] = vec4f(light, select(doubt_of(sq, light.y, count), -1.0, border));
}

fn kernel(i: i32) -> f32 { return select(select(0.0625, 0.25, i == 1), 0.375, i == 0); }
// `a` is the last round here, `out` the next.
@compute @workgroup_size(8, 8)
fn smooth_(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= P.size)) { return; }
  let i = id.x + P.size.x * id.y;
  let c = a[i];
  let s = seen[i];
  if (c.w < 0.0) { out[i] = c; return; }
  // The uncertainty itself is uncertain: take it from a few pixels.
  var u = 0.0;
  var uw = 0.0;
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      let g = vec2i(id.xy) + vec2i(x, y);
      if (any(g < vec2i(0)) || any(g >= vec2i(P.size))) { continue; }
      let v = a[u32(g.x) + P.size.x * u32(g.y)].w;
      if (v < 0.0) { continue; }
      let w = 1.0 / f32(1 << u32(abs(x) + abs(y)));
      u += w * v;
      uw += w;
    }
  }
  let doubt = sqrt(max(u / uw, 0.0));
  if (doubt <= 1e-4 * c.y || s.w < 0.0) { out[i] = c; return; }
  let n = direction(s);
  let q = place(P.now, vec2f(id.xy), P.size, s.z);
  let grain = s.z * length(P.now.right) / length(P.now.into) * 2.0 / f32(P.size.x) * f32(P.step);
  var sum = vec4f(c.xyz, c.w * 0.140625) * 0.140625;
  var w = 0.140625;
  for (var y = -2; y <= 2; y++) {
    for (var x = -2; x <= 2; x++) {
      if (x == 0 && y == 0) { continue; }
      let g = vec2i(id.xy) + vec2i(x, y) * i32(P.step);
      if (any(g < vec2i(0)) || any(g >= vec2i(P.size))) { continue; }
      let j = u32(g.x) + P.size.x * u32(g.y);
      let o = seen[j];
      if (o.w < 0.0 || (u32(s.w) >> 1u) != (u32(o.w) >> 1u)) { continue; }
      let l = a[j];
      if (l.w < 0.0) { continue; }
      let r = place(P.now, vec2f(g), P.size, o.z) - q;
      let flat_ = exp(-abs(dot(r, n)) / (0.35 * grain));
      let same = pow(max(dot(n, direction(o)), 0.0), 48.0);
      // Two colours can be as bright as each other. Each of the three is as uncertain as its share says, and more, since a
      // single sample knows only some wavelengths.
      let off = abs(l.xyz - c.xyz) / (sqrt(max(c.xyz / max(c.y, 1e-9), vec3f(0.05))) * vec3f(3.0, 1.0, 3.0));
      let close = exp(-max(max(off.x, off.y), off.z) / (2.5 * doubt + 1e-9));
      let k = kernel(abs(x)) * kernel(abs(y)) * flat_ * same * close;
      sum += vec4f(l.xyz * k, l.w * k * k);
      w += k;
    }
  }
  out[i] = vec4f(sum.xyz / w, sum.w / (w * w));
}
