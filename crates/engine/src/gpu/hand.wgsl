// What the patches of a surface lose more to moving or warm air than to still air, handed over to their boxes.
struct Patch { at: vec3f, cell: u32, out: vec3f, body: u32, area: f32, run: u32, weight: f32, p: u32 }
@group(0) @binding(0) var<storage, read> patches: array<Patch>;
// Behind MOST other numbers, W/m².
@group(0) @binding(1) var<storage, read> more: array<f32>;
// The second number of every box: J/kg/s that the air brings.
@group(0) @binding(2) var<storage, read_write> began: array<vec2f>;
const MOST = 128u;
@compute @workgroup_size(64)
fn hand(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= arrayLength(&patches)) { return; }
  let p = patches[id.x];
  if (p.run == 0u) { return; }
  var sum = 0.0;
  for (var i = 0u; i < p.run; i++) { sum += more[MOST + id.x + i] * patches[id.x + i].area; }
  began[p.cell].y = -sum * p.weight;
}
