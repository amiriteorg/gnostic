// Heat on the graphics card: the scheme of heat.rs in single precision. What is stored is always a change since the
// start of the step, so that small changes are not rounded away against a large content.
struct Stage {
  mu: f32, nu: f32, f: f32, f0: f32,
  first: u32, count: u32, turn: u32, start: u32,
  stride: vec3u, law: u32,
  least: f32, most: f32, density: f32, pad: f32,
  drive: vec4f,
  // A spot of heat: its place from the grid's corner in cm and one over its size squared; W/m² in its middle.
  spot: vec4f,
  step: vec3f, shine: f32,
  // One over how much hotter than the room the flame is.
  fades: f32, p0: f32, p1: f32, p2: f32,
}
struct Cell {
  // Conduction to the neighbours: -x, +x, -y, +y, then -z, +z; per kg.
  side: vec4f,
  up: vec2f,
  // Bare surface per kg, and driven surface per kg; the second is negative for the second drive.
  bare: f32,
  driven: f32,
}
@group(0) @binding(0) var<uniform> S: Stage;
@group(0) @binding(1) var<storage, read_write> content: array<f32>;
@group(0) @binding(2) var<storage, read_write> change: array<vec2f>;
@group(0) @binding(3) var<storage, read_write> began: array<f32>;
@group(0) @binding(4) var<storage, read_write> state: array<vec2f>;
@group(0) @binding(5) var<storage, read> cells: array<Cell>;
@group(0) @binding(6) var<storage, read> law: array<f32>;

const CONTENTS = 16384u;
const STEPS = 2025u;
const COLD = 200.0;
const HOT = 4248.0;

fn even(at: u32, n: u32, x_: f32) -> f32 {
  let x = min(x_, f32(n - 1u));
  let i = min(u32(max(x, 0.0)), n - 2u);
  let a = law[at + i];
  return a + (law[at + i + 1u] - a) * (x - f32(i));
}
fn table(which: u32, kelvin: f32) -> f32 {
  return even(S.law + CONTENTS + which * STEPS, STEPS, (kelvin - COLD) * f32(STEPS - 1u) / (HOT - COLD));
}
fn last(c: u32) -> f32 { return select(change[c].y, change[c].x, S.turn == 0u); }

@compute @workgroup_size(64)
fn tell(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= S.count) { return; }
  let c = S.first + id.x;
  if (content[c] < -1e19) { state[c] = vec2f(0.0); return; }
  var j = content[c];
  if (S.start == 0u) { j += last(c); }
  let t = even(S.law, CONTENTS, (j - S.least) * f32(CONTENTS - 1u) / (S.most - S.least));
  state[c] = vec2f(t, table(0u, t));
}

@compute @workgroup_size(64)
fn flow(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= S.count) { return; }
  let c = S.first + id.x;
  if (content[c] < -1e19) { return; }
  let b = cells[c];
  let here = state[c];
  var rate = 0.0;
  if (b.side.x > 0.0) { rate += b.side.x * (state[c - S.stride.x].y - here.y); }
  if (b.side.y > 0.0) { rate += b.side.y * (state[c + S.stride.x].y - here.y); }
  if (b.side.z > 0.0) { rate += b.side.z * (state[c - S.stride.y].y - here.y); }
  if (b.side.w > 0.0) { rate += b.side.w * (state[c + S.stride.y].y - here.y); }
  if (b.up.x > 0.0) { rate += b.up.x * (state[c - S.stride.z].y - here.y); }
  if (b.up.y > 0.0) { rate += b.up.y * (state[c + S.stride.z].y - here.y); }
  if (b.bare > 0.0) {
    let way = 0.5 / (b.bare * S.density);
    let slope = (table(1u, here.x + 2.0) - table(1u, here.x - 2.0)) / (table(0u, here.x + 2.0) - table(0u, here.x - 2.0));
    rate -= b.bare * table(1u, here.x) / (1.0 + max(slope * way, 0.0));
  }
  rate += table(2u, here.x) / S.density;
  if (S.shine > 0.0 && b.bare > 0.0) {
    let p = vec3f(vec3u(id.x % S.stride.y, (id.x % S.stride.z) / S.stride.y, id.x / S.stride.z)) + 0.5;
    let d = p * S.step - S.spot.xyz;
    rate += b.bare * S.shine * exp(-dot(d, d) * S.spot.w) * clamp(1.0 - (here.x - 293.0) * S.fades, 0.0, 1.0);
  }
  if (b.driven > 0.0) { rate += b.driven * (S.drive.x - S.drive.y * here.y); }
  if (b.driven < 0.0) { rate -= b.driven * (S.drive.z - S.drive.w * here.y); }
  var next: f32;
  if (S.start == 1u) {
    began[c] = rate;
    next = S.f * rate;
    change[c] = vec2f(next, 0.0);
    return;
  }
  let was = change[c];
  if (S.turn == 0u) {
    change[c].y = S.mu * was.x + S.nu * was.y + S.f * rate + S.f0 * began[c];
  } else {
    change[c].x = S.mu * was.y + S.nu * was.x + S.f * rate + S.f0 * began[c];
  }
}

@compute @workgroup_size(64)
fn settle(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= S.count) { return; }
  let c = S.first + id.x;
  if (content[c] < -1e19) { return; }
  content[c] += last(c);
  change[c] = vec2f(0.0);
}
