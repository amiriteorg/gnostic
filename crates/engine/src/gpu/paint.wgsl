// The last step: from light to a screen. For the eye a camera's exposure and film curve, for heat and X-rays a scale.
struct Show {
  out: vec2f, size: vec2f,
  exposure: f32, band: u32, low: f32, high: f32,
  body: f32, glare: f32, speckle: u32, p1: f32,
}
@group(0) @binding(0) var<uniform> S: Show;
@group(0) @binding(1) var<storage, read> light: array<vec4f>;
@group(0) @binding(2) var<storage, read> seen: array<vec4f>;
@group(0) @binding(3) var<storage, read> scale: array<vec4f>;
@group(0) @binding(4) var<storage, read> halo: array<vec4f>;

@vertex
fn corner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1), 0.0, 1.0);
}
fn pixel(p: vec2i) -> vec4f {
  let q = clamp(p, vec2i(0), vec2i(S.size) - 1);
  return light[u32(q.x) + u32(S.size.x) * u32(q.y)];
}
// Between pixels by a curve that keeps edges sharp (Catmull and Rom), and through values as the film shows them: halfway from
// dark to glaring white is still white.
fn sharp(at: vec2f) -> vec3f {
  let c = floor(at - 0.5);
  let f = at - 0.5 - c;
  let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
  let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
  let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
  let w3 = f * f * (-0.5 + 0.5 * f);
  let wx = vec4f(w0.x, w1.x, w2.x, w3.x);
  let wy = vec4f(w0.y, w1.y, w2.y, w3.y);
  var sum = vec3f(0.0);
  var lo = vec3f(1e30);
  var hi = vec3f(0.0);
  for (var y = 0; y < 4; y++) {
    for (var x = 0; x < 4; x++) {
      var l = pixel(vec2i(c) + vec2i(x - 1, y - 1)).xyz;
      if (S.band == 0u) { l /= 1.0 + max(l.y, 0.0) * S.exposure; }
      sum += l * wx[x] * wy[y];
      if (x > 0 && x < 3 && y > 0 && y < 3) { lo = min(lo, l); hi = max(hi, l); }
    }
  }
  let l = clamp(sum, lo, hi);
  return select(l, l / max(1.0 - l.y * S.exposure, 1e-6), S.band == 0u);
}
// True up to 70 % of white. Above, each layer of the film bends over by itself, and a little light leaks from one
// layer to the next: what is much too bright turns from its colour through yellow to white, as in a photograph.
fn bend(x: f32) -> f32 {
  let knee = 0.7;
  if (x <= knee) { return max(x, 0.0); }
  return 1.0 - (1.0 - knee) * (1.0 - knee) / (x + 1.0 - 2.0 * knee);
}
fn film(x_: vec3f) -> vec3f {
  let leak = 0.07;
  let weights = vec3f(0.2126, 0.7152, 0.0722);
  // Of violet that is much too bright the red part would grow as bright as the blue one, and make it pink. So blue light turns
  // white all at once.
  let over = max(min(x_.b - 1.0, x_.b - max(x_.r, x_.g)), 0.0);
  let x = mix(vec3f(dot(x_, weights)), x_, 1.0 / (1.0 + 0.02 * over * over));
  let c = mix(x, vec3f(dot(x, weights)), leak);
  let y = vec3f(bend(c.r), bend(c.g), bend(c.b));
  return clamp((y - vec3f(dot(y, weights)) * leak) / (1.0 - leak), vec3f(0.0), vec3f(1.0));
}
fn encode(c: vec3f) -> vec3f {
  return select(1.055 * pow(max(c, vec3f(0.0)), vec3f(1.0 / 2.4)) - 0.055, 12.92 * c, c <= vec3f(0.0031308));
}
// Light in step with itself makes grains on every rough surface: the waves from its hills and hollows add up here and wipe
// each other out there. White powder also mixes both polarisations, so two such patterns lie over each other.
fn speckle(at: vec2f) -> f32 {
  let q = at / 1.45;
  let c = vec2i(floor(q));
  var e = vec4f(0.0);
  var all = 0.0;
  for (var k = 0; k < 16; k++) {
    let g = c + vec2i(k & 3, k >> 2) - 1;
    let r = vec2f(g) + 0.5 - q;
    let w = exp(-1.4 * dot(r, r));
    var h = (u32(g.x) * 73856093u) ^ (u32(g.y) * 19349663u) ^ (S.speckle * 83492791u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    let turn = vec2f(f32(h & 0xffffu), f32(h >> 16u)) * (6.2831853 / 65536.0);
    e += w * vec4f(cos(turn), sin(turn));
    all += w * w;
  }
  return 0.5 * dot(e, e) / all;
}
@fragment
fn paint(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let q = at.xy / S.out * S.size;
  let l = sharp(q);
  if (S.band == 0u) {
    var x = l;
    if (S.glare > 0.0) {
      let g = ceil(S.size / 8.0);
      let p = q / 8.0 - 0.5;
      let c = floor(p);
      let f = p - c;
      var h = vec3f(0.0);
      for (var k = 0; k < 4; k++) {
        let o = clamp(vec2i(c) + vec2i(k & 1, k >> 1), vec2i(0), vec2i(g) - 1);
        let w = select(1.0 - f, f, vec2(k & 1, k >> 1) == vec2(1));
        h += halo[u32(o.x) + u32(g.x) * u32(o.y)].xyz * w.x * w.y;
      }
      x = mix(l, h, S.glare);
    }
    x *= S.exposure;
    let rgb = vec3f(
      3.2404542 * x.x - 1.5371385 * x.y - 0.4985314 * x.z,
      -0.969266 * x.x + 1.8760108 * x.y + 0.041556 * x.z,
      0.0556434 * x.x - 0.2040259 * x.y + 1.0572252 * x.z);
    // A colour that no screen can show moves towards grey of the same brightness until one can.
    let y = max(x.y, 1e-9);
    let least = min(min(rgb.r, rgb.g), rgb.b);
    var c = rgb;
    if (least < 0.0) { c = mix(vec3f(y), rgb, y / (y - least)); }
    // Dither, so that dark slopes show no steps.
    let grain = fract(52.9829189 * fract(dot(floor(at.xy), vec2f(0.06711056, 0.00583715)))) - 0.5;
    return vec4f(encode(film(c)) + grain / 255.0, 1.0);
  }
  if (S.band == 3u) {
    // 532 nm is a green that no screen can show; this is about what the filters of a camera make of it.
    return vec4f(encode(film(vec3f(0.05, 1.0, 0.14) * (max(l.y, 0.0) * speckle(at.xy) * S.exposure))), 1.0);
  }
  if (S.band == 4u) { return vec4f(encode(vec3f(0.95 * clamp(l.y, 0.0, 1.0))), 1.0); }
  var x = 0.0;
  if (S.band == 1u) {
    // `scale` starts with kelvin at even steps of the square root of the radiance.
    let k = clamp(sqrt(max(l.y, 0.0)) / scale[0].y * 1023.0, 0.0, 1022.9);
    let i = u32(k);
    let kelvin = mix(scale[i].x, scale[i + 1u].x, fract(k));
    x = (kelvin - S.low) / (S.high - S.low);
  } else {
    // A radiograph: the film turns dark where rays arrive, so dense things stay bright.
    x = clamp(-log(max(l.y, 1e-7)) / S.high, 0.0, 1.0);
    return vec4f(encode(vec3f(0.012) + vec3f(0.86, 0.93, 1.0) * pow(x, 1.6)), 1.0);
  }
  // Black, violet, red, orange, white: brightness rises evenly, so equal steps of temperature look equal.
  let c = array(vec3f(0.0015, 0.0005, 0.014), vec3f(0.17, 0.045, 0.36), vec3f(0.45, 0.10, 0.43), vec3f(0.73, 0.21, 0.33), vec3f(0.93, 0.41, 0.15), vec3f(0.985, 0.68, 0.10), vec3f(0.988, 0.998, 0.645));
  let v = clamp(x, 0.0, 1.0) * 6.0;
  let i = min(u32(v), 5u);
  return vec4f(mix(c[i], c[i + 1u], v - f32(i)), 1.0);
}
