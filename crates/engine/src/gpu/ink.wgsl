// Ink in a liquid, in milligrams per litre, on cubes finer than those of the flow. What flows takes it along and nothing
// else spreads it but the cubes themselves. It makes the liquid a little heavier, and it may come off something that melts.
struct Ink {
  // Cubes of the flow, and how many finer ones lie side by side in one of them.
  n: vec3u, fine: u32,
  // Where its part of the picture begins, and how many drops are put in.
  high: u32, drops: u32,
  // How many of its cubes something passes in one step here that passes one of the flow's in one step of that; and the speed
  // that one mg/L gives a cube downwards.
  long: f32, falls: f32,
  // Half the size of what gives ink off, in cubes of the flow, and how much it gives: mg/L in so many cubes of the ink.
  half: vec3f, gives: f32,
  // From cubes of the flow to its own directions.
  x: vec4f, y: vec4f, z: vec4f,
  // Middle and radius of each drop in cubes of the ink, and what is in them; below zero, what comes to what is there.
  drop: array<vec4f, 4>,
  dose: vec4f,
}
@group(0) @binding(0) var<uniform> I: Ink;
@group(0) @binding(1) var<storage, read> phi: array<f32>;
@group(0) @binding(2) var<storage, read_write> speed: array<vec4f>;
@group(0) @binding(3) var<storage, read> work: array<vec4f>;
@group(0) @binding(4) var<storage, read> was: array<f32>;
@group(0) @binding(5) var<storage, read_write> dye: array<f32>;
// Sums of all ink in two parts, now and after the last step; cubes at which some comes in; by how much there has to be more;
// how many cubes of liquid each drop covers, and what part of it one of them gets.
@group(0) @binding(6) var<storage, read_write> note: array<atomic<u32>, 16>;
@group(0) @binding(7) var picture: texture_storage_3d<rgba16float, write>;
const NOW = 0u;
const LAST = 2u;
const FROM = 4u;
const GAIN = 5u;
const EACH = 6u;
const COVERS = 8u;
const SHARE = 12u;

fn axis(k: i32) -> vec3i { return vec3i(vec3(k) == vec3(0, 1, 2)); }
fn at(q: vec3i) -> u32 { return u32(q.x) + I.n.x * (u32(q.y) + I.n.y * u32(q.z)); }
fn all_fine() -> vec3u { return I.n * I.fine; }
fn spot(f: vec3i) -> u32 { let m = all_fine(); return u32(f.x) + m.x * (u32(f.y) + m.y * u32(f.z)); }
fn within(q: vec3i) -> bool { return all(q >= vec3i(0)) && all(q < vec3i(I.n)); }
fn wet(q: vec3i) -> bool {
  if (!within(q)) { return false; }
  let c = at(q);
  return phi[c] < 0.0 && work[c].w <= 0.0;
}
// Cubes of the flow that a cube of the ink lies in. Below zero it rounds down.
fn home(f: vec3i) -> vec3i { return (f + i32(I.fine)) / i32(I.fine) - 1; }

// What is inked weighs more.
@compute @workgroup_size(4, 4, 4)
fn sink(@builtin(global_invocation_id) id: vec3u) {
  let q = vec3i(id);
  if (!within(q) || !wet(q) || !wet(q - axis(2))) { return; }
  let r = i32(I.fine);
  var sum = 0.0;
  for (var i = 0; i < r * r * r; i++) {
    let o = vec3i(i % r, (i / r) % r, i / (r * r));
    sum += was[spot(q * r + o)] + was[spot((q - axis(2)) * r + o)];
  }
  speed[at(q)].z -= I.falls * sum / f32(2 * r * r * r);
}
// How fast the liquid passes the lower face of a cube of the flow along this axis.
fn face(q: vec3i, a: i32) -> f32 {
  if (!wet(q) || !wet(q - axis(a))) { return 0.0; }
  return dot(speed[at(q)].xyz, vec3f(axis(a)));
}
// The same for a cube of the ink, between the faces around it: in cubes of the ink per step.
fn passes(f: vec3i, a: i32) -> f32 {
  let q = home(f);
  let e = f - q * i32(I.fine);
  let way = axis(a);
  let first = dot(e, way) == 0;
  if (first && (!wet(q) || !wet(q - way))) { return 0.0; }
  if (I.fine == 1u) { return I.long * face(q, a); }
  let side = axis((a + 1) % 3);
  let up = axis((a + 2) % 3);
  let to_side = side * (2 * dot(e, side) - 1);
  let to_up = up * (2 * dot(e, up) - 1);
  var sum = 0.0;
  for (var i = 0; i < 4; i++) {
    let o = q + to_side * (i & 1) + to_up * (i >> 1);
    let w = select(0.75, 0.25, (i & 1) == 1) * select(0.75, 0.25, (i >> 1) == 1);
    if (first) { sum += w * face(o, a); } else { sum += 0.5 * w * (face(o, a) + face(o + way, a)); }
  }
  return clamp(I.long * sum, -0.45, 0.45);
}
fn holds(f: vec3i, own: f32) -> f32 {
  if (!wet(home(f))) { return own; }
  return was[spot(f)];
}
// As in `drift.wgsl`: what passes a face, with no new highs and lows.
fn through(b2: f32, b: f32, f: f32, f2: f32, s: f32) -> f32 {
  let up = select(f, b, s >= 0.0);
  let down = select(b, f, s >= 0.0);
  let step = down - up;
  if (abs(step) < 1e-7) { return up; }
  let r = (up - select(f2, b2, s >= 0.0)) / step;
  let k = max(0.0, min(2.0 * r, min((1.0 + 2.0 * r) / 3.0, 2.0)));
  return up + 0.5 * k * (1.0 - abs(s)) * step;
}
@compute @workgroup_size(4, 4, 4)
fn carry(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= all_fine())) { return; }
  let f = vec3i(id);
  let c = spot(f);
  let own = was[c];
  if (!wet(home(f))) {
    // Past a border it goes on as before it: there the picture looks for the values in between, and the liquid may come.
    var near = vec2f(0.0);
    for (var a = 0; a < 3; a++) {
      if (wet(home(f - axis(a)))) { near += vec2f(was[spot(f - axis(a))], 1.0); }
      if (wet(home(f + axis(a)))) { near += vec2f(was[spot(f + axis(a))], 1.0); }
    }
    dye[c] = near.x / max(near.y, 1.0);
    return;
  }
  var sum = own;
  var low = own;
  var high = own;
  for (var a = 0; a < 3; a++) {
    let way = axis(a);
    let b1 = holds(f - way, own);
    let f1 = holds(f + way, own);
    let b2 = holds(f - 2 * way, b1);
    let f2 = holds(f + 2 * way, f1);
    let comes = passes(f, a);
    let leaves = passes(f + way, a);
    sum += comes * (through(b2, b1, own, f1, comes) - own) - leaves * (through(b1, own, f1, f2, leaves) - own);
    if (comes > 0.0) { low = min(low, b1); high = max(high, b1); }
    if (leaves < 0.0) { low = min(low, f1); high = max(high, f1); }
  }
  dye[c] = clamp(sum, low, high);
}
fn add(to_: u32, v: f32) {
  let k = u32(clamp(v, 0.0, 2e5) * 2048.0);
  atomicAdd(&note[to_], k >> 11u);
  atomicAdd(&note[to_ + 1u], k & 2047u);
}
fn sum_of(i: u32) -> f32 {
  return f32(atomicExchange(&note[i], 0u)) + f32(atomicExchange(&note[i + 1u], 0u)) / 2048.0;
}
// Whether ink comes in here: beside what gives it off.
fn gets(f: vec3i, q: vec3i) -> bool {
  if (I.gives <= 0.0) { return false; }
  let p = vec4f((vec3f(f) + 0.5) / f32(I.fine), 1.0);
  if (any(abs(vec3f(dot(I.x, p), dot(I.y, p), dot(I.z, p))) > I.half + 2.0)) { return false; }
  for (var a = 0; a < 3; a++) {
    let low = home(f - axis(a));
    let high = home(f + axis(a));
    if ((within(low) && work[at(low)].w > 0.0) || (within(high) && work[at(high)].w > 0.0)) { return true; }
  }
  return false;
}
// How much of a cube a drop covers.
fn covers(drop: vec4f, f: vec3i) -> f32 { return clamp(drop.w + 0.5 - length(vec3f(f) + 0.5 - drop.xyz), 0.0, 1.0); }
@compute @workgroup_size(4, 4, 4)
fn weigh(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= all_fine())) { return; }
  let f = vec3i(id);
  let q = home(f);
  if (!wet(q)) { return; }
  add(NOW, dye[spot(f)]);
  if (gets(f, q)) { atomicAdd(&note[FROM], 1u); }
  for (var i = 0u; i < I.drops; i++) {
    let part = covers(I.drop[i], f);
    if (part > 0.0) { atomicAdd(&note[COVERS + i], u32(round(256.0 * part))); }
  }
}
// Cubes that the liquid leaves or fills take some with them: what there is stays as much as it was.
@compute @workgroup_size(1)
fn even() {
  let now = sum_of(NOW);
  let last = sum_of(LAST);
  let from_ = atomicExchange(&note[FROM], 0u);
  atomicStore(&note[GAIN], bitcast<u32>(select(1.0, clamp(last / max(now, 1e-9), 0.5, 2.0), now > 1e-3 && last > 1e-3)));
  atomicStore(&note[EACH], bitcast<u32>(I.gives / f32(max(from_, 1u))));
  // A drop that is added is as much as it says, however much of it lies outside the liquid.
  for (var i = 0u; i < 4u; i++) {
    let all = f32(atomicExchange(&note[COVERS + i], 0u)) / 256.0;
    atomicStore(&note[SHARE + i], bitcast<u32>(1.0 / max(all, 0.01)));
  }
}
@compute @workgroup_size(4, 4, 4)
fn put(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= all_fine())) { return; }
  let f = vec3i(id);
  let c = spot(f);
  let q = home(f);
  var own = dye[c];
  if (wet(q)) {
    own *= bitcast<f32>(atomicLoad(&note[GAIN]));
    if (gets(f, q)) { own += bitcast<f32>(atomicLoad(&note[EACH])); }
    for (var i = 0u; i < I.drops; i++) {
      let part = covers(I.drop[i], f);
      let each = bitcast<f32>(atomicLoad(&note[SHARE + i]));
      own = select(mix(own, I.dose[i], part), own - part * each * I.dose[i], I.dose[i] < 0.0);
    }
    dye[c] = own;
    add(LAST, own);
  }
  textureStore(picture, f + vec3i(0, 0, i32(I.high)), vec4f(own, 0.0, 0.0, 0.0));
}
