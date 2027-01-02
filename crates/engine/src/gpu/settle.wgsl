// What the photons of a picture left in the cells, added to what earlier ones did, and made into pictures for the eye.
@group(0) @binding(0) var<uniform> S: Sun;
@group(0) @binding(1) var<storage, read_write> cells: array<atomic<u32>>;
@group(0) @binding(2) var<storage, read_write> sums: array<vec4f>;
// Means of 8 x 8 cells, of the faint ones only; the last number holds that of the gloss and how many they were.
@group(0) @binding(3) var<storage, read_write> faint: array<vec4f>;
@group(0) @binding(4) var picture: texture_storage_3d<rgba16float, write>;

// Which piece of the bench this is for: the fine one or the wide one. Where its cells begin, and how many lie along a side.
override WIDE = false;
fn piece() -> vec2u { return select(vec2u(0u, u32(S.plate.w)), vec2u(u32(S.plate.w * S.plate.w), u32(S.wide.w)), WIDE); }
// Most cells got nothing since the last time, and looking is cheaper than taking.
fn take(at: u32) -> f32 {
  if (atomicLoad(&cells[at]) == 0u) { return 0.0; }
  return f32(atomicExchange(&cells[at], 0u));
}
fn add_up(at: u32) -> vec4f {
  let new_ = vec4f(take(4u * at), take(4u * at + 1u), take(4u * at + 2u), take(4u * at + 3u));
  let was = sums[at];
  let sum = was * S.keep + new_;
  if (any(sum != was)) { sums[at] = sum; }
  return sum;
}
@compute @workgroup_size(8, 8)
fn gather(@builtin(global_invocation_id) id: vec3u) {
  let n = piece();
  if (any(id.xy >= n.yy)) { return; }
  _ = add_up(n.x + id.x + n.y * id.y);
}
// Light that so few photons brought that one sees each of them: about how many, for a cell and the eight around it.
const FEW = 50.0;
// 8 x 8 cells and those next to them, 10 both ways. Every cell is asked for by nine, and this way read only once.
var<workgroup> tile: array<vec4f, 100>;
fn read(group: vec2u, me: u32) {
  let at = piece().x;
  let n = piece().y;
  for (var i = me; i < 100u; i += 64u) {
    let c = clamp(vec2i(8u * group + vec2u(i % 10u, i / 10u)) - 1, vec2i(0), vec2i(i32(n) - 1));
    tile[i] = sums[at + u32(c.x) + n * u32(c.y)];
  }
}
fn around(me: u32) -> f32 {
  let at = (me & 7u) + 10u * (me >> 3u);
  var sum = vec3f(0.0);
  for (var y = 0u; y < 30u; y += 10u) { sum += tile[at + y].xyz + tile[at + y + 1u].xyz + tile[at + y + 2u].xyz; }
  return dot(sum, vec3f(1.0 / 1024.0));
}
fn own(me: u32) -> vec4f { return tile[(me & 7u) + 10u * (me >> 3u) + 11u]; }
// Where it is faint, neighbours that are as faint say together how bright it is. What is bright does not count, so that no
// light runs into a shadow.
var<workgroup> part: array<vec4f, 64>;
var<workgroup> one: array<f32, 64>;
@compute @workgroup_size(8, 8)
fn blocks(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) me: u32) {
  read(group.xy, me);
  workgroupBarrier();
  one[me] = select(0.0, 1.0, around(me) < FEW);
  part[me] = own(me) * one[me];
  workgroupBarrier();
  if (me == 0u) {
    var sum = vec4f(0.0);
    var n = 0.0;
    for (var i = 0u; i < 64u; i++) { sum += part[i]; n += one[i]; }
    sum /= max(n, 1.0);
    let both = pack2x16float(vec2f(min(sum.w / 1024.0, 6e4), n));
    faint[piece().x / 64u + group.x + piece().y / 8u * group.y] = vec4f(sum.xyz, bitcast<f32>(both));
  }
}
@compute @workgroup_size(8, 8)
fn bench(@builtin(global_invocation_id) id: vec3u, @builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) me: u32) {
  let at = piece().x;
  let n = piece().y;
  read(group.xy, me);
  workgroupBarrier();
  var light = own(me);
  let few = around(me);
  if (few < FEW) {
    let m = i32(n / 8u);
    let g = (vec2f(id.xy) + 0.5) / 8.0 - 0.5;
    let c = floor(g);
    let f = g - c;
    var sum = vec4f(0.0);
    var all_ = 0.0;
    for (var i = 0; i < 4; i++) {
      let o = vec2i(i & 1, i >> 1);
      let q = clamp(vec2i(c) + o, vec2i(0), vec2i(m - 1));
      let k = select(1.0 - f, f, o == vec2i(1));
      let v = faint[at / 64u + u32(q.x + m * q.y)];
      let both = unpack2x16float(bitcast<u32>(v.w));
      sum += vec4f(v.xyz, 1024.0 * both.x) * k.x * k.y * both.y;
      all_ += k.x * k.y * both.y;
    }
    let some = few / FEW;
    light = mix(sum / max(all_, 1e-9), light, some * some);
  }
  textureStore(picture, vec3u(id.xy, 0u), min(light * select(S.worth.x, S.worth.y, WIDE), vec4f(6e4)));
}
@compute @workgroup_size(4, 4, 4)
fn fog(@builtin(global_invocation_id) id: vec3u) {
  textureStore(picture, id, min(add_up(u32(S.plate.w * S.plate.w + S.wide.w * S.wide.w) + id.x + S.fog_n.x * (id.y + S.fog_n.y * id.z)) * S.worth.z, vec4f(6e4)));
}
