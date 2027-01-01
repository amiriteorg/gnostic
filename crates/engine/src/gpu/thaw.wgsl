// Heat that changes its box at once, as when something has lost a piece of its surface or that piece mixes with what is
// around it. Everything is read before anything is written.
struct Row { to_: u32, first: u32, count: u32, more: f32 }
struct Part { from_: u32, share: f32 }
@group(0) @binding(0) var<storage, read> rows: array<Row>;
@group(0) @binding(1) var<storage, read> parts: array<Part>;
@group(0) @binding(2) var<storage, read_write> content: array<f32>;
@group(0) @binding(3) var<storage, read_write> fresh: array<f32>;

const NOTHING = -1e20;

@compute @workgroup_size(64)
fn gather(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= arrayLength(&rows)) { return; }
  let r = rows[id.x];
  var sum = r.more;
  for (var i = r.first; i < r.first + r.count; i++) {
    let j = content[parts[i].from_];
    // What flows has left this box by now.
    if (j < -1e19) { sum = NOTHING; break; }
    sum += parts[i].share * j;
  }
  fresh[id.x] = sum;
}
@compute @workgroup_size(64)
fn hand_on(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= arrayLength(&rows)) { return; }
  content[rows[id.x].to_] = fresh[id.x];
}
