// The pressure that keeps a liquid from being squeezed. Blocks of 8 x 8 x 4 cubes are brought close to balance one by one
// in the card's fast memory, each against what surrounds it. Every other time the blocks lie half a block farther on, so
// that what was a border becomes a middle.
struct Pool { n: vec3u, count: u32 }
@group(0) @binding(0) var<uniform> P: Pool;
@group(0) @binding(1) var<storage, read> work: array<vec4f>;
@group(0) @binding(2) var<storage, read> from_: array<f32>;
@group(0) @binding(3) var<storage, read_write> to_: array<f32>;

const BLOCK = vec3i(8, 8, 4);
const WITH = vec3i(10, 10, 6);
const CUBES = 600u;
const ROUNDS = 5u;
const EAGER = 1.5;
var<workgroup> held: array<f32, 600>;
var<workgroup> wet: atomic<u32>;
var<workgroup> any_: u32;

fn at(q: vec3i) -> u32 { return u32(q.x) + P.n.x * (u32(q.y) + P.n.y * u32(q.z)); }
fn outside(q: vec3i) -> bool { return any(q < vec3i(0)) || any(q >= vec3i(P.n)); }
fn slot(q: vec3i) -> u32 { return u32(q.x + WITH.x * (q.y + WITH.y * q.z)); }

fn block(from_corner: vec3i, l: vec3i, i: u32) {
  let q = from_corner + l;
  let out = outside(q);
  var w = vec2f(0.0);
  var c = 0u;
  if (!out) { c = at(q); w = work[c].xy; }
  if (w.y > 0.0) { atomicOr(&wet, 1u); }
  workgroupBarrier();
  if (i == 0u) { any_ = atomicLoad(&wet); }
  if (workgroupUniformLoad(&any_) == 0u) {
    if (!out) { to_[c] = 0.0; }
    return;
  }
  for (var k = i; k < CUBES; k += 256u) {
    let h = vec3i(vec3u(k % 10u, (k / 10u) % 10u, k / 100u));
    let g = from_corner + h - 1;
    var p = 0.0;
    if (!outside(g)) { p = from_[at(g)]; }
    held[k] = p;
  }
  let s = slot(l + 1);
  let odd = u32(q.x + q.y + q.z) & 1u;
  for (var r = 0u; r < 2u * ROUNDS; r++) {
    workgroupBarrier();
    if (w.y > 0.0 && odd == (r & 1u)) {
      let sum = held[s - 1u] + held[s + 1u] + held[s - 10u] + held[s + 10u] + held[s - 100u] + held[s + 100u];
      held[s] += EAGER * ((sum + w.x) * w.y - held[s]);
    }
  }
  workgroupBarrier();
  if (!out) { to_[c] = held[s]; }
}
@compute @workgroup_size(8, 8, 4)
fn blocks(@builtin(workgroup_id) g: vec3u, @builtin(local_invocation_id) l: vec3u, @builtin(local_invocation_index) i: u32) {
  block(vec3i(g) * BLOCK, vec3i(l), i);
}
@compute @workgroup_size(8, 8, 4)
fn between(@builtin(workgroup_id) g: vec3u, @builtin(local_invocation_id) l: vec3u, @builtin(local_invocation_index) i: u32) {
  block(vec3i(g) * BLOCK - BLOCK / 2, vec3i(l), i);
}
