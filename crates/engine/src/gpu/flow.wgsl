// A melt with a free surface, on a grid of cubes. Its surface is where `phi`, the distance to it, is zero; inside it is
// negative. Velocities sit in the middles of the cubes' lower faces, pressure and heat in the middles of the cubes.
// Everything is counted in cubes and steps: a velocity of 1 crosses one cube in one step, and a pressure of 1 changes the
// velocity by 1 over one cube.
// Heat is counted from where melting begins, in heats of fusion: 0 is solid, 1 is molten, and what has less than half is
// stiff. What of it hangs together with the ground is a crust that stays where it is; what floats moves as one piece.
struct Pool {
  n: vec3u, count: u32,
  // Surface tension, weight, viscosity.
  pull: f32, weight: f32, thick: f32,
  // Cosines of the angles at which the surface meets a wall while it creeps on, and while it draws back. In between its edge
  // clings to where it is.
  on: f32, back: f32,
  // Cubes that all of it fills as a solid, and by which share it grows when it melts; by how much the solid is heavier than
  // the melt, as a share of its weight.
  full: f32, swell: f32, heavy: f32,
  // 1 if the lowest layer stands on the bench, 2 if something holds the solid piece, 4 if things move about in the melt.
  base: u32,
  // Share of its speed that what flows along the bench or another wall loses to it in one step.
  rub: f32,
  // Something solid that lies on the ground and melts from below comes down by this many cubes per step, as long as a layer
  // of cubes is molten under it; 0 lets it fall as it likes. The film under it takes this share of its speed along the ground
  // in every step.
  sinks: f32, drags: f32,
}
@group(0) @binding(0) var<uniform> P: Pool;
@group(0) @binding(1) var<storage, read> was: array<f32>;
@group(0) @binding(2) var<storage, read_write> phi: array<f32>;
// Speed, and heat.
@group(0) @binding(3) var<storage, read> went: array<vec4f>;
@group(0) @binding(4) var<storage, read_write> goes: array<vec4f>;
// After the pressure of all cubes: what holds the loose piece together, for each face what it needs in one step to go on
// with the rest of it. Kept from step to step like the pressure, for one step alone finds only a part of both.
@group(0) @binding(5) var<storage, read_write> press: array<f32>;
// What the pressure has to balance, one over the sum of its neighbours' weights, how much the surface bends, and how deep
// the place lies in something else that is in the way; less than zero outside of it.
@group(0) @binding(6) var<storage, read_write> work: array<vec4f>;
// Sums, then what follows from them; then the distance to the edge for every place on the floor.
@group(0) @binding(7) var<storage, read_write> note: array<atomic<u32>>;
// From stiff cube to stiff cube: how many to where it is stuck to something. Without such a way the number grows until it
// says so. Around the solid it is that of the closest cube.
@group(0) @binding(8) var<storage, read_write> chain: array<atomic<u32>>;
const LOOSE = 120u;
const FULL = 0u;
const AREA = 1u;
const TOP = 2u;
const MOLTEN = 3u;
const DRIFT = 4u;
const FACES = 7u;
const STANDS = 10u;
const PACE = 11u;
const FORCE = 12u;
const LINE = 15u;
// How far the surface has to move so that nothing gets lost; cubes filled; surface; the highest speed; 1 if the loose piece
// stays where it is; its speed; the molten share, and how fast it goes on average.
const SHIFT = 16u;
const FILLED = 17u;
const SURFACE = 18u;
const FAST = 19u;
const FIXED = 20u;
const PIECE = 21u;
const SHARE = 24u;
const MEAN = 25u;
const PULL = 26u;
const MOVES = 28u;
// How far the surface goes in one step on average, in cubes.
const WAVES = 29u;
// The speed of the piece without what pulls at it from outside.
const RIGID = 32u;
// What was kept to hold it together, summed: nothing, if it were exact.
const KEPT = 35u;
// What pulls at it from outside, as the speed that this gives it in one step.
const OUTSIDE = 38u;
// What it still has to get of that, because it only comes one step later.
const DEBT = 41u;

// How much the slope of the distance may change from cube to cube next to the floor.
const BEND = 1.0;
// Heat of the cubes right above the lowest molten ones under something solid, and how many; and what the film under it
// carries, as the speed that this gives it in one step.
const LAYER = 44u;
const COLUMNS = 45u;
const CARRY = 46u;
const EDGE = 48u;


const BAND = 4.5;
// Said by `wade` of a cube that something has just left.
const BARED = 1e30;
// Waves only two cubes long are more than the grid can follow. Without these they grow; longer ones hardly notice.
const CALM = 0.02;
// The surface needs far less: together with the swing of such waves in a thin top layer more of it makes them grow.
const CALMS = 0.004;
const X = vec3i(1, 0, 0);
const Y = vec3i(0, 1, 0);
const Z = vec3i(0, 0, 1);
// Not a table that a loop goes through: one of NVIDIA's drivers for Vulkan (576.65) reads the wrong places of that.
fn axis(k: i32) -> vec3i { return vec3i(vec3(k) == vec3(0, 1, 2)); }

fn at(q: vec3i) -> u32 { return u32(q.x) + P.n.x * (u32(q.y) + P.n.y * u32(q.z)); }
fn within(q: vec3i) -> vec3i { return clamp(q, vec3i(0), vec3i(P.n) - 1); }
fn outside(q: vec3i) -> bool { return any(q < vec3i(0)) || any(q >= vec3i(P.n)); }
// A number that has gone wrong must not spread.
fn sound(v: f32, other: f32) -> f32 { return select(v, other, (bitcast<u32>(v) & 0x7f800000u) == 0x7f800000u); }
fn told(i: u32) -> f32 { return bitcast<f32>(atomicLoad(&note[i])); }
fn stays() -> bool { return told(FIXED) > 0.5; }
// How steeply the distance grows right on the floor, from how it grows one cube and two cubes above it: a small puddle bends
// a good deal over a single cube.
fn floor_was(c: u32) -> f32 {
  let up = P.n.x * P.n.y;
  let low = was[c + up] - was[c];
  return low + clamp(low - (was[c + 2u * up] - was[c + up]), -BEND, BEND);
}
fn floor_now(c: u32) -> f32 {
  let up = P.n.x * P.n.y;
  let low = phi[c + up] - phi[c];
  return low + clamp(low - (phi[c + 2u * up] - phi[c + up]), -BEND, BEND);
}
// Below the floor the distance goes on as it comes down to it, within the angles that the floor allows. Nothing sticks to
// the other borders of the grid.
fn beyond(q: vec3i) -> f32 {
  let d = abs(q - within(q));
  return f32(d.x + d.y + d.z);
}
fn old(q: vec3i) -> f32 {
  let c = at(within(q));
  if (q.z >= 0 || (P.base & 1u) == 0u) { return was[c] + beyond(q); }
  return was[c] + clamp(floor_was(c), P.on, P.back) * f32(q.z);
}
fn now(q: vec3i) -> f32 {
  let c = at(within(q));
  if (q.z >= 0 || (P.base & 1u) == 0u) { return phi[c] + beyond(q); }
  return phi[c] + clamp(floor_now(c), P.on, P.back) * f32(q.z);
}
// Whether the edge of the melt may creep on here, and whether it may draw back: each only once the surface leans far
// enough that way. In between it clings to the floor.
fn may(q: vec3i, here: f32) -> vec2<bool> {
  if (q.z > 0 || (P.base & 1u) == 0u || abs(here) > 1.5) { return vec2(true); }
  let lean = floor_was(at(q));
  return vec2(lean <= P.on, lean >= P.back);
}
// Where the floor is, half a cube below the middles of the lowest cubes, the distance is this, and the other way round.
fn floor_edge(low: f32, up: f32, upper: f32) -> f32 {
  return low - 0.5 * (up - low) - 0.375 * clamp(2.0 * up - low - upper, -BEND, BEND);
}
fn above_edge(edge: f32, up: f32, upper: f32) -> f32 {
  let low = (8.0 * edge + 10.0 * up - 3.0 * upper) / 15.0;
  let bend = 2.0 * up - low - upper;
  return select((edge + 0.5 * up + 0.375 * clamp(bend, -BEND, BEND)) / 1.5, low, abs(bend) <= BEND);
}
fn stiff_before(c: u32) -> bool { return was[c] < 0.0 && went[c].w < 0.5; }
fn stiff(c: u32) -> bool { return phi[c] < 0.0 && goes[c].w < 0.5; }
fn stuck(c: u32) -> bool { return atomicLoad(&chain[c]) < LOOSE; }
fn wall_before(q: vec3i, fixed: bool) -> bool {
  if (outside(q)) { return true; }
  let c = at(q);
  return work[c].w > 0.0 || (stiff_before(c) && (fixed || stuck(c)));
}
fn wall(q: vec3i, fixed: bool) -> bool {
  if (outside(q)) { return true; }
  let c = at(q);
  return work[c].w > 0.0 || (stiff(c) && (fixed || stuck(c)));
}

// How fast a wall goes along one axis; then it is no wall that stands still.
fn rides(q: vec3i, a: i32) -> f32 {
  if ((P.base & 4u) == 0u || outside(q)) { return 0.0; }
  let c = at(q);
  return select(0.0, went[c][a], work[c].w > 0.0);
}

// What a value changes by when everything moves on by `s` cubes, from the two values behind, the one here, and the next.
fn slide(b2: f32, b1: f32, a: f32, f1: f32, f2: f32, s: f32) -> f32 {
  let x = -abs(s);
  let back = select(vec2f(f1, f2), vec2f(b1, b2), s >= 0.0);
  let on = select(b1, f1, s >= 0.0);
  let m = x * x - 1.0;
  return -x * m / 6.0 * back.y + 0.5 * (x + 2.0) * x * (x - 1.0) * back.x - (0.5 * (x + 2.0) * m + 1.0) * a
    + (x + 2.0) * (x + 1.0) * x / 6.0 * on;
}
// Keeps `phi` a distance, a little in every step. The surface of what is solid stays as it is.
fn distance_again(low: vec3f, high: vec3f, here: f32, solid: bool) -> f32 {
  let side = select(-1.0, 1.0, here > 0.0);
  if (any(low * side < vec3f(0.0)) || any(high * side < vec3f(0.0))) {
    if (solid) { return 0.0; }
    // Next to the surface: only the slope is set right, so that the surface stays where it is. For that both places on its
    // two sides have to go by the same slope, the one between them. Where nothing lies between, the slope at the place itself
    // counts.
    let there = select(vec3f(0.0), abs(here - low), low * side < vec3f(0.0));
    let beyond_ = select(vec3f(0.0), abs(high - here), high * side < vec3f(0.0));
    let over = max(there, beyond_);
    let slope = max(length(select(0.5 * (high - low), over, over > vec3f(0.0))), 0.3);
    return 0.05 * (here / slope - here);
  }
  // From where the distance comes.
  let a = max((here - low) * side, vec3f(0.0));
  let b = max((here - high) * side, vec3f(0.0));
  let g = max(a, b);
  return -0.3 * side * (length(g) - 1.0);
}
// The distance as the neighbours know it, for places away from the liquid. In a wall that moves it goes on from one of its
// sides, and this may be the other.
fn known(q: vec3i) -> f32 {
  return select(old(q), BAND + 3.0, (P.base & 4u) != 0u && work[at(within(q))].w > 0.0);
}
fn far_off(q: vec3i) -> f32 {
  var d = vec3f(min(known(q - X), known(q + X)), min(known(q - Y), known(q + Y)), min(known(q - Z), known(q + Z)));
  // From the smallest to the largest.
  if (d.x > d.y) { d = d.yxz; }
  if (d.y > d.z) { d = d.xzy; }
  if (d.x > d.y) { d = d.yxz; }
  let one = d.x + 1.0;
  if (one <= d.y) { return one; }
  let two = 0.5 * (d.x + d.y + sqrt(max(2.0 - (d.x - d.y) * (d.x - d.y), 0.0)));
  if (two <= d.z) { return two; }
  let s = d.x + d.y + d.z;
  return (s + sqrt(max(s * s - 3.0 * (dot(d, d) - 1.0), 0.0))) / 3.0;
}
fn velocity(q: vec3i) -> vec4f {
  let r = within(q);
  var v = went[at(r)];
  // Along the floor the liquid sticks.
  if (q.z < 0) { v = vec4f(-v.xy, 0.0, v.w); }
  return v;
}
// Moving on blurs the border between solid and melt. Where two neighbours are both at the melting point, one more solid and
// one more molten, heat may pass from the first to the second at no cost: that keeps the border as sharp as it is. Only
// where the border really runs between them, with more solid behind the one and more melt behind the other.
fn sharper(own: f32, next: f32, behind: f32, beyond: f32) -> f32 {
  if ((own < 0.5) == (next < 0.5) || (behind < 0.5) != (own < 0.5) || (beyond < 0.5) != (next < 0.5)) { return 0.0; }
  let low = min(own, next);
  let high = max(own, next);
  let pass_ = clamp(0.05 * (high - low), 0.0, max(min(low, 1.0 - high), 0.0) / 6.0);
  return select(pass_, -pass_, own < 0.5);
}
// Heat of what passes the face between `b` and `f` at this speed, with `b2` behind and `f2` beyond. As steep as it can be
// without new highs and lows (Roe's "superbee").
fn through(b2: f32, b: f32, f: f32, f2: f32, s: f32) -> f32 {
  let up = select(f, b, s >= 0.0);
  let down = select(b, f, s >= 0.0);
  let step = down - up;
  if (abs(step) < 1e-6) { return up; }
  let r = (up - select(f2, b2, s >= 0.0)) / step;
  let k = max(0.0, max(min(2.0 * r, 1.0), min(r, 2.0)));
  return up + 0.5 * k * (1.0 - abs(s)) * step;
}
// The surface moves with the liquid, and the liquid carries its speed and its heat along.
@compute @workgroup_size(4, 4, 4)
fn move_on(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= P.n)) { return; }
  let q = vec3i(id);
  let c = at(q);
  var here = was[c];
  let own = went[c];
  // Walls follow in the next pass. Those that move keep their speed, and are as warm as the melt beside them: they may
  // leave their place to it in the next step.
  if (work[c].w > 0.0) {
    work[c].x = here;
    phi[c] = here;
    if ((P.base & 4u) == 0u) { goes[c] = vec4f(0.0, 0.0, 0.0, 1.0); return; }
    var warm = vec2f(own.w, 1.0) * 1e-6;
    for (var k = 0; k < 6; k++) {
      let e = at(within(q + select(-1, 1, k > 2) * axis(k % 3)));
      if (work[e].w <= 0.0 && was[e] < 0.0) { warm += vec2f(went[e].w, 1.0); }
    }
    goes[c] = vec4f(own.xyz, warm.x / warm.y);
    return;
  }
  // Something has just left this cube. In it the surface went on aslant, as the angle of its edge says; where the open side
  // is dry nothing of that turns into melt.
  if ((P.base & 4u) != 0u && work[c].x > 0.5 * BARED) {
    var most = -1e9;
    var open = vec3i(0);
    for (var k = 0; k < 6; k++) {
      let a = select(-1, 1, k > 2) * axis(k % 3);
      let shallow = -work[at(within(q + a))].w;
      if (shallow > most) { most = shallow; open = a; }
    }
    here = max(here, min(old(q + open), 1.0));
  }
  let fixed = stays();
  work[c].x = 0.0;
  var border = 0.0;
  if (here < 0.0) {
    for (var k = 0; k < 6; k++) {
      let way = select(-1, 1, k > 2) * vec3i(vec3(k % 3) == vec3(0, 1, 2));
      let e = at(within(q + way));
      if (was[e] < 0.0 && work[e].w <= 0.0) {
        let behind = at(within(q - way));
        let beyond = at(within(q + 2 * way));
        border += sharper(own.w, went[e].w, select(own.w, went[behind].w, was[behind] < 0.0),
          select(went[e].w, went[beyond].w, was[beyond] < 0.0));
      }
    }
  }
  let behind = vec3f(old(q - X), old(q - Y), old(q - Z));
  let ahead = vec3f(old(q + X), old(q + Y), old(q + Z));
  if (stiff_before(c) && (fixed || stuck(c))) { phi[c] = here + distance_again(behind, ahead, here, true); goes[c] = vec4f(0.0, 0.0, 0.0, own.w + border); return; }
  if (here > BAND) { phi[c] = min(far_off(q), BAND + 3.0); goes[c] = vec4f(0.0, 0.0, 0.0, 1.0); return; }
  let v = own.xyz;
  var far: array<array<vec4f, 3>, 2>;
  var near: array<array<vec4f, 3>, 2>;
  for (var k = 0; k < 3; k++) {
    near[0][k] = velocity(q - axis(k));
    near[1][k] = velocity(q + axis(k));
    far[0][k] = velocity(q - 2 * axis(k));
    far[1][k] = velocity(q + 2 * axis(k));
  }
  let next_ = vec3f(near[1][0].x, near[1][1].y, near[1][2].z);
  var mid = 0.5 * (v + next_);
  // Just outside the surface goes along with it at once: what follows it later pushes every wave a little. On the way from
  // the last face of the liquid to there, half a cube, the speed changes by what the liquid spreads sideways.
  if (here > 0.0) {
    let wide = next_ - v;
    let spread = 0.5 * vec3f(wide.y + wide.z, wide.z + wide.x, wide.x + wide.y);
    let low = behind < vec3f(0.0);
    let one = low != (ahead < vec3f(0.0));
    mid = select(mid, select(next_ + spread, v - spread, low), one);
  }
  let behind2 = vec3f(old(q - 2 * X), old(q - 2 * Y), old(q - 2 * Z));
  let ahead2 = vec3f(old(q + 2 * X), old(q + 2 * Y), old(q + 2 * Z));
  var next = here;
  next += slide(behind2.x, behind.x, here, ahead.x, ahead2.x, mid.x);
  next += slide(behind2.y, behind.y, here, ahead.y, ahead2.y, mid.y);
  next += slide(behind2.z, behind.z, here, ahead.z, ahead2.z, mid.z);
  // The solid piece keeps its shape to the last bit; only a liquid surface is smoothed and shifted.
  if (own.w >= 0.5) {
    next += told(SHIFT) + distance_again(behind, ahead, here, false);
    // Where it meets the solid it has a kink, which is not to be filled up.
    var melt = true;
    for (var k = 0; k < 3; k++) {
      melt = melt && min(min(near[0][k].w, near[1][k].w), min(far[0][k].w, far[1][k].w)) >= 0.5;
    }
    // Nor does it follow the kinks that go on through an edge of something else: that would make melt out of nothing there.
    if (melt) {
      // Only along the surface: across it the distance lags a little where it was dry, and to smooth that out moves the
      // surface, which fed the waves.
      let lean = 0.5 * (ahead - behind);
      let along = 1.0 - lean * lean / max(dot(lean, lean), 1e-6);
      for (var k = 0; k < 3; k++) {
        let a = axis(k);
        let free = vec4<bool>(work[at(within(q - 2 * a))].w <= 0.0, work[at(within(q - a))].w <= 0.0, work[at(within(q + a))].w <= 0.0, work[at(within(q + 2 * a))].w <= 0.0);
        // How it bends one cube behind, here and one ahead. What one place gives the other has to get.
        let one = select(0.0, behind2[k] - 2.0 * behind[k] + here, free.x && free.y);
        let two = select(0.0, behind[k] - 2.0 * here + ahead[k], free.y && free.z);
        let three = select(0.0, here - 2.0 * ahead[k] + ahead2[k], free.z && free.w);
        next -= CALMS * along[k] * (one - 2.0 * two + three);
      }
    }
  } else {
    next += distance_again(behind, ahead, here, true);
  }
  // On the floor itself the edge only goes where it may, while the surface above it may lean as it likes.
  if (q.z == 0 && (P.base & 1u) != 0u) {
    let up = was[at(q + Z)];
    let upper = was[at(q + 2 * Z)];
    if (abs(here) > 1.5) {
      atomicStore(&note[EDGE + c], bitcast<u32>(floor_edge(next, up, upper)));
    } else {
      let ways = may(q, here);
      var edge = told(EDGE + c);
      let change = next - here;
      if (select(ways.y, ways.x, change < 0.0)) {
        edge += change;
        atomicStore(&note[EDGE + c], bitcast<u32>(edge));
      }
      next = above_edge(edge, up, upper);
    }
  }
  phi[c] = sound(next, 0.5);

  // Which way is out, for places that hold no liquid.
  let out = 0.5 * (ahead - behind);
  var heat = own.w;
  if (here < 0.0) {
    var low = own.w;
    var high = own.w;
    for (var k = 0; k < 3; k++) {
      // Heat of an empty place says nothing.
      let b1 = select(own.w, near[0][k].w, behind[k] < 0.0);
      let f1 = select(own.w, near[1][k].w, ahead[k] < 0.0);
      let b2 = select(b1, far[0][k].w, behind2[k] < 0.0);
      let f2 = select(f1, far[1][k].w, ahead2[k] < 0.0);
      // What comes in through a face goes out of the neighbour, and nothing passes a crust.
      let from_ = v[k];
      let to_ = near[1][k][k];
      heat += from_ * (through(b2, b1, own.w, f1, from_) - own.w) - to_ * (through(b1, own.w, f1, f2, to_) - own.w);
      if (from_ > 0.0) { low = min(low, b1); high = max(high, b1); }
      if (to_ < 0.0) { low = min(low, f1); high = max(high, f1); }
    }
    heat = clamp(heat, low, high) + border;
  } else {
    // As warm as what may come here, which is not a crust that stays where it is; unless there is nothing else. The cubes
    // of a wall know nothing about warmth.
    var sum = vec2f(0.0);
    var crust = vec2f(0.0);
    var other = false;
    for (var k = 0; k < 3; k++) {
      let e = at(within(q + select(1, -1, out[k] > 0.0) * axis(k)));
      if (work[e].w > 0.0) { continue; }
      if (stiff_before(e) && (fixed || stuck(e))) {
        crust += vec2f(went[e].w, 1.0);
      } else {
        other = other || was[e] < 0.0;
        sum += (abs(out[k]) + 1e-4) * vec2f(went[e].w, 1.0);
      }
    }
    if (crust.y > 0.0 && !other) { sum = crust; }
    if (sum.y > 0.0) { heat = sum.x / sum.y; }
  }
  var u = array<f32, 3>(v.x, v.y, v.z);
  for (var a = 0; a < 3; a++) {
    if (min(here, behind[a]) < 0.0) {
      // The mean speed around this face.
      let b = (a + 1) % 3;
      let e = (a + 2) % 3;
      let lower = near[0][a];
      let both = velocity(q - axis(a) + axis(b));
      let and_ = velocity(q - axis(a) + axis(e));
      var by: array<f32, 3>;
      by[a] = v[a];
      by[b] = 0.25 * (v[b] + near[1][b][b] + lower[b] + both[b]);
      by[e] = 0.25 * (v[e] + near[1][e][e] + lower[e] + and_[e]);
      var change = 0.0;
      var round = -6.0 * v[a];
      var jag = 18.0 * v[a];
      for (var k = 0; k < 3; k++) {
        change += slide(far[0][k][a], near[0][k][a], v[a], near[1][k][a], far[1][k][a], by[k]);
        round += near[0][k][a] + near[1][k][a];
        jag += far[0][k][a] + far[1][k][a] - 4.0 * (near[0][k][a] + near[1][k][a]);
      }
      u[a] = v[a] + change + P.thick * round - CALM * jag;
      // What flows along a wall is slowed down by it.
      var walls = 0.0;
      var along = 0.0;
      for (var k = 0; k < 4; k++) {
        let o = within(q + select(-1, 1, k > 1) * axis(select(b, e, (k & 1) == 1)));
        walls += select(0.0, 1.0, work[at(o)].w > 0.0);
        along += rides(o, a);
      }
      let floors = select(0.0, 1.0, a < 2 && q.z == 0 && (P.base & 1u) != 0u);
      u[a] -= min(P.rub * (walls + floors), 1.0) * v[a] - min(P.rub, 0.2) * along;
      if (a == 2) {
        let solid = here < 0.0 && own.w < 0.5 && behind.z < 0.0 && near[0][2].w < 0.5;
        // The weight comes in the next pass, by the new surface.
        work[c].x = -P.weight * select(1.0, 1.0 + P.heavy, solid);
      }
      if (!fixed && (stiff_before(c) || stiff_before(at(within(q - axis(a)))))) {
        u[a] += press[P.count + 3u * c + u32(a)] + told(OUTSIDE + u32(a)) + select(0.0, told(CARRY), a == 2);
      }
    } else {
      // Beyond the surface the speed goes on as it is on the surface.
      var change = 0.0;
      for (var k = 0; k < 3; k++) {
        let o = out[k];
        change -= select(o * (near[1][k][a] - v[a]), o * (v[a] - near[0][k][a]), o > 0.0);
      }
      change /= max(abs(out.x) + abs(out.y) + abs(out.z), 0.5);
      u[a] = v[a] + change;
      if (a == 2) { work[c].x = -P.weight; }
    }
    if (a < 2) {
      let ways = may(q, here) & may(q - axis(a), behind[a]);
      if (!select(ways.y, ways.x, u[a] * (here - behind[a]) > 0.0)) { u[a] = 0.0; }
    }
    if (wall_before(q - axis(a), fixed)) { u[a] = rides(q - axis(a), a); if (a == 2) { work[c].x = 0.0; } }
  }
  goes[c] = vec4f(u[0], u[1], u[2], sound(heat, 1.0));
}

// The distance now, and in walls as it was one step ago.
fn just_now(q: vec3i) -> f32 {
  let c = at(within(q));
  if (work[c].w > 0.0) { return work[c].x + beyond(q); }
  return now(q);
}
// The same between the middles of cubes.
fn between(p: vec3f) -> f32 {
  let low = vec3i(floor(p));
  let t = p - vec3f(low);
  var v: array<f32, 8>;
  for (var k = 0; k < 8; k++) { v[k] = just_now(low + vec3i(k & 1, (k >> 1) & 1, k >> 2)); }
  let y = vec2f(mix(mix(v[0], v[1], t.x), mix(v[2], v[3], t.x), t.y), mix(mix(v[4], v[5], t.x), mix(v[6], v[7], t.x), t.y));
  return mix(y.x, y.y, t.z);
}
fn walled(q: vec3i) -> bool { return !outside(q) && work[at(q)].w > 0.0; }
// What the pressure gave the speed of a face in the last step.
fn pushed(c: u32, e: u32) -> f32 {
  let wet = vec2<bool>(was[c] < 0.0, was[e] < 0.0);
  if (all(wet)) { return press[e] - press[c]; }
  if (!any(wet)) { return 0.0; }
  let i = select(e, c, wet.x);
  let o = select(c, e, wet.x);
  let t = clamp(was[i] / (was[i] - was[o]), 0.02, 1.0);
  return select(1.0, -1.0, wet.x) * (press[i] - P.pull * mix(work[i].z, work[o].z, t)) / t;
}
// No air gets between water and a thing that it wets, however the thing moves on the bench: water takes air down with
// it only from some 7 m/s on (Duez and others, 2007). The edge would have to run along the thing as fast as that goes,
// through a film thinner than any cube; so the water next to a wall that moves away goes along with it instead. Molten metal,
// which wets nothing here, keeps its hole.
const BESIDE = 4.0;
fn stays_on(q: vec3i, c: u32) {
  let deep = -work[c].w;
  if ((P.base & 4u) == 0u || P.back <= 0.0 || deep > BESIDE || phi[c] > 2.0 || phi[c] < -6.0 || goes[c].w < 0.5) { return; }
  var n = vec3f(0.0);
  for (var k = 0; k < 3; k++) { n += (work[at(within(q - axis(k)))].w - work[at(within(q + axis(k)))].w) * vec3f(axis(k)); }
  if (dot(n, n) < 1e-6) { return; }
  n = normalize(n);
  let o = q - vec3i(round(n * (deep + 0.8)));
  // On what is round. From an edge or from a flat side it comes off.
  if (!walled(o) || work[at(o)].z < 0.5) { return; }
  let ride = goes[at(o)].xyz;
  let v = goes[c].xyz;
  let leaves = clamp(dot(v - ride, n), 0.0, 2.0 * length(ride));
  goes[c] = vec4f(v - clamp(BESIDE - deep, 0.0, 1.0) * leaves * n, goes[c].w);
}
// The unseen wall above the rim of a cup is said to be this deep everywhere, and holds nothing.
fn seen(q: vec3i) -> bool { return walled(q) && work[at(q)].w < 8.5; }
// The edge clings to a wall, as hard as the angles for creeping on and for drawing back are apart: what is too weak to move
// it does not. The pressure has to know of that, so it comes before it, against what the last step says is going to push. On
// the bench `may` does the same.
fn clings(q: vec3i, c: u32) {
  if (P.back == P.on || abs(phi[c]) > 2.5 || goes[c].w < 0.5) { return; }
  let next_ = vec3f(vec3<bool>(seen(q - X) || seen(q + X), seen(q - Y) || seen(q + Y), seen(q - Z) || seen(q + Z)));
  if (all(next_ == vec3f(0.0))) { return; }
  let sides = next_.yzx + next_.zxy;
  // Against a wall that moves it clings to that.
  var ride = vec4f(0.0);
  if ((P.base & 4u) != 0u) {
    for (var k = 0; k < 6; k++) {
      let o = q + select(-1, 1, k > 2) * axis(k % 3);
      if (walled(o)) { ride += vec4f(goes[at(o)].xyz, 1.0); }
    }
    ride /= max(ride.w, 1.0);
  }
  var v = goes[c].xyz;
  for (var k = 0; k < 3; k++) {
    let o = q - axis(k);
    let e = at(within(o));
    let far = 0.5 * (phi[c] + phi[e]);
    if (dot(sides, vec3f(axis(k))) == 0.0 || outside(o) || work[e].w > 0.0 || goes[e].w < 0.5 || abs(far) >= 1.5) { continue; }
    // It pulls across the edge, so each face gets its part of it by which way the edge runs: the same everywhere would hold
    // more where the edge runs aslant, and drops would get corners. A little is left for all, which calms the surface.
    let ahead = was[c] - was[e];
    var way = ahead * ahead;
    for (var j = 0; j < 3; j++) {
      if (j == k || dot(next_, vec3f(axis(j))) > 0.0) { continue; }
      let r = 0.25 * (old(q + axis(j)) - old(q - axis(j)) + old(o + axis(j)) - old(o - axis(j)));
      way += r * r;
    }
    let part = max(abs(ahead) / sqrt(max(way, 1e-6)), 0.3);
    let grip = 0.5 * abs(P.back - P.on) * P.pull * dot(sides, vec3f(axis(k))) * smoothstep(1.5, 1.0, abs(far)) * part;
    let goes_on = dot(v - ride.xyz, vec3f(axis(k))) + pushed(c, e) + select(0.0, work[c].x, k == 2);
    v -= clamp(goes_on, -grip, grip) * vec3f(axis(k));
  }
  goes[c] = vec4f(v, goes[c].w);
}
// Inside something else the distance goes on as below the floor. A pass of its own, so that it is as new as what the melt
// next to it does: coming one step late it would feed every swing of the melt.
@compute @workgroup_size(4, 4, 4)
fn in_walls(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= P.n)) { return; }
  let q = vec3i(id);
  let c = at(q);
  let deep = work[c].w;
  if (deep <= 0.0) { clings(q, c); stays_on(q, c); return; }
  phi[c] = BAND + 3.0;
  if (deep > 3.5) { return; }
  var g: vec3f;
  for (var k = 0; k < 3; k++) { g += 0.5 * (work[at(within(q + axis(k)))].w - work[at(within(q - axis(k)))].w) * vec3f(axis(k)); }
  // Under an edge two faces are as near. The dry one counts: a sharp edge holds a melt back, and what goes on through the
  // edge from the wet one would come out beside it and draw the melt there.
  if (length(g) < 0.85) {
    var most = -1e9;
    var way = vec3f(0.0);
    for (var k = 0; k < 6; k++) {
      let to_ = select(-1, 1, k > 2) * axis(k % 3);
      let slope = dot(g, vec3f(to_));
      let free = work[at(within(q - to_))].w <= 0.0;
      // A plate as thin as a cube is free on both sides.
      if (!free || (slope < 0.2 && work[at(within(q + to_))].w > 0.0)) { continue; }
      let there = just_now(q - to_);
      if (there > most) { most = there; way = vec3f(to_); }
    }
    if (most > -1e9) { g = way; }
  }
  let l = abs(g);
  let all_ = l.x + l.y + l.z;
  if (all_ < 1e-3) { return; }
  var sum = 0.0;
  for (var k = 0; k < 3; k++) { sum += l[k] * just_now(q - i32(sign(g[k])) * axis(k)); }
  // How steeply it grows away from the wall, one cube in front of it. Right on it would be better, but reckoning that from
  // how it bends feeds every swing of the melt.
  let n = normalize(g);
  let from_ = vec3f(q) - n * (deep + 0.5);
  let one = between(from_);
  let two = between(from_ - n);
  let three = between(from_ - 2.0 * n);
  let bent = clamp(2.0 * two - one - three, -BEND, BEND);
  var before = 0.0;
  for (var k = 0; k < 3; k++) { before += l[k] * old(q - i32(sign(g[k])) * axis(k)); }
  let lean_was = (before - work[c].x * all_) / length(g);
  let lean = mix(lean_was, clamp(two - one + bent, P.on, P.back), 0.02);
  phi[c] = clamp((sum - clamp(lean, P.on, P.back) * length(g)) / all_, -1e3, BAND + 3.0);
}

// How far a stiff cube is from where it is stuck.
fn links(q: vec3i, c: u32) -> u32 {
  let here = phi[c];
  if (here > BAND || work[c].w > 0.0 || goes[c].w >= 0.5) { return LOOSE; }
  // It stands once its lower side is down, which the middle of a cube knows; a thin crust always does.
  if (here < 0.0 && (here < -0.4 || phi[at(within(q + Z))] > here)) {
    if (((P.base & 1u) != 0u && q.z == 0) || (q.z > 0 && work[at(q - Z)].w > 0.0)) { return 0u; }
  }
  var least = LOOSE;
  var close = here;
  for (var k = 0; k < 6; k++) {
    let o = q + select(-1, 1, k > 2) * axis(k % 3);
    if (outside(o)) { continue; }
    let e = at(o);
    if (here < 0.0) {
      if (stiff(e)) { least = min(least, atomicLoad(&chain[e]) + 1u); }
    } else if (phi[e] < close) {
      close = phi[e];
      least = atomicLoad(&chain[e]);
    }
  }
  return min(least, LOOSE);
}
// How much the surface bends: 2 / r for a ball of r cubes. And what hangs together.
@compute @workgroup_size(4, 4, 4)
fn bend(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= P.n)) { return; }
  let q = vec3i(id);
  let c = at(q);
  // Weight and pressure have to know the same surface. A cube that was dry before this step and got only the pressure gave
  // the melt a kick, and a level surface right at the middles of the cubes never came to rest.
  if (work[c].w <= 0.0 && q.z > 0 && min(phi[c], phi[at(q - Z)]) < 0.0) { goes[c].z += work[c].x; }
  atomicStore(&chain[c], links(q, c));
  if (abs(phi[c]) > 2.0) { return; }
  let f = phi[c];
  let xm = now(q - X); let xp = now(q + X);
  let ym = now(q - Y); let yp = now(q + Y);
  let zm = now(q - Z); let zp = now(q + Z);
  let d = 0.5 * vec3f(xp - xm, yp - ym, zp - zm);
  let s = vec3f(xp + xm, yp + ym, zp + zm) - 2.0 * f;
  let xy = 0.25 * (now(q + X + Y) - now(q + X - Y) - now(q - X + Y) + now(q - X - Y));
  let xz = 0.25 * (now(q + X + Z) - now(q + X - Z) - now(q - X + Z) + now(q - X - Z));
  let yz = 0.25 * (now(q + Y + Z) - now(q + Y - Z) - now(q - Y + Z) + now(q - Y - Z));
  let g = max(dot(d, d), 1e-6);
  let k = (d.x * d.x * (s.y + s.z) + d.y * d.y * (s.x + s.z) + d.z * d.z * (s.x + s.y)
    - 2.0 * (d.x * d.y * xy + d.x * d.z * xz + d.y * d.z * yz)) / (g * sqrt(g));
  work[c].z = clamp(k, -1.0, 1.0);
}
// Pressure right under the surface between a wet place and a dry one, and how far away it is from the wet one. The skin of
// the solid piece presses on nothing: its shape is held from inside.
fn skin(wet: u32, dry: u32) -> vec2f {
  let t = clamp(phi[wet] / (phi[wet] - phi[dry]), 0.02, 1.0);
  return vec2f(select(P.pull * mix(work[wet].z, work[dry].z, t), 0.0, goes[wet].w < 0.5), t);
}
// Whether the edge on the floor holds the melt back like a wall: it lets go only where the melt pushes, or pulls, the way
// the surface leans.
fn holds_back(q: vec3i, c: u32) -> bool {
  if (q.z > 0 || (P.base & 1u) == 0u || goes[c].w < 0.5) { return false; }
  var push = 0.0;
  var edge = false;
  for (var k = 0; k < 4; k++) {
    let o = q + select(-1, 1, k > 1) * select(X, Y, (k & 1) == 1);
    if (outside(o) || phi[at(o)] < 0.0) { continue; }
    push += press[c] - skin(c, at(o)).x;
    edge = true;
  }
  let lean = floor_now(c);
  return edge && abs(push) < P.pull && !select(lean >= P.back, lean <= P.on, push > 0.0);
}
fn shut(c: u32) -> bool { return c < P.n.x * P.n.y && atomicLoad(&note[EDGE + P.n.x * P.n.y + c]) != 0u; }
@compute @workgroup_size(4, 4, 4)
fn aim(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= P.n)) { return; }
  let q = vec3i(id);
  let c = at(q);
  let fixed = stays();
  if (phi[c] >= 0.0 || wall(q, fixed)) { work[c].y = 0.0; press[c] = 0.0; return; }
  // Where the last step ended is a good place to begin.
  press[c] = clamp(sound(press[c], 0.0), -4.0, 4.0);
  let low = goes[c].xyz;
  let held = holds_back(q, c);
  if (q.z == 0) { atomicStore(&note[EDGE + P.n.x * P.n.y + c], u32(held)); }
  var sum = 0.0;
  var gone = 0.0;
  for (var k = 0; k < 3; k++) {
    for (var s = -1; s <= 1; s += 2) {
      let o = q + s * axis(k);
      if (wall(o, fixed)) {
        // One that moves pushes the melt or draws it along.
        if ((P.base & 4u) != 0u && walled(o)) { gone += f32(s) * goes[at(q + max(s, 0) * axis(k))][k]; }
        continue;
      }
      let e = at(o);
      if (held && k < 2 && phi[e] >= 0.0) { continue; }
      gone += f32(s) * select(low[k], goes[e][k], s > 0);
      if (phi[e] < 0.0) { sum += 1.0; continue; }
      let i = skin(c, e);
      sum += 1.0 / i.y;
      gone -= i.x / i.y;
    }
  }
  // A single cube of melt shut in by solid has nowhere to go.
  work[c].x = select(-gone, 0.0, sum == 0.0);
  work[c].y = 1.0 / max(sum, 1.0);
}

// Share of a cube that is filled, and by how much it changes when the surface moves out by one cube.
fn filled(q: vec3i) -> vec2f {
  let d = 0.5 * vec3f(now(q + X) - now(q - X), now(q + Y) - now(q - Y), now(q + Z) - now(q - Z));
  let w = max((abs(d.x) + abs(d.y) + abs(d.z)) / max(length(d), 1e-3), 1.0);
  let f = 0.5 - phi[at(q)] / w;
  return vec2f(clamp(f, 0.0, 1.0), select(0.0, 1.0 / w, f > 0.0 && f < 1.0));
}
fn slope(q: vec3i) -> vec3f {
  return vec3f(now(q + X) - now(q - X), now(q + Y) - now(q - Y), now(q + Z) - now(q - Z));
}
// How much of the line where the surfaces of melt and loose solid meet passes the face between these two cubes.
fn seam(q: vec3i, o: vec3i) -> f32 {
  let c = at(q);
  let e = at(o);
  let middle = 0.5 * (phi[c] + phi[e]);
  if (abs(middle) >= 1.5 || work[c].w > 0.0 || work[e].w > 0.0) { return 0.0; }
  let cold = vec2<bool>(goes[c].w < 0.5, goes[e].w < 0.5);
  if (cold.x == cold.y || stuck(select(e, c, cold.x))) { return 0.0; }
  return (1.0 + cos(PI * middle / 1.5)) / 3.0;
}
// How the edge on the ground pulls at the melt: along the surface, down to where both meet.
fn ground(q: vec3i) -> vec3f {
  if (!((q.z == 0 && (P.base & 1u) != 0u) || (q.z > 0 && work[at(q - Z)].w > 0.0))) { return vec3f(0.0); }
  var n = 0.5 * slope(q) + vec3f(0.0, 0.0, 1e-6);
  if (q.z == 0) { n.z = clamp(floor_now(at(q)), P.on, P.back); }
  n = normalize(n);
  let flat_ = length(n.xy);
  // Along the ground, from the edge.
  let far = (phi[at(q)] - 0.5 * n.z) / max(flat_, 0.3);
  if (abs(far) >= 1.5) { return vec3f(0.0); }
  return P.pull * vec3f(n.z * n.xy / max(flat_, 1e-3), -flat_) * (1.0 + cos(PI * far / 1.5)) / 3.0;
}
const PI = 3.14159265;
const FINE = 16384.0;
const FINER = 1048576.0;
const PARTS = 1024.0;
// Of whole cubes there are so many that their sum needs coarser parts from 262,144 on.
fn fine() -> f32 { return FINE / f32(1u + P.count / 262144u); }
// Whatever will go at the speed of the piece gives it the speed that it would have had alone, also where the piece ends in
// the air: so no push gets lost between the two. Only the difference, which keeps more digits.
fn gives(k: u32, c: u32, speed: f32, share: f32) {
  let more = clamp(share * (speed - told(PIECE + k)), -0.1, 0.1);
  atomicAdd(&note[DRIFT + k], bitcast<u32>(i32(round(more * FINER))));
  atomicAdd(&note[FACES + k], u32(share * PARTS));
  atomicAdd(&note[KEPT + k], bitcast<u32>(i32(round(share * press[P.count + 3u * c + k] * FINER))));
}
@compute @workgroup_size(4, 4, 4)
fn turn(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= P.n)) { return; }
  let q = vec3i(id);
  let c = at(q);
  let here = phi[c];
  if (here > BAND || work[c].w > 0.0) { return; }
  let fixed = stays();
  let heat = goes[c].w;
  let solid = here < 0.0 && heat < 0.5;
  // Along the line where they meet the surface pulls at the loose piece with what it does not do to the melt: nothing
  // pushes itself. Only the ground takes its share.
  var force = vec3f(0.0);
  var pull = vec3f(0.0);
  if (!fixed && abs(here) < 3.0) {
    var line = 0.0;
    for (var k = 0; k < 3; k++) {
      let o = q - axis(k);
      if (outside(o)) { continue; }
      let long = seam(q, o);
      if (long == 0.0) { continue; }
      line += long;
      // Along the surface, away from the solid.
      let n = normalize(slope(q) + slope(o) + vec3f(0.0, 0.0, 1e-6));
      let away = select(-1.0, 1.0, heat >= 0.5) * vec3f(axis(k));
      let along = away - n * dot(n, away);
      pull += long * P.pull * along / max(length(along), 0.1);
    }
    if (line > 0.0) { atomicAdd(&note[LINE], u32(line * PARTS)); }
    if (!solid) { force = ground(q); }
  }
  let still = solid && stuck(c);
  if (!((solid && fixed) || still)) {
    var u = array<f32, 3>(goes[c].x, goes[c].y, goes[c].z);
    for (var k = 0; k < 3; k++) {
      let o = q - axis(k);
      if (wall(o, fixed)) { continue; }
      let e = at(o);
      if (here < 0.0 && phi[e] < 0.0) {
        u[k] -= press[c] - press[e];
        if (solid || goes[e].w < 0.5) { gives(u32(k), c, u[k], 1.0); }
      } else if (here < 0.0) {
        let i = skin(c, e);
        force[k] -= i.x;
        if (k < 2 && shut(c)) { u[k] = 0.0; continue; }
        u[k] -= (press[c] - i.x) / i.y;
        if (solid) { gives(u32(k), c, u[k], i.y); }
      } else if (phi[e] < 0.0) {
        let i = skin(e, c);
        force[k] += i.x;
        if (k < 2 && shut(e)) { u[k] = 0.0; continue; }
        u[k] -= (i.x - press[e]) / i.y;
        if (goes[e].w < 0.5) { gives(u32(k), c, u[k], i.y); }
      }
    }
    let v = clamp(vec3f(sound(u[0], 0.0), sound(u[1], 0.0), sound(u[2], 0.0)), vec3f(-0.7), vec3f(0.7));
    goes[c] = vec4f(v, heat);
    if (here < 0.0 && !solid) {
      atomicMax(&note[TOP], u32(1e6 * length(v)));
      atomicAdd(&note[PACE], u32(fine() * length(v) + 0.5));
    }
  }
  // Of what the ground carries nobody can tell what is left for the piece: up and down the pull is summed along the line.
  if ((P.base & 1u) != 0u) { force.z = pull.z; }
  if (any(force != vec3f(0.0))) {
    for (var k = 0u; k < 3u; k++) { atomicAdd(&note[FORCE + k], bitcast<u32>(i32(round(force[k] * FINER)))); }
  }
  if (any(pull != vec3f(0.0))) {
    for (var k = 0u; k < 2u; k++) { atomicAdd(&note[PULL + k], bitcast<u32>(i32(round(pull[k] * FINER)))); }
  }
  if (solid && !still) {
    // The loose piece stays once any of it touches the crust.
    for (var k = 0; k < 6; k++) {
      let o = q + select(-1, 1, k > 2) * axis(k % 3);
      if (!outside(o) && stiff(at(o)) && stuck(at(o))) { atomicAdd(&note[STANDS], 1u); break; }
    }
  }
  if (P.sinks > 0.0 && here < 0.0 && q.z > 0) {
    let foot = at(q - Z);
    let ground_ = select(work[at(q - 2 * Z * select(0, 1, q.z > 1))].w > 0.0, (P.base & 1u) != 0u, q.z == 1);
    if (ground_ && phi[foot] < 0.0 && work[foot].w <= 0.0 && (solid || (!outside(q + Z) && stiff(at(q + Z))))) {
      atomicAdd(&note[LAYER], u32(clamp(heat, 0.0, 1.0) * PARTS));
      atomicAdd(&note[COLUMNS], 1u);
    }
  }
  let f = filled(q);
  if (f.x > 0.0) {
    atomicAdd(&note[FULL], u32(f.x * fine()));
    atomicAdd(&note[MOLTEN], u32(f.x * clamp(heat, 0.0, 1.0) * fine()));
  }
  if (f.y > 0.0 && heat >= 0.5) {
    atomicAdd(&note[AREA], u32(f.y * FINE));
    atomicAdd(&note[MOVES], u32(f.y * min(abs(here - was[c]), 1.0) * FINER));
  }
}
fn tell(i: u32, v: f32) { atomicStore(&note[i], bitcast<u32>(v)); }
fn taken(i: u32) -> u32 { return atomicExchange(&note[i], 0u); }
@compute @workgroup_size(1)
fn count() {
  let full = f32(taken(FULL)) / fine();
  let area = f32(taken(AREA)) / FINE;
  let molten = f32(taken(MOLTEN)) / fine();
  let share = molten / max(full, 1.0);
  tell(FILLED, full);
  tell(SURFACE, area);
  tell(SHARE, share);
  tell(MEAN, f32(taken(PACE)) / fine() / max(molten, 1.0));
  tell(WAVES, f32(taken(MOVES)) / FINER / max(area, 1.0));
  tell(FAST, 1e-6 * f32(taken(TOP)));
  tell(SHIFT, clamp((full - P.full * (1.0 + P.swell * share)) / max(area, 1.0), -0.01, 0.01));
  let stands = taken(STANDS) > 0u || (P.base & 2u) != 0u;
  tell(FIXED, select(0.0, 1.0, stands));
  // It cannot pull harder than along all of that line, whose length is only known roughly.
  let most = 1.5 * P.pull * f32(taken(LINE)) / PARTS;
  for (var k = 0u; k < 3u; k++) {
    let mass = f32(taken(FACES + k)) / PARTS;
    var force = f32(bitcast<i32>(taken(FORCE + k))) / FINER;
    if (k < 2u) {
      // What is left over of the forces on a whole puddle is too much for a crumb: it gets what pulls at it alone.
      let near = f32(bitcast<i32>(taken(PULL + k))) / FINER;
      if ((P.base & 1u) != 0u) { force = mix(near, force, clamp((mass - 100.0) / 300.0, 0.0, 1.0)); }
    }
    force = clamp(force, -most, most);
    let drift = f32(bitcast<i32>(taken(DRIFT + k)) - bitcast<i32>(taken(KEPT + k))) / FINER;
    let whole = told(PIECE + k) + drift / max(mass, 1.0);
    tell(RIGID + k, whole);
    let still = stands || mass == 0.0;
    // A crumb is not thrown about by what is not known better than to one cube. What pulls comes in before the pressure is
    // balanced again: added here, it would press melt out of a thin film that has nowhere to go.
    var next = clamp(told(PIECE + k) + drift / max(mass, 8.0), -0.6, 0.6);
    if (k < 2u) { next /= 1.0 + P.drags; }
    if (k == 2u) {
      let columns = f32(taken(COLUMNS));
      let layer = f32(taken(LAYER)) / PARTS / max(columns, 1.0);
      var carry = 0.0;
      if (columns > 0.0 && !still) {
        // Faster if more of it is molten, and slower if less.
        let falls = -P.sinks * min(2.0 * layer, 3.0);
        carry = clamp(told(CARRY) + 0.3 * (falls - next), 0.0, 0.1);
        next = max(next, falls);
      }
      tell(CARRY, carry);
    }
    tell(PIECE + k, select(next, 0.0, still));
    let debt = told(DEBT + k) + force - told(OUTSIDE + k) * max(mass, 8.0);
    tell(DEBT + k, select(debt, 0.0, still));
    tell(OUTSIDE + k, select((force + clamp(debt, -most, most)) / max(mass, 8.0), 0.0, still));
  }
}
// The loose piece goes on as a whole. What touches it goes along, and so does the empty space around it, except where that
// borders on melt.
@compute @workgroup_size(4, 4, 4)
fn hold(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= P.n)) { return; }
  let q = vec3i(id);
  let c = at(q);
  let inner = P.count + 3u * c;
  if (phi[c] > BAND || work[c].w > 0.0) {
    for (var k = 0u; k < 3u; k++) { press[inner + k] = 0.0; }
    return;
  }
  let fixed = stays();
  let own = goes[c].w < 0.5;
  let still = own && stuck(c);
  var u = array<f32, 3>(goes[c].x, goes[c].y, goes[c].z);
  var any_ = false;
  for (var k = 0; k < 3; k++) {
    let o = q - axis(k);
    let i = inner + u32(k);
    let kept = press[i];
    press[i] = 0.0;
    if (!own && (outside(o) || work[at(o)].w > 0.0)) { continue; }
    if (own && phi[c] >= 0.0 && !outside(o) && goes[at(o)].w >= 0.5) { continue; }
    if (still || (!outside(o) && stiff(at(o)) && stuck(at(o)))) { u[k] = 0.0; any_ = true; continue; }
    if (own || (!outside(o) && stiff(at(o)))) {
      if (!fixed && min(phi[c], phi[at(within(o))]) < 0.0) { press[i] = clamp(sound(kept + told(RIGID + u32(k)) - u[k], 0.0), -0.2, 0.2); }
      u[k] = told(PIECE + u32(k));
      any_ = true;
    }
  }
  if (any_) { goes[c] = vec4f(u[0], u[1], u[2], goes[c].w); }
}
