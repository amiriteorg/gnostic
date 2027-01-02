// What the photons of a picture left in the cells, added to what earlier ones did, and made into pictures for the eye.
@group(0) @binding(0) var<uniform> S: Sun;
@group(0) @binding(1) var<storage, read_write> cells: array<atomic<u32>>;
@group(0) @binding(2) var<storage, read_write> sums: array<vec4f>;
// Means of 8 x 8 cells, of the faint ones only.
@group(0) @binding(3) var<storage, read_write> faint: array<vec4f>;
@group(0) @binding(4) var picture: texture_storage_3d<rgba16float, write>;

// Which piece of the bench this is for: the fine one or the wide one. Where its cells begin, and how many lie along a side.
override WIDE = false;
fn piece() -> vec2u { return select(vec2u(0u, u32(S.plate.w)), vec2u(u32(S.plate.w * S.plate.w), u32(S.wide.w)), WIDE); }
fn add_up(at: u32) -> vec4f {
  let new_ = vec4f(
    f32(atomicExchange(&cells[4u * at], 0u)), f32(atomicExchange(&cells[4u * at + 1u], 0u)),
    f32(atomicExchange(&cells[4u * at + 2u], 0u)), f32(atomicExchange(&cells[4u * at + 3u], 0u)),
  );
  let sum = sums[at] * S.keep + new_;
  sums[at] = sum;
  return sum;
}
@compute @workgroup_size(8, 8)
fn gather(@builtin(global_invocation_id) id: vec3u) {
  let n = piece();
  if (any(id.xy >= n.yy)) { return; }
  _ = add_up(n.x + id.x + n.y * id.y);
}
// Light that so few photons brought that one sees each of them: about how many, for the cells around this one.
const FEW = 50.0;
fn around(c: vec2u) -> f32 {
  let at = piece().x;
  let n = i32(piece().y);
  var sum = 0.0;
  for (var i = 0; i < 9; i++) {
    let q = clamp(vec2i(c) + vec2i(i % 3, i / 3) - 1, vec2i(0), vec2i(n - 1));
    sum += dot(sums[at + u32(q.x + n * q.y)].xyz, vec3f(1.0 / 1024.0));
  }
  return sum;
}
// Where it is faint, neighbours that are as faint say together how bright it is. What is bright does not count, so that no
// light runs into a shadow.
@compute @workgroup_size(8, 8)
fn blocks(@builtin(global_invocation_id) id: vec3u) {
  let at = piece().x;
  let n = piece().y;
  var sum = vec4f(0.0);
  var many = 0.0;
  for (var i = 0u; i < 64u; i++) {
    let c = 8u * id.xy + vec2u(i & 7u, i >> 3u);
    if (around(c) >= FEW) { continue; }
    sum += sums[at + c.x + n * c.y];
    many += 1.0;
  }
  faint[at / 64u + id.x + n / 8u * id.y] = vec4f(sum.xyz / max(many, 1.0), many);
}
@compute @workgroup_size(8, 8)
fn bench(@builtin(global_invocation_id) id: vec3u) {
  let at = piece().x;
  let n = piece().y;
  if (any(id.xy >= vec2u(n))) { return; }
  var light = sums[at + id.x + n * id.y];
  let few = around(id.xy);
  if (few < FEW) {
    let m = i32(n / 8u);
    let g = (vec2f(id.xy) + 0.5) / 8.0 - 0.5;
    let c = floor(g);
    let f = g - c;
    var sum = vec4f(0.0);
    for (var i = 0; i < 4; i++) {
      let o = vec2i(i & 1, i >> 1);
      let q = clamp(vec2i(c) + o, vec2i(0), vec2i(m - 1));
      let k = select(1.0 - f, f, o == vec2i(1));
      let v = faint[at / 64u + u32(q.x + m * q.y)];
      sum += vec4f(v.xyz, 1.0) * k.x * k.y * v.w;
    }
    let part = few / FEW;
    light = vec4f(mix(sum.xyz / max(sum.w, 1e-9), light.xyz, part * part), light.w * part);
  }
  textureStore(picture, vec3u(id.xy, 0u), min(light * select(S.worth.x, S.worth.y, WIDE), vec4f(6e4)));
}
@compute @workgroup_size(4, 4, 4)
fn fog(@builtin(global_invocation_id) id: vec3u) {
  textureStore(picture, id, min(add_up(u32(S.plate.w * S.plate.w + S.wide.w * S.wide.w) + id.x + S.fog_n.x * (id.y + S.fog_n.y * id.z)) * S.worth.z, vec4f(6e4)));
}
