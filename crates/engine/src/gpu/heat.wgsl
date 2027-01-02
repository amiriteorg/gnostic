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
  fades: f32,
  // Boxes that share heat with other bodies: where their list begins, and how many there are.
  heads: u32, shares: u32,
  // Seconds that the oxide grows, only in the last part of a step; where it comes off, and what air makes of a bare
  // surface at once, 0 for what gets none.
  grow: f32, melts: f32, first_film: f32,
  // J/kg where melting begins, and one over the heat of fusion, or 0.
  begins: f32, fuses: f32,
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
// The rate at the start of a step; what the air brings, or takes more than it does from a body alone in a quiet room, J/kg/s,
// from give.wgsl; and what the sun brings, from store.wgsl.
@group(0) @binding(3) var<storage, read_write> began: array<vec4f>;
@group(0) @binding(4) var<storage, read_write> state: array<vec4f>;
@group(0) @binding(5) var<storage, read> cells: array<Cell>;
@group(0) @binding(6) var<storage, read> law: array<f32>;

// What other bodies bring, J/kg/s: by touch and through thin air, worked out at every stage; and by radiation, from
// glow.wgsl. Then what arrives on the surface and what of it stays, W/m².
@group(0) @binding(7) var<storage, read_write> extra: array<vec4f>;
// Two rows for each box that shares heat: its number, its first tie and how many; its kilograms, m² under cover from the
// air, and m² under cover from everything. Then two rows for each tie: the other box and its law, m², one over the
// metres of air; metres of solid contact, or less than zero, metres of liquid under the one that its law's two highest
// digits name; metres from the middle of both boxes to the surface; and which of them wets from how many kelvin on.
@group(0) @binding(8) var<storage, read> ties: array<vec4u>;

fn table(which: u32, kelvin: f32) -> f32 { return table_of(S.law, which, kelvin); }
// Heat conduction of air after Sutherland, W/m/K.
fn air(kelvin: f32) -> f32 { return 0.02414 * pow(kelvin / 273.15, 1.5) * (273.15 + 194.0) / (kelvin + 194.0); }
fn last(c: u32) -> f32 { return select(change[c].y, change[c].x, S.turn == 0u); }

@compute @workgroup_size(64)
fn tell(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= S.count) { return; }
  let c = S.first + id.x;
  if (content[c] < -1e19) { state[c] = vec4f(0.0); return; }
  var j = content[c];
  if (S.start == 0u) { j += last(c); }
  let t = even(S.law, CONTENTS, (j - S.least) * f32(CONTENTS - 1u) / (S.most - S.least));
  var film = state[c].zw;
  if (S.first_film > 0.0) {
    if (S.grow > 0.0) { film = grown(film, t); }
  } else if (S.fuses > 0.0) {
    // Without an oxide there is room for how molten it is, which no thermometer shows.
    film.y = clamp((j - S.begins) * S.fuses, 0.0, 1.0);
  }
  state[c] = vec4f(t, table(FLOW, t), film);
}
// The film after this step, as thick as if it had been this warm all along. What melts sheds it.
fn grown(film: vec2f, t: f32) -> vec2f {
  if (t >= S.melts) { return vec2f(0.0); }
  let nm = max(film.x, S.first_film);
  let wait = film_table(S.law, 0u, t);
  let power = film_table(S.law, 1u, t);
  let more = S.grow * exp(-wait) * pow(nm / 100.0, -power);
  // A little more is kept aside until it counts, or it would be rounded away.
  let next = film.y + select(nm * (pow(1.0 + more, 1.0 / power) - 1.0), nm * more / power, more < 1e-3);
  if (next < 1e-3 * nm) { return vec2f(nm, next); }
  return vec2f(min(nm + next, 1e6), 0.0);
}
// What a surface loses, W/m².
fn loses(kelvin: f32, nm: f32) -> f32 {
  let bare = table(LOSS, kelvin);
  if (nm <= 0.0) { return bare; }
  return bare + film_glow(S.law, kelvin, nm);
}
// A surface is a little cooler than the middle of its box, by what heat needs to get there. So it loses this part of what it
// would lose otherwise.
fn cooler(c: u32, t: f32, nm: f32) -> f32 {
  let way = 0.5 / max(cells[c].bare * S.density, 1e-20);
  let slope = (loses(t + 2.0, nm) - loses(t - 2.0, nm)) / (table(FLOW, t + 2.0) - table(FLOW, t - 2.0));
  return 1.0 / (1.0 + max(slope * way, 0.0));
}
// Under a torch the surface is hotter than the middle of its box. What it takes less what it loses, and less what goes on
// into the box, all times the way there: 0 where it is as warm as it has to be.
fn past(t: f32, way: f32, lit: f32, here: vec4f) -> f32 {
  return (loses(t, here.z) - lit * fading(t)) * way + table(FLOW, t) - here.y;
}
fn fading(t: f32) -> f32 { return clamp(1.0 - (t - 293.0) * S.fades, 0.0, 1.0); }
// W/m² that go on into the box where a torch brings `lit` to a cold surface: as `Law::under` in heat.rs.
fn under(c: u32, lit: f32, here: vec4f) -> f32 {
  let way = 0.5 / max(cells[c].bare * S.density, 1e-20);
  var low = COLD;
  var high = HOT;
  if (past(here.x, way, lit, here) > 0.0) { high = here.x; } else { low = here.x; }
  for (var i = 0; i < 12; i++) {
    let t = 0.5 * (low + high);
    if (past(t, way, lit, here) > 0.0) { high = t; } else { low = t; }
  }
  var t = 0.5 * (low + high);
  for (var i = 0; i < 2; i++) {
    let slope = past(t + 2.0, way, lit, here) - past(t - 2.0, way, lit, here);
    t = clamp(t - 4.0 * past(t, way, lit, here) / max(slope, 1e-20), low - 2.0, high + 2.0);
  }
  // Where a little more warmth would take away much more heat, what goes on is known better from the way in.
  let steep = (loses(t + 2.0, here.z) - loses(t - 2.0, here.z)) * way > table(FLOW, t + 2.0) - table(FLOW, t - 2.0);
  return select(lit * fading(t) - loses(t, here.z), (table(FLOW, t) - here.y) / way, steep);
}

// As in share.rs.
const SOAKED = 0.6;
const LEAVES = 0.4;
const NARROW = 5e3;
// W/m² from which on a torch makes the surface hotter than what is under it: LIT in heat.rs.
const LIT = 1.0;

@compute @workgroup_size(64)
fn share(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= S.shares) { return; }
  let head = ties[S.heads + 2u * id.x];
  let size = bitcast<vec4f>(ties[S.heads + 2u * id.x + 1u]);
  let mine = state[head.x];
  let t = mine.x;
  // What flows may have left the place, or come to it since its mass was worked out.
  if (t <= 0.0 || size.x <= 0.0) { extra[head.x].x = 0.0; return; }
  let k = conducts(S.law, t);
  var watts = 0.0;
  if (cells[head.x].bare > 0.0) {
    watts = (size.y * table(AIR, t) + size.z * loses(t, mine.z)) * cooler(head.x, t, mine.z);
  }
  for (var i = 0u; i < head.z; i++) {
    let a = ties[head.y + 2u * i];
    let b = bitcast<vec4f>(ties[head.y + 2u * i + 1u]);
    let area = bitcast<f32>(a.z);
    let u = state[a.x].x;
    if (u <= 0.0) { continue; }
    let q = conducts(a.y & 0x3fffffffu, u);
    let thin = bitcast<f32>(a.w) * area;
    let who = floor(b.w / 1000.0);
    let melts = b.w - 1000.0 * who;
    let both = 2.0 * k * q / (k + q) * max(b.x, 0.0);
    // Its own weight presses the liquid out from under what melts from below.
    let film = -b.x / SOAKED;
    if (film > 0.0) {
      let own = (a.y & 0x40000000u) != 0u && film < b.y / k && u > melts && t - melts < LEAVES * (u - melts);
      let next = a.y >= 0x80000000u && film < b.z / q && t > melts && u - melts < LEAVES * (t - melts);
      if (own || next) {
        watts += (u - t) * area / (film + select(b.y / k, b.z / q, own));
        continue;
      }
    }
    let way = (b.y / k + b.z / q) / area;
    var gap = air(0.5 * (t + u)) * thin + both;
    var each = gap / (1.0 + gap * way);
    // Where the surface of what wets has melted, its liquid fills the gap: `conductance` in share.rs.
    if (b.w > 0.0 && bitcast<f32>(a.w) > NARROW) {
      let flows = each * (u - t) / area;
      if ((who != 2.0 && t + flows * b.y / k >= melts) || (who >= 2.0 && u - flows * b.z / q >= melts)) {
        gap = SOAKED * thin + both;
        each = gap / (1.0 + gap * way);
      }
    }
    watts += (u - t) * each;
  }
  extra[head.x].x = watts / size.x;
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
    var lit = 0.0;
    if (S.shine > 0.0) {
      let p = vec3f(vec3u(id.x % S.stride.y, (id.x % S.stride.z) / S.stride.y, id.x / S.stride.z)) + 0.5;
      let d = p * S.step - S.spot.xyz;
      lit = S.shine * exp(-dot(d, d) * S.spot.w);
    }
    if (lit > LIT) { rate += b.bare * under(c, lit, here); } else {
      rate += b.bare * (lit * fading(here.x) - loses(here.x, here.z) * cooler(c, here.x, here.z));
    }
  }
  rate += table(GAIN, here.x) / S.density + extra[c].x + extra[c].y + began[c].y + began[c].z;
  if (b.driven > 0.0) { rate += b.driven * (S.drive.x - S.drive.y * here.y); }
  if (b.driven < 0.0) { rate -= b.driven * (S.drive.z - S.drive.w * here.y); }
  var next: f32;
  if (S.start == 1u) {
    began[c].x = rate;
    next = S.f * rate;
    change[c] = vec2f(next, 0.0);
    return;
  }
  let was = change[c];
  if (S.turn == 0u) {
    change[c].y = S.mu * was.x + S.nu * was.y + S.f * rate + S.f0 * began[c].x;
  } else {
    change[c].x = S.mu * was.y + S.nu * was.x + S.f * rate + S.f0 * began[c].x;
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
