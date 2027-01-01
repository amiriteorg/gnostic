// Between the heat of a body and its flow. The heat programs know boxes with a heat content and what each of them is open
// to; the flow knows a surface and carries heat along in heats of fusion. Before the flow the heat is handed to it, and
// afterwards everything is put back into boxes: which cubes are filled now, what they touch, and how much of them is bare.
struct Melt {
  n: vec3u,
  // Its first box among those of all bodies.
  first: u32,
  // Heat content where melting begins, and the heat of fusion, J/kg; kilograms; metres from cube to cube.
  start: f32, latent: f32, kilograms: f32, step: f32,
  // 1 if the lowest layer stands on the bench; where its part of the picture begins.
  base: u32, high: u32,
  // 1 while something solid lies on the ground and its weight presses out what melts under it.
  lies: u32, p1: u32,
  // From cubes to the boxes that the body had before it began to melt, and those boxes.
  x: vec4f, y: vec4f, z: vec4f,
  old_n: vec3u, old_first: u32,
}
struct Cell { side: vec4f, up: vec2f, bare: f32, driven: f32 }
@group(0) @binding(0) var<uniform> M: Melt;
@group(0) @binding(1) var<storage, read> phi: array<f32>;
@group(0) @binding(2) var<storage, read_write> speed: array<vec4f>;
@group(0) @binding(3) var<storage, read_write> content: array<f32>;
@group(0) @binding(4) var<storage, read_write> cells: array<Cell>;
// How far a place has ever been molten.
@group(0) @binding(5) var<storage, read_write> once: array<f32>;
@group(0) @binding(6) var<storage, read_write> note: array<atomic<u32>, 16>;
@group(0) @binding(7) var<storage, read> work: array<vec4f>;
// How full every old box was.
@group(0) @binding(8) var<storage, read> filled: array<f32>;
@group(0) @binding(9) var picture: texture_storage_3d<rgba16float, write>;

const NOTHING = -1e20;
const X = vec3i(1, 0, 0);
const Y = vec3i(0, 1, 0);
const Z = vec3i(0, 0, 1);
// Not a table that a loop goes through: one of NVIDIA's drivers for Vulkan (576.65) reads the wrong places of that.
fn axis(k: i32) -> vec3i { return vec3i(vec3(k) == vec3(0, 1, 2)); }
// Sums before and after the flow: heat in two parts, and boxes; cubes that stand on something; molten cubes. Then what
// follows: the heat that every molten place has to gain so that none is lost, and the cubes.
const AFTER = 4u;
const FOOT = 3u;
const MOLTEN = 7u;
const GAIN = 8u;
const CUBES = 9u;
const HEATED = 10u;
const PART = 11u;

fn at(q: vec3i) -> u32 { return u32(q.x) + M.n.x * (u32(q.y) + M.n.y * u32(q.z)); }
fn place(c: u32) -> vec3i { return vec3i(vec3u(c % M.n.x, (c / M.n.x) % M.n.y, c / (M.n.x * M.n.y))); }
fn within(q: vec3i) -> bool { return all(q >= vec3i(0)) && all(q < vec3i(M.n)); }
fn holds(q: vec3i) -> bool {
  if (!within(q)) { return false; }
  let c = at(q);
  return phi[c] < 0.0 && work[c].w <= 0.0;
}
const SHARES = 12u;
// Heat from -8 to 24 heats of fusion, in 24 digits of two, and shares in 14: both in two parts, with room for a million
// cubes.
fn add(to_: u32, heat: f32, share: f32) {
  let v = u32(clamp((heat + 8.0) / 32.0, 0.0, 1.0) * share * 16777215.0);
  atomicAdd(&note[to_], v >> 12u);
  atomicAdd(&note[to_ + 1u], v & 4095u);
  let s = u32(share * 16384.0);
  atomicAdd(&note[to_ + 2u], s >> 7u);
  atomicAdd(&note[SHARES + to_ / AFTER], s & 127u);
}
fn mean(from_: u32) -> f32 {
  let high = f32(atomicExchange(&note[from_], 0u)) * 4096.0;
  let low = f32(atomicExchange(&note[from_ + 1u], 0u));
  let shares = f32(atomicExchange(&note[from_ + 2u], 0u)) * 128.0;
  let all_ = (shares + f32(atomicExchange(&note[SHARES + from_ / AFTER], 0u))) / 16384.0;
  return (high + low) / 16777215.0 / max(all_, 1e-3);
}

// The heat of the body as it was.
@compute @workgroup_size(64)
fn weigh_old(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= M.old_n.x * M.old_n.y * M.old_n.z) { return; }
  let j = content[M.old_first + id.x];
  if (j < -1e19) { return; }
  add(0u, (j - M.start) / M.latent, min(filled[id.x], 2.0));
}
// Into the cubes, from the closest old boxes.
@compute @workgroup_size(4, 4, 4)
fn pour(@builtin(global_invocation_id) id: vec3u) {
  let q = vec3i(id);
  if (!within(q)) { return; }
  let c = at(q);
  once[c] = 0.0;
  var heat = 1.0;
  if (phi[c] < 0.5) {
    let p = vec4f(vec3f(q) + 0.5, 1.0);
    let g = vec3f(dot(M.x, p), dot(M.y, p), dot(M.z, p)) - 0.5;
    var sum = vec2f(0.0);
    let near = vec3i(round(g));
    for (var i = 0; i < 27; i++) {
      let o = clamp(near + vec3i(i % 3, (i / 3) % 3, i / 9) - 1, vec3i(0), vec3i(M.old_n) - 1);
      let j = content[M.old_first + u32(o.x) + M.old_n.x * (u32(o.y) + M.old_n.y * u32(o.z))];
      if (j < -1e19) { continue; }
      let w = max(1.0 - abs(vec3f(o) - g), vec3f(0.0));
      let far = vec3f(o) - g;
      sum += (w.x * w.y * w.z + 1e-5 / (0.1 + dot(far, far))) * vec2f((j - M.start) / M.latent, 1.0);
    }
    if (sum.y > 0.0) { heat = sum.x / sum.y; }
  }
  speed[c].w = heat;
}
fn warmth(q: vec3i) -> f32 { return (content[M.first + at(q)] - M.start) / M.latent; }
fn passes(heat: f32, up: vec3i) -> f32 {
  if (!within(up) || content[M.first + at(up)] < -1e19) { return 0.0; }
  return min(max(heat - 1.0, 0.0), max(1.0 - warmth(up), 0.0));
}
@compute @workgroup_size(4, 4, 4)
fn weigh(@builtin(global_invocation_id) id: vec3u) {
  let q = vec3i(id);
  if (!within(q)) { return; }
  let c = at(q);
  let j = content[M.first + c];
  if (j < -1e19) { return; }
  var heat = (j - M.start) / M.latent;
  add(0u, heat, 1.0);
  // Under it no whole layer of cubes stays molten: what comes in more than that takes goes on to the solid above.
  if (M.lies == 1u) {
    if (walled(q - Z)) {
      heat -= passes(heat, q + Z);
    } else if (within(q - Z) && walled(q - 2 * Z) && holds(q - Z)) {
      heat += min(max(warmth(q - Z) - 1.0, 0.0), max(1.0 - heat, 0.0));
    }
  }
  speed[c].w = heat;
}
@compute @workgroup_size(4, 4, 4)
fn tally(@builtin(global_invocation_id) id: vec3u) {
  let q = vec3i(id);
  if (!holds(q)) { return; }
  let heat = speed[at(q)].w;
  add(AFTER, heat, 1.0);
  if (heat >= 0.5) { atomicAdd(&note[MOLTEN], 1u); }
  if (walled(q - Z)) { atomicAdd(&note[FOOT], 1u); }
}
@compute @workgroup_size(1)
fn even_out() {
  let cubes = atomicLoad(&note[AFTER + 2u]) / 128u;
  let was = mean(0u);
  let is_ = mean(AFTER);
  // Only what flows can have lost some on its way.
  let molten = atomicExchange(&note[MOLTEN], 0u);
  let part = select(f32(cubes) / f32(max(molten, 1u)), 1.0, molten < 8u);
  atomicStore(&note[GAIN], bitcast<u32>((was - is_) * 32.0 * part));
  atomicStore(&note[PART], select(1u, 0u, molten < 8u));
  atomicStore(&note[CUBES], cubes);
  atomicStore(&note[HEATED], atomicExchange(&note[FOOT], 0u));
}
fn walled(q: vec3i) -> bool {
  if (q.z < 0) { return (M.base & 1u) != 0u; }
  return within(q) && work[at(q)].w > 0.0;
}
fn deep(q: vec3i) -> f32 { return work[at(clamp(q, vec3i(0), vec3i(M.n) - 1))].w; }
@compute @workgroup_size(4, 4, 4)
fn put_back(@builtin(global_invocation_id) id: vec3u) {
  let q = vec3i(id);
  if (!within(q)) { return; }
  let c = at(q);
  let i = M.first + c;
  var heat = speed[c].w;
  if (holds(q)) {
    if (heat >= 0.5 || atomicLoad(&note[PART]) == 0u) { heat += bitcast<f32>(atomicLoad(&note[GAIN])); }
    speed[c].w = heat;
    content[i] = M.start + M.latent * heat;
    let kg = M.kilograms / f32(max(atomicLoad(&note[CUBES]), 1u));
    var open: array<vec2f, 3>;
    var faces = select(0.0, 1.0, phi[c] > -1.0);
    // The steps by which the cubes follow a wall that runs aslant have more surface than the wall.
    var steep = vec3f(0.0);
    for (var k = 0; k < 3; k++) { steep += (deep(q + axis(k)) - deep(q - axis(k))) * vec3f(axis(k)); }
    let part = select(abs(steep) / max(length(steep), 1e-6), vec3f(1.0), length(steep) < 0.2);
    for (var k = 0; k < 3; k++) {
      let low = q - axis(k);
      let high = q + axis(k);
      open[k] = vec2f(select(0.0, 1.0, holds(low)), select(0.0, 1.0, holds(high)));
      faces += select(0.0, select(part[k], 1.0, low.z < 0), walled(low)) + select(0.0, part[k], walled(high));
    }
    // Through one face over the way between two middles, for each kilogram.
    let g = M.step / kg;
    var b: Cell;
    b.side = vec4f(open[0], open[1]) * g;
    b.up = open[2] * g;
    b.bare = faces * M.step * M.step / kg;
    // Heat from below comes in wherever it stands.
    b.driven = select(0.0, 1.0 / (kg * f32(max(atomicLoad(&note[HEATED]), 1u))), walled(q - Z));
    cells[i] = b;
    once[c] = max(once[c], clamp(heat, 0.0, 1.0));
  } else {
    content[i] = NOTHING;
    cells[i] = Cell(vec4f(0.0), vec2f(0.0), 0.0, 0.0);
  }
  // Into a wall it goes on out of sight, but not so far that it would show on the other side. Before the wall it comes to
  // that evenly: deep water right next to it would push the place where it ends out of a thin glass.
  let shown = max(phi[c], work[c].w - 0.6);
  textureStore(picture, q + vec3i(0, 0, i32(M.high)), vec4f(shown, clamp(heat, 0.0, 1.0), once[c], 0.0));
}
