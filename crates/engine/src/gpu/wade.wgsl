// Things that move about in a melt. Before every step of the flow each cube hears how deep it lies in one of them now, and
// each cube inside one how fast that goes there: to the flow it is a wall that moves. A cube that comes out again goes on
// as fast as what left it.
struct Pool { n: vec3u, count: u32 }
struct Step { index: u32, p0: u32, p1: u32, p2: u32 }
// In cubes and in the body's own directions: factors of xx, yy, zz, then of xy, xz, yz, then of x, y, z, and what is added.
// A cone has a tip, and opens one way. Kind 2 ends a piece that is missing, 4 is a cone.
struct Side { a: vec3f, c: f32, m: vec3f, kind: u32, b: vec3f, p0: f32, tip: vec3f, p1: f32, way: vec3f, p2: f32 }
@group(0) @binding(0) var<uniform> P: Pool;
@group(0) @binding(1) var<uniform> S: Step;
// How deep every cube lies in what stays where it is.
@group(0) @binding(2) var<storage, read> still: array<f32>;
@group(0) @binding(3) var<storage, read> sides: array<Side>;
// For every step: by how much one step is longer than the last and how many bodies there are; then six for each of those:
// its axes and where it is, its speed with its first side, how fast it turns with how far it reaches, and how many of its
// sides hold it in, how many there are, and by how much it has to be thicker so that no melt gets through.
@group(0) @binding(4) var<storage, read> path: array<vec4f>;
@group(0) @binding(5) var<storage, read_write> speed: array<vec4f>;
@group(0) @binding(6) var<storage, read_write> work: array<vec4f>;
@group(0) @binding(7) var<storage, read_write> press: array<f32>;
@group(0) @binding(8) var<storage, read_write> note: array<atomic<u32>>;

// Said of a cube that something has just left.
const BARED = 1e30;

fn far(i: u32, p: vec3f) -> f32 {
  let s = sides[i];
  let v = dot(s.a * p, p) + s.m.x * p.x * p.y + s.m.y * p.x * p.z + s.m.z * p.y * p.z + dot(s.b, p) + s.c;
  let g = 2.0 * s.a * p + vec3f(s.m.x * p.y + s.m.y * p.z, s.m.x * p.x + s.m.z * p.z, s.m.y * p.x + s.m.z * p.y) + s.b;
  let d = v / max(length(g), 0.3);
  let from_ = p - s.tip;
  return select(d, max(d, length(from_)), (s.kind & 4u) != 0u && dot(from_, s.way) < 0.0);
}
// Cubes to its surface, less than zero inside, and 1 if it is round there: not at an edge, where two sides are as near.
fn away(first: u32, keep: u32, all_: u32, p: vec3f) -> vec2f {
  var most = -1e9;
  var next = -1e9;
  var bent = 0.0;
  for (var i = 0u; i < keep; i++) {
    let d = far(first + i, p);
    if (d > most) {
      next = most;
      most = d;
      bent = select(0.0, 1.0, any(sides[first + i].a != vec3f(0.0)));
    } else { next = max(next, d); }
  }
  if (most - next < 2.0) { bent = 0.0; }
  var gone = -1e9;
  for (var i = keep; i < all_; i++) {
    gone = max(gone, far(first + i, p));
    if ((sides[first + i].kind & 2u) != 0u) { if (-gone > most) { most = -gone; bent = 0.0; } gone = -1e9; }
  }
  return vec2f(most, bent);
}
// Numbers in `note` that count in cubes per step.
fn longer(i: u32, by: f32) { atomicStore(&note[i], bitcast<u32>(bitcast<f32>(atomicLoad(&note[i])) * by)); }
@compute @workgroup_size(4, 4, 4)
fn wade(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= P.n)) { return; }
  let c = id.x + P.n.x * (id.y + P.n.y * id.z);
  let bodies = u32(path[0].y);
  let from_ = S.index * (1u + 6u * bodies);
  let scale = path[from_].x;
  var v = speed[c];
  if (scale != 1.0) {
    v = vec4f(v.xyz * scale, v.w);
    press[c] *= scale * scale;
    let inner = P.count + 3u * c;
    for (var k = 0u; k < 3u; k++) { press[inner + k] *= scale; }
    if (c == 0u) {
      for (var k = 0u; k < 3u; k++) {
        longer(21u + k, scale);
        longer(32u + k, scale);
        longer(38u + k, scale * scale);
        longer(41u + k, scale * scale);
      }
      longer(46u, scale);
    }
  }
  var deep = still[c];
  var ride = vec3f(0.0);
  var bent = 0.0;
  for (var b = 0u; b < bodies; b++) {
    let i = from_ + 1u + 6u * b;
    let x = path[i];
    let y = path[i + 1u];
    let z = path[i + 2u];
    let goes = path[i + 3u];
    let turns = path[i + 4u];
    let form = path[i + 5u];
    let d = vec3f(id) + 0.5 - vec3f(x.w, y.w, z.w);
    if (dot(d, d) > (turns.w + 5.0) * (turns.w + 5.0)) { continue; }
    let there = away(u32(goes.w), u32(form.x), u32(form.y), vec3f(dot(x.xyz, d), dot(y.xyz, d), dot(z.xyz, d)));
    let far_ = there.x - form.z;
    if (-far_ > deep) {
      deep = -far_;
      bent = there.y;
      // Along an axis a turning body goes as fast everywhere on that axis: so this holds for the middles of the lower faces.
      ride = goes.xyz + cross(turns.xyz, d);
    }
  }
  if (deep > 0.0) { v = vec4f(clamp(ride, vec3f(-0.7), vec3f(0.7)), v.w); }
  speed[c] = v;
  // This is only for the passes that come next.
  if (work[c].w > 0.0 && deep <= 0.0) { work[c].x = BARED; }
  if (deep > 0.0) { work[c].z = bent; }
  work[c].w = deep;
}
