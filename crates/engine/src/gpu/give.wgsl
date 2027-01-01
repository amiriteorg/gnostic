// The heat that surfaces and the air give each other.
// A body alone in a quiet room loses what the law of its form says, by how much warmer it is than the room. Warm air that
// comes from something else changes that twice: the surface loses less, or gains, as if the room were as warm as the air that
// comes to it; and where that air streams by, more goes over. What the body itself has warmed does not count: its law knows of
// that. So the air says whose warmth it carries, and what the others have brought to a surface is as warm as the surface would
// get if it gave off no heat (the adiabatic temperature; Moffat 1998).
struct Give {
  // Centimetres.
  lo: vec3f, h: f32,
  grid: vec3u, bodies: u32,
  patches: u32, room: f32,
  // How much wider one watt makes the air in one cube, per second; seconds in a step of the air.
  each: f32, dt: f32,
  // Seconds that bodies go on with what they are told here; m/s² of gravity; m²/s² of the draught that every room has.
  span: f32, falls: f32, sways: f32, bare: u32,
}
struct Patch { at: vec3f, cell: u32, out: vec3f, body: u32, area: f32, run: u32, weight: f32, p: u32 }
struct Move {
  // As in air.wgsl: metres, seconds. Behind the middle: how many of its sides one cube may touch.
  mid: vec4f, speed: vec4f, turn: vec4f,
  // Its own directions, and how wide it counts in the laws for air that streams by, with the two numbers of its form there.
  x: vec4f, y: vec4f, z: vec4f,
  // Its place, cm, and which part of the warmth in the air is its own.
  at: vec4f,
  // An egg around it, in metres: where its middle is, half its size, and how much faster the air is far away than there.
  core: vec4f, half_: vec4f,
}
@group(0) @binding(0) var<uniform> V: Give;
@group(0) @binding(1) var<uniform> moves: array<Move, 25>;
@group(0) @binding(2) var<storage, read> state: array<vec4f>;
@group(0) @binding(3) var<storage, read> patches: array<Patch>;
// W/m² that go off into still air, for every body at even steps of its temperature, those of the bench last: first as much as
// makes the air as light as warmth and vapour do together, then warmth alone.
@group(0) @binding(4) var<storage, read> warms: array<f32>;
@group(0) @binding(5) var<storage, read> open: array<vec4f>;
@group(0) @binding(6) var<storage, read_write> heats: array<atomic<i32>>;
@group(0) @binding(7) var<storage, read> was: array<vec4f>;
// How the air comes to every body, m/s in the directions of the room and how fast that is. Then for every patch what it loses
// more than in still air, W/m².
@group(0) @binding(8) var<storage, read_write> more: array<f32>;
@group(0) @binding(9) var now: texture_3d<f32>;
@group(0) @binding(10) var soft: sampler;

const STEPS = 2025u;
const COLD = 200.0;
const HOT = 4248.0;
const MOST = 128u;
const PROBES = 96u;
fn at(q: vec3u) -> u32 { let m = V.grid + 1u; return q.x + m.x * (q.y + m.y * q.z); }
fn cell(q: vec3u) -> u32 { return q.x + V.grid.x * (q.y + V.grid.y * q.z); }
// How many sides of a cube are shut, 6 where no air can get in.
fn shut(q: vec3u) -> f32 {
  let o = open[at(q)].xyz;
  return 6.0 - (o.x + o.y + o.z + open[at(q + vec3u(1u, 0u, 0u))].x + open[at(q + vec3u(0u, 1u, 0u))].y + open[at(q + vec3u(0u, 0u, 1u))].z);
}
// Where the numbers of the air have run away no body may hear of it.
fn sound(v: f32) -> f32 { return select(v, 0.0, (bitcast<u32>(v) & 0x7f800000u) == 0x7f800000u); }
// Speed at a place, counted in cubes from the corner. Outside, the air of the room.
fn speed(p: vec3f) -> vec3f {
  if (any(p < vec3f(0.0)) || any(p > vec3f(V.grid))) { return vec3f(0.0); }
  let size = vec3f(V.grid + 1u);
  return vec3f(
    textureSampleLevel(now, soft, (p + vec3f(0.5, 0.0, 0.0)) / size, 0.0).x,
    textureSampleLevel(now, soft, (p + vec3f(0.0, 0.5, 0.0)) / size, 0.0).y,
    textureSampleLevel(now, soft, (p + vec3f(0.0, 0.0, 0.5)) / size, 0.0).z);
}
// How fast air comes to a body, as it sees it: what goes in through an egg around it, and the more so the faster it is, for a
// thin stream spreads over all of the body and hardly gets slower. What its own warmth draws in from all sides cancels out.
@compute @workgroup_size(1)
fn feel(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= V.bodies) { return; }
  let m = moves[id.x];
  var sum = vec3f(0.0);
  var all_ = 1e-9;
  var square = 0.0;
  for (var k = 0u; k < PROBES; k++) {
    let z = 1.0 - (2.0 * f32(k) + 1.0) / f32(PROBES);
    let r = sqrt(1.0 - z * z);
    let a = 2.39996323 * f32(k);
    let q = vec3f(r * cos(a), r * sin(a), z);
    let p = m.core.xyz + m.half_.xyz * q;
    let u = speed((100.0 * p - V.lo) / V.h) - m.speed.xyz - cross(m.turn.xyz, p - m.mid.xyz);
    let comes = max(-dot(u, q / m.half_.xyz), 0.0);
    sum -= comes * comes * q;
    all_ += comes;
    square += comes * comes;
  }
  // A stream as wide as the body is already slower here than farther away, a thin one is not: how evenly it comes in says
  // which of them it is.
  let even = clamp(all_ * all_ / max(square, 1e-12) / f32(PROBES) / 0.375, 0.0, 1.0);
  let u = 2.0 / all_ * mix(1.0, m.half_.w, even) * sum * m.half_.xyz;
  // One flicker makes no wind.
  for (var k = 0u; k < 3u; k++) {
    let i = 4u * id.x + k;
    more[i] = mix(more[i], sound(dot(u, vec3f(vec3(k) == vec3(0u, 1u, 2u)))), 0.2);
  }
  let i = 4u * id.x;
  more[i + 3u] = length(vec3f(more[i], more[i + 1u], more[i + 2u]));
}
// Heat conduction of air, W/m/K, and its viscosity, m²/s, after Sutherland, as in heat.rs.
fn air(kelvin: f32) -> vec2f {
  let t = kelvin / 273.15;
  let k = 0.02414 * t * sqrt(t) * (273.15 + 194.0) / (kelvin + 194.0);
  return vec2f(k, 1.716e-5 * t * sqrt(t) * (273.15 + 110.4) / (kelvin + 110.4) * 287.05 * kelvin / 101325.0);
}
fn table(i: u32, kelvin: f32) -> f32 {
  let x = clamp((kelvin - COLD) * f32(STEPS - 1u) / (HOT - COLD), 0.0, f32(STEPS) - 1.001);
  let j = i * STEPS + u32(x);
  return mix(warms[j], warms[j + 1u], fract(x));
}
// How well heat goes over where air of one temperature lies on a surface of another, W/m²/K, by what warmth alone stirs: the
// law is known for the air of the room, and gets weaker with a power of how warm the air between the two is.
fn still(body: u32, surface: f32, there: f32) -> f32 {
  let by = max(abs(surface - there), 0.5);
  return table(2u * body + 1u, V.room + by) / by * pow((surface + there) / (2.0 * V.room + by), -0.33);
}
// And by what streams by besides (Yovanovich 1988; Churchill and Bernstein 1977 for what is long and lies across).
fn streams(m: Move, own: f32, surface: f32, there: f32) -> f32 {
  let mid = 0.5 * (surface + there);
  let wide = m.x.w;
  // What its own warmth draws in is in the law, and so is the draught of any room.
  let fast = own * own - DRAWS * V.falls * abs(surface - there) / mid * wide - V.sways;
  if (fast <= 0.0) { return 0.0; }
  let a = air(mid);
  let re = sqrt(fast) * wide / a.y;
  return a.x / wide * (m.y.w * sqrt(re) + m.z.w * pow(re, 0.566)) * 0.892;
}
const DRAWS = 0.04;
// What lies closer than this before a surface, in cm, exchanges heat with it through air that stands still: FAR in share.rs.
const CLOSE = 0.8;
fn covered(body: u32, p: vec3f, n: vec3f) -> bool {
  for (var t = 0.3 * V.h; t < CLOSE; t += 0.6 * V.h) {
    let g = (p + t * n - V.lo) / V.h;
    if (g.z < 0.0) { return V.bare == 0u && body != V.bodies; }
    if (any(g < vec3f(0.0)) || any(g >= vec3f(V.grid))) { return false; }
    let o = open[at(vec3u(g))];
    if (o.w > 0.0 && u32(o.w) != body + 1u && min(o.x, min(o.y, o.z)) < 0.4) { return true; }
  }
  return false;
}
@compute @workgroup_size(64)
fn give(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= V.patches) { return; }
  let s = patches[id.x];
  more[MOST + id.x] = 0.0;
  let kelvin = state[s.cell].x;
  if (kelvin <= 0.0) { return; }
  let m = moves[s.body];
  let p = m.at.xyz + m.x.xyz * s.at.x + m.y.xyz * s.at.y + m.z.xyz * s.at.z;
  let n = m.x.xyz * s.out.x + m.y.xyz * s.out.y + m.z.xyz * s.out.z;
  if (covered(s.body, p, n)) { return; }
  let mine = vec4f(vec4(u32(m.at.w)) == vec4(0u, 1u, 2u, 3u));
  let quiet = still(s.body, kelvin, V.room);
  let alone = table(2u * s.body, kelvin);
  // How much lighter air gets that is as warm as this.
  let end = 1.0 - V.room / kelvin;
  // A patch wider than a cube meets the air at four places.
  let wide = sqrt(s.area);
  let points = select(1u, 4u, wide > 1.1 * V.h);
  let area = s.area / f32(points);
  let along_ = normalize(cross(n, select(vec3f(0.0, 0.0, 1.0), vec3f(1.0, 0.0, 0.0), abs(n.z) > 0.7)));
  let across = cross(n, along_);
  var whole = 0.0;
  for (var j = 0u; j < points; j++) {
    var at_ = p;
    if (points > 1u) { at_ += 0.25 * wide * ((2.0 * f32(j & 1u) - 1.0) * along_ + (2.0 * f32(j >> 1u) - 1.0) * across); }
    // The cubes just outside, by how close they are; how much lighter the air is there; and by how much it would be warmer
    // than the room, as a share of that, if this body gave and took nothing. What warms the air counts by its mass: air that
    // gets cold next to something cold shrinks, and holds more of what others gave it in the same room, but is not warmer
    // for it.
    let g = (at_ + 0.75 * V.h * n - V.lo) / V.h - 0.5;
    let corner = vec3i(floor(g));
    let f = g - floor(g);
    var w: array<f32, 8>;
    var sides: array<f32, 8>;
    var sum = 0.0;
    var lies = 0.0;
    var others = 0.0;
    for (var k = 0; k < 8; k++) {
      let o = vec3i(k & 1, (k >> 1u) & 1, k >> 2u);
      let q = corner + o;
      w[k] = 0.0;
      if (any(q < vec3i(0)) || any(q >= vec3i(V.grid))) { continue; }
      sides[k] = shut(vec3u(q));
      if (sides[k] == 6.0) { continue; }
      let v = select(1.0 - f, f, o == vec3i(1));
      w[k] = v.x * v.y * v.z;
      sum += w[k];
      let b = was[cell(vec3u(q))];
      let all_ = dot(b, vec4f(1.0));
      lies += w[k] * all_;
      others += w[k] * dot(b, 1.0 - mine) / (1.0 - all_);
    }
    if (sum < 0.02) { continue; }
    lies /= sum;
    let there = V.room * (1.0 + clamp(others / sum, -0.4, 12.0));
    let rest = still(s.body, kelvin, there);
    var much = rest;
    if (s.body != V.bodies) {
      let i = 4u * s.body;
      let wind = streams(m, more[i + 3u], kelvin, there);
      much = pow(rest * rest * rest + wind * wind * wind, 1.0 / 3.0);
      // Most of it goes over where the stream meets the surface, and least behind.
      let meets = -dot(n, vec3f(more[i], more[i + 1u], more[i + 2u])) / max(more[i + 3u], 1e-9);
      much *= 1.0 + 0.7 * meets * wind / much;
    }
    // Something thin follows the air at once, and not past it.
    let extra = (much * (kelvin - there) - quiet * (kelvin - V.room)) / (1.0 + much * V.span * s.weight * s.area / 400.0);
    whole += extra / f32(points);
    let watts = (alone + extra) * 1e-4 * area;
    // How much lighter a cube gets in one step at most, for each of its sides that is a wall.
    let soon = 0.6 * m.mid.w * watts * max(1.0, V.h * V.h / area) * V.each * V.dt;
    for (var k = 0; k < 8; k++) {
      if (w[k] == 0.0) { continue; }
      let c = cell(vec3u(corner + vec3i(k & 1, (k >> 1u) & 1, k >> 2u)));
      // Air that is nearly as warm as the surface takes hardly any more, and never gets warmer.
      let most = max(abs(soon) * max(sides[k], 1.0), 0.1 * abs(end - lies));
      let room = clamp((end - dot(was[c], vec4f(1.0))) * sign(soon) / most, 0.0, 1.0);
      atomicAdd(&heats[4u * c + u32(m.at.w)], i32(round(1048576.0 * watts * V.each * room * w[k] / sum)));
    }
  }
  whole = sound(whole);
  more[MOST + id.x] = whole;
  atomicAdd(&heats[4u * V.grid.x * V.grid.y * V.grid.z + 1u + s.body], i32(round(1e6 * whole * 1e-4 * s.area)));
}
