// Where a photon from the sun starts, for the light that an eye may see and for the heat that it turns into. Needs
// solid.wgsl and the sun `S` from beam.wgsl.

// `hue` says from 0 to 1 which share of the spectrum it is from.
struct Photon { o: vec3f, d: vec3f, hue: f32 }
fn photon(id: u32) -> Photon {
  // Places that fill the opening evenly (Roberts 2018), another set of them in every picture, and each a little beside its
  // place, or the grid that they lie on would show. Every 64 photons share out the colours and the disc of the sun evenly,
  // and no two such groups in the same way: where a photon starts says nothing about its colour.
  seed = vec4u(S.first, 0u, 0u, 7u);
  let shift = roll().xy;
  seed = vec4u(S.first, id >> 6u, 0u, 8u);
  let group = roll().xyz;
  seed = vec4u(S.first + id, id, V.frame, 0u);
  let spot = fract(vec2f(id * vec2u(3242174889u, 2447445414u)) / 4294967296.0 + shift + (roll().xy - 0.5) / sqrt(f32(S.many)));
  let way = fract(vec3f(id * vec3u(3518319155u, 2882110345u, 2360945575u)) / 4294967296.0 + group);
  let r = vec4f(spot, way.xy);
  let r5 = way.z;
  var x: vec2f;
  if (S.round != 0u) {
    x = sqrt(r.x) * S.half.x * vec2f(cos(2.0 * PI * r.y), sin(2.0 * PI * r.y));
  } else {
    let k = r.x * f32(S.slits);
    x = vec2f((floor(k) - 0.5 * f32(S.slits - 1u)) * S.every + (2.0 * fract(k) - 1.0) * S.half.x, (2.0 * r.y - 1.0) * S.half.y);
  }
  let q = sqrt(r.w) * S.angle;
  let d = normalize(S.along + S.u * (q * cos(2.0 * PI * r5)) + S.v * (q * sin(2.0 * PI * r5)));
  return Photon(S.mid + S.u * x.x + S.v * x.y, d, r.z);
}
// One direction by chance into which mist throws light that came along `d`.
fn aside(d: vec3f) -> vec3f {
  let g = 0.75;
  let r = roll();
  let k = (1.0 - g * g) / (1.0 - g + 2.0 * g * r.x);
  let c = clamp((1.0 + g * g - k * k) / (2.0 * g), -1.0, 1.0);
  let s = sqrt(1.0 - c * c);
  return axes(d) * vec3f(s * cos(2.0 * PI * r.y), s * sin(2.0 * PI * r.y), c);
}
// Evenly bright to all sides of a surface.
fn evenly(n: vec3f, r: vec2f) -> vec3f {
  let q = sqrt(r.x);
  return axes(n) * vec3f(q * cos(2.0 * PI * r.y), q * sin(2.0 * PI * r.y), sqrt(1.0 - r.x));
}
