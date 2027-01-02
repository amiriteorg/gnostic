// Hands over what bask.wgsl has counted: to every box of heat what the sun brings it for each kilogram, and to the processor
// the watts for every body.
struct Store {
  // Boxes, photons' share of the last pictures that still counts, and watts for one count.
  boxes: u32, keep: f32, worth: f32, p0: u32,
}
struct Cell { side: vec4f, up: vec2f, bare: f32, driven: f32 }
@group(0) @binding(0) var<uniform> B: Store;
@group(0) @binding(1) var<storage, read_write> counts: array<atomic<u32>>;
@group(0) @binding(2) var<storage, read_write> sums: array<f32>;
// One over the kilograms of a box. For a melt, whose cubes the card fills by itself, one over the metres from cube to cube,
// and less than none.
@group(0) @binding(3) var<storage, read> light: array<f32>;
@group(0) @binding(4) var<storage, read> cells: array<Cell>;
// The third number of every box: J/kg/s from the sun.
@group(0) @binding(5) var<storage, read_write> began: array<vec4f>;
@group(0) @binding(6) var<storage, read_write> watts: array<f32>;

// As in bask.wgsl.
const SUMS = 32u;

@compute @workgroup_size(64)
fn store(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= B.boxes + SUMS) { return; }
  let sum = sums[id.x] * B.keep + f32(atomicExchange(&counts[id.x], 0u));
  sums[id.x] = sum;
  if (id.x < SUMS) {
    watts[id.x] = sum * B.worth;
    return;
  }
  let c = id.x - SUMS;
  var each = light[c];
  if (each < 0.0) {
    // From one cube to a full one next to it: metres for each kilogram.
    let a = max(cells[c].side.xy, cells[c].side.zw);
    each *= -max(max(a.x, a.y), max(cells[c].up.x, cells[c].up.y));
  }
  began[c].z = sum * B.worth * each;
}
