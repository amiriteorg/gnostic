// The air around things. What warms it makes it wider and so lighter, and it rises; cold air sinks. Nowhere is it taken for
// a fluid of one density: next to something that glows it is a quarter as heavy as in the room.
// What is kept of it is how much lighter it is than in the room, as a share, `b`. The pressure is the same everywhere but for
// traces, so that says how warm it is as well: room / (1 - b). Heat that comes in makes it wider by heat / (density, heat
// capacity and temperature of the room), and adds just as much to `b`: what was put in can be found again by adding it up.
// Speeds are metres per second and live on the lower faces of the cubes, everything else in their middles.
// `b` is kept in four parts, by whom it comes from: what warms itself has to be told from what others warm (give.wgsl).
struct Air {
  // Cubes in this round of the pressure, which are larger from round to round, and those of the air itself.
  n: vec3u, colour: u32,
  grid: vec3u, moves: u32,
  // Where this round and the next begin among the cubes and among the faces.
  from_: vec2u, next: vec2u,
  // Cubes of all rounds; whether a bench closes the lower end.
  all: u32, base: u32,
  // Seconds in a step, and in one of the parts in which warmth goes along.
  dt: f32, part: f32,
  // Cubes that a metre per second goes in both; how far warmth and speed spread in the air of the room, in cubes².
  carry: f32, carry_part: f32, warm: f32, rub: f32,
  lo: vec3f, h: f32,
  // Kelvin of the room; m/s in a step; how much closer the outside is in the next round than it seems; and by how much the
  // pressure of the last step has to be changed because this one is longer or shorter.
  room: f32, falls: f32, edge: f32, scale: f32,
  // How the air of the room wanders, which is never quite still, m/s, and how much faster that gets in this step.
  wind: vec2f, gust: vec2f,
}
// Where the middle of a body is, how fast it goes and how it turns: metres and seconds. The rest is for give.wgsl.
struct Move { mid: vec4f, speed: vec4f, turn: vec4f, rest: array<vec4f, 6> }
@group(0) @binding(0) var<uniform> A: Air;
@group(0) @binding(1) var<storage, read> went: array<vec4f>;
@group(0) @binding(2) var<storage, read_write> goes: array<vec4f>;
@group(0) @binding(3) var<storage, read> was: array<vec4f>;
@group(0) @binding(4) var<storage, read_write> is_: array<vec4f>;
// The pressure of every cube in every round, times the step and over the density of the room and the size of a cube, m/s;
// behind all of them what it has to balance. In between that place says how much wider the air gets, per second.
@group(0) @binding(5) var<storage, read_write> press: array<f32>;
// How readily air goes through the lower faces of every cube in every round.
@group(0) @binding(6) var<storage, read_write> face: array<vec4f>;
// Which part of the lower faces no body closes, and one more than the body that does.
@group(0) @binding(7) var<storage, read> open: array<vec4f>;
// How much wider the air in a cube gets for the heat of bodies, per second, in the same four parts; behind them the largest
// speed.
@group(0) @binding(8) var<storage, read_write> heats: array<atomic<i32>>;
@group(0) @binding(9) var<uniform> moves: array<Move, 25>;
// Speeds and `b` in one picture, as they were, and speeds as they are thought to become.
@group(1) @binding(0) var now: texture_3d<f32>;
@group(1) @binding(1) var then: texture_3d<f32>;
@group(1) @binding(2) var soft: sampler;
@group(1) @binding(3) var picture: texture_storage_3d<rgba16float, write>;

const X = vec3i(1, 0, 0);
const Y = vec3i(0, 1, 0);
const Z = vec3i(0, 0, 1);
const FINE = 1048576.0;
// No cube may give more than this to a neighbour at once.
const MOST = 0.083;
const DEAD = 1e30;
fn axis(k: i32) -> vec3i { return vec3i(vec3(k) == vec3(0, 1, 2)); }
fn along(v: vec3f, k: i32) -> f32 { return dot(v, vec3f(axis(k))); }
fn at(q: vec3i) -> u32 { let m = A.grid + 1u; return u32(q.x) + m.x * (u32(q.y) + m.y * u32(q.z)); }
fn cell(q: vec3i) -> u32 { return u32(q.x) + A.grid.x * (u32(q.y) + A.grid.y * u32(q.z)); }
fn outside(q: vec3i) -> bool { return any(q < vec3i(0)) || any(q >= vec3i(A.grid)); }
// Whether there is a lower face along this axis: the last cubes have an upper one as well.
fn there(q: vec3i, a: i32) -> bool { return all(q - axis(a) < vec3i(A.grid)); }
// How fast what closes a face goes through it.
fn drags(q: vec3i, a: i32, o: vec4f) -> f32 {
  if (A.moves == 0u || o.w < 1.0) { return 0.0; }
  let m = moves[u32(o.w) - 1u];
  let p = A.lo + (vec3f(q) + 0.5 - 0.5 * vec3f(axis(a))) * A.h;
  return along(m.speed.xyz + cross(m.turn.xyz, p - m.mid.xyz), a);
}

fn all_of(b: vec4f) -> f32 { return dot(b, vec4f(1.0)); }
fn thin(q: vec3i) -> f32 { return all_of(was[cell(q)]); }
// How much lighter it is beside a cube: outside is the room, and nothing goes through the bench.
fn light(q: vec3i, own: vec4f) -> vec4f {
  if (outside(q)) { return select(vec4f(0.0), own, q.z < 0 && A.base == 1u); }
  return was[cell(q)];
}
// As in drift.wgsl (Koren 1993).
fn through(b2: vec4f, b: vec4f, f: vec4f, f2: vec4f, s: f32) -> vec4f {
  let up = select(f, b, s >= 0.0);
  let down = select(b, f, s >= 0.0);
  let step = down - up;
  let flat = abs(step) < vec4f(1e-9);
  let r = (up - select(f2, b2, s >= 0.0)) / select(step, vec4f(1.0), flat);
  let k = max(vec4f(0.0), min(2.0 * r, min((1.0 + 2.0 * r) / 3.0, vec4f(2.0))));
  return up + 0.5 * k * (1.0 - min(abs(s), 1.0)) * select(step, vec4f(0.0), flat);
}
// How readily warmth spreads here, in cubes² in this part of a step: Sutherland, for what conducts better the warmer it is.
fn spreads(b: f32) -> f32 {
  let wide = 1.0 / (1.0 - b);
  let conducts = wide * sqrt(wide) * (A.room + 194.0) / (A.room * wide + 194.0);
  return min(A.warm * conducts * wide * wide, MOST);
}
// What has to change so that the sum of all parts stays between two bounds.
fn keep(b: vec4f, least: f32, most: f32) -> vec4f {
  let sum = all_of(b);
  return (clamp(sum, least, most) - sum) * abs(b) / max(all_of(abs(b)), 1e-9);
}
// Warmth goes along with the air, spreads in it, and comes from bodies.
@compute @workgroup_size(4, 4, 4)
fn carry(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= A.grid)) { return; }
  let q = vec3i(id);
  let c = cell(q);
  let own = was[c];
  let mine = all_of(own);
  let u = went[at(q)].xyz;
  let o = open[at(q)];
  var gain = vec4f(0.0);
  var heat = vec4f(0.0);
  var ways = 0.0;
  var around = vec4f(0.0);
  var least = mine;
  var most = mine;
  for (var a = 0; a < 3; a++) {
    let way = axis(a);
    let upper = at(q + way);
    let p = open[upper];
    let low = along(o.xyz, a);
    let high = along(p.xyz, a);
    let b1 = light(q - way, own);
    let f1 = light(q + way, own);
    around += b1 + f1;
    ways += low + high;
    if (low + high == 0.0) { continue; }
    let sides = vec2f(select(mine, all_of(b1), low > 0.0), select(mine, all_of(f1), high > 0.0));
    least = min(least, min(sides.x, sides.y));
    most = max(most, max(sides.x, sides.y));
    let b2 = light(q - 2 * way, b1);
    let f2 = light(q + 2 * way, f1);
    // Nothing goes farther than one cube at a time, even when it has become faster than anybody knew.
    let s = clamp(along(u, a) * A.carry_part, -1.0, 1.0);
    let t = clamp(along(went[upper].xyz, a) * A.carry_part, -1.0, 1.0);
    gain += low * s * through(b2, b1, own, f1, s) - high * t * through(b1, own, f1, f2, t);
    heat += low * spreads(0.5 * (all_of(b1) + mine)) * (b1 - own) + high * spreads(0.5 * (mine + all_of(f1))) * (f1 - own);
    // Where a body comes in the air makes room, but what is left is as warm as before.
    if (A.moves == 1u) { gain -= own * A.carry_part * ((1.0 - high) * drags(q + way, a, p) - (1.0 - low) * drags(q, a, o)); }
  }
  if (ways == 0.0) {
    // In what is solid it goes on as around it, for those who look between the cubes.
    is_[c] = around / 6.0;
    press[A.all + c] = 0.0;
    return;
  }
  // By moving and spreading alone no air gets warmer or colder than all around it. Where the pressure has left more air coming
  // in than going out it would.
  let moved = keep(own + gain + heat, least, most);
  for (var k = 0u; k < 4u; k++) {
    let given = f32(atomicLoad(&heats[4u * c + k])) / FINE * A.part;
    heat += given * vec4f(vec4(k) == vec4(0u, 1u, 2u, 3u));
  }
  let next = own + gain + heat + moved;
  is_[c] = next + keep(next, -0.7, 0.88);
  press[A.all + c] = all_of(heat) / A.part;
}
// Speed along one axis at any place, counted in cubes from the corner.
fn one(p: vec3f, a: i32) -> f32 {
  return along(textureSampleLevel(now, soft, (p + 0.5 * vec3f(axis(a))) / vec3f(A.grid + 1u), 0.0).xyz, a);
}
fn speed(p: vec3f) -> vec3f { return vec3f(one(p, 0), one(p, 1), one(p, 2)); }
// The air rubs on itself and on bodies, which blurs its speeds. Looking between the cubes does that along all three axes at
// once, and leaves no ripples from cube to cube, as differences would do in steps this long. It has to be done before they are
// carried along: where a ripple comes a cube farther in one step, both together would make it grow.
@compute @workgroup_size(4, 4, 4)
fn rub(@builtin(global_invocation_id) id: vec3u) {
  if (any(id > A.grid)) { return; }
  let q = vec3i(id);
  let c = at(q);
  let o = open[c];
  let old = textureLoad(now, q, 0);
  let wide = 1.0 / (1.0 - old.w);
  let thick = min(A.rub * wide * wide * sqrt(wide) * (A.room + 110.4) / (A.room * wide + 110.4), 0.25);
  var more = -old.xyz;
  for (var k = 0u; k < 8u; k++) {
    let way = 2.0 * vec3f(vec3u(k & 1u, (k >> 1u) & 1u, k >> 2u)) - 1.0;
    more += 0.125 * textureSampleLevel(now, soft, (vec3f(q) + 0.5 + 2.0 * thick * way) / vec3f(A.grid + 1u), 0.0).xyz;
  }
  // The bench lies half a cube under the lowest speeds.
  if (q.z == 0 && A.base == 1u) { more -= 2.0 * thick * vec3f(old.xy, 0.0); }
  // What closes a face goes on as it does.
  more *= vec3f(o.xyz > vec3f(0.0));
  goes[c] = vec4f(went[c].xyz + more, 0.0);
  textureStore(picture, q, vec4f(old.xyz + more, old.w));
}
// From where the air came in one step, in cubes.
fn way_of(p: vec3f) -> vec3f { return A.carry * speed(p - 0.5 * A.carry * speed(p)); }
// Air from outside comes straight in, and brings no other speed along than that of the room.
fn known(p: vec3f, a: i32) -> f32 {
  let past = max(-p, p - vec3f(A.grid)) * (1.0 - vec3f(axis(a)));
  return 1.0 - clamp(max(past.x, max(past.y, past.z)), 0.0, 1.0);
}
// Every speed is carried along by all of them. First straight on.
@compute @workgroup_size(4, 4, 4)
fn guess(@builtin(global_invocation_id) id: vec3u) {
  if (any(id > A.grid)) { return; }
  var u: vec3f;
  for (var a = 0; a < 3; a++) {
    let p = vec3f(id) + 0.5 - 0.5 * vec3f(axis(a));
    let from_ = p - way_of(p);
    u += mix(along(vec3f(A.wind, 0.0), a), one(from_, a), known(from_, a)) * vec3f(axis(a));
  }
  textureStore(picture, id, vec4f(u, 0.0));
}
// Then the same way back: by half of what has got lost on both ways the first guess was wrong (Selle and others 2008). And
// what is lighter is lifted.
@compute @workgroup_size(4, 4, 4)
fn mend(@builtin(global_invocation_id) id: vec3u) {
  if (any(id > A.grid)) { return; }
  let q = vec3i(id);
  let top = vec3i(A.grid);
  let c = at(q);
  let o = open[c];
  let old = textureLoad(now, q, 0);
  let size = vec3f(A.grid + 1u);
  var u: vec3f;
  for (var a = 0; a < 3; a++) {
    if (!there(q, a)) { continue; }
    let e = vec3f(axis(a));
    if (dot(o.xyz, e) == 0.0) { u += drags(q, a, o) * e; continue; }
    let p = vec3f(q) + 0.5 - 0.5 * e;
    let d = way_of(p);
    let first = along(textureLoad(then, q, 0).xyz, a);
    let back = along(textureSampleLevel(then, soft, (p + d + 0.5 * e) / size, 0.0).xyz, a);
    // No new highs and lows.
    let corner = vec3i(floor(p - d + 0.5 * e - 0.5));
    var least = 1e9;
    var most = -1e9;
    for (var i = 0; i < 8; i++) {
      let v = along(textureLoad(now, clamp(corner + vec3i(i & 1, (i >> 1u) & 1, i >> 2u), vec3i(0), top), 0).xyz, a);
      least = min(least, v);
      most = max(most, v);
    }
    let here = along(old.xyz, a);
    // The picture is rounded; what it says of the change is not added up with what it rounds away.
    var v = along(went[c].xyz, a) + clamp(first + 0.5 * (here - back), least, most) - here;
    let low = q - axis(a);
    var b = 0.0;
    if (!outside(q)) { b += thin(q); }
    if (!outside(low)) { b += thin(low); }
    if (!outside(q) && !outside(low)) { b *= 0.5; }
    v += along(vec3f(A.gust, A.falls * b / (1.0 - b)), a);
    // What comes in was at rest in the room, and the pressure at the border is lower by what made it that fast.
    let by = along(vec3f(A.wind, 0.0), a);
    if ((outside(low) && v > by) || (outside(q) && v < by)) { v = by + (v - by) / (1.0 + 0.5 * abs(v - by) * A.carry); }
    u += v * e;
  }
  goes[c] = vec4f(u, 0.0);
}

// What the pressure has to balance, and how readily it moves the air through every face.
@compute @workgroup_size(4, 4, 4)
fn aim(@builtin(global_invocation_id) id: vec3u) {
  if (any(id > A.grid)) { return; }
  let q = vec3i(id);
  let i = at(q);
  let o = open[i];
  let within = !outside(q);
  var mine = 0.0;
  if (within) { mine = thin(q); }
  var light_: vec3f;
  var gone = 0.0;
  var ways = 0.0;
  for (var a = 0; a < 3; a++) {
    let way = axis(a);
    let e = vec3f(way);
    let low = dot(o.xyz, e);
    if (there(q, a) && low > 0.0) {
      var b = mine;
      if (!outside(q - way)) {
        b = thin(q - way);
        if (within) { b = 0.5 * (b + mine); }
      }
      light_ += low / (1.0 - b) * e;
    }
    if (!within) { continue; }
    let p = open[at(q + way)];
    let high = dot(p.xyz, e);
    ways += low + high;
    gone += high * dot(goes[at(q + way)].xyz, e) - low * dot(goes[i].xyz, e);
    if (A.moves == 1u) { gone += (1.0 - high) * drags(q + way, a, p) - (1.0 - low) * drags(q, a, o); }
  }
  face[i] = vec4f(light_, 0.0);
  if (within) {
    let c = cell(q);
    press[A.all + c] = select(DEAD, gone - press[A.all + c] * A.h, ways > 0.0);
    press[c] *= A.scale;
  }
}
fn cube(q: vec3i) -> u32 { return A.from_.x + u32(q.x) + A.n.x * (u32(q.y) + A.n.y * u32(q.z)); }
fn lower(q: vec3i) -> u32 { let m = A.n + 1u; return A.from_.y + u32(q.x) + m.x * (u32(q.y) + m.y * u32(q.z)); }
fn beside(q: vec3i) -> f32 {
  if (any(q < vec3i(0)) || any(q >= vec3i(A.n))) { return 0.0; }
  return press[cube(q)];
}
// What the neighbours of a cube press together, and how much all of its faces let through.
fn pushes(q: vec3i) -> vec2f {
  let low = face[lower(q)].xyz;
  let high = vec3f(face[lower(q + X)].x, face[lower(q + Y)].y, face[lower(q + Z)].z);
  let sum = dot(low, vec3f(beside(q - X), beside(q - Y), beside(q - Z))) + dot(high, vec3f(beside(q + X), beside(q + Y), beside(q + Z)));
  return vec2f(sum, dot(low + high, vec3f(1.0)));
}
// Every other cube at a time gets the pressure that balances it. Larger and larger cubes do the same for what is left: that
// way the top hears of the bottom at once.
@compute @workgroup_size(4, 4, 4)
fn relax(@builtin(global_invocation_id) id: vec3u) {
  let q = vec3i(vec3u(2u * id.x + ((id.y + id.z + A.colour) & 1u), id.yz));
  if (any(q >= vec3i(A.n))) { return; }
  let c = cube(q);
  let want = press[A.all + c];
  if (want == DEAD) { return; }
  let p = pushes(q);
  if (p.y > 0.0) { press[c] = (p.x - want) / p.y; }
}
// Eight cubes make one that is twice as wide. A wall may run through the middle of that, and then its halves must not hear of
// each other. So the wide cube stands for its upper half, and a cube below the wall goes with the wide one below.
// How open the lower and the upper faces of a cube are, next to its widest: what is open by a quarter of that joins it with the
// one beside it well enough, and only a wall without holes parts them. In a bore that is narrower than a cube every face is
// nearly closed, and it is no wall for that.
struct Lets { low: vec3f, high: vec3f }
fn lets(q: vec3i) -> Lets {
  let low = face[lower(q)].xyz;
  let high = vec3f(face[lower(q + X)].x, face[lower(q + Y)].y, face[lower(q + Z)].z);
  let m = max(low, high);
  let k = 4.0 / max(max(m.x, max(m.y, m.z)), 1e-12);
  return Lets(min(k * low, vec3f(1.0)), min(k * high, vec3f(1.0)));
}
fn even(q: vec3i) -> vec3<bool> { return (q & vec3i(1)) == vec3i(0); }
// Whether a cube goes with its own wide one, along every axis.
@compute @workgroup_size(4, 4, 4)
fn part_(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= A.n)) { return; }
  let q = vec3i(id);
  let l = lets(q);
  let w = select(vec3u(1u), vec3u(0u), even(q) & (q > vec3i(0)) & ((1.0 - l.high) * l.low > vec3f(0.5)));
  face[lower(q)].w = f32(w.x | (w.y << 1u) | (w.z << 2u));
}
fn stays(q: vec3i) -> vec3f {
  let w = u32(face[lower(q)].w);
  return vec3f(vec3u(w, w >> 1u, w >> 2u) & vec3u(1u));
}
fn within(q: vec3i) -> bool { return all(q >= vec3i(0)) && all(q < vec3i(A.n)); }
// The faces of cubes twice as wide: all that lies between what goes with one and what goes with the other. Around the edge of
// a wall a cube may go another way than the one beside it; the air between them then joins both wide cubes.
@compute @workgroup_size(4, 4, 4)
fn merge(@builtin(global_invocation_id) id: vec3u) {
  let n = vec3i(A.n / 2u);
  let q = vec3i(id);
  if (any(q > n)) { return; }
  var f: vec3f;
  for (var a = 0; a < 3; a++) {
    let way = axis(a);
    if (any(q - way >= n)) { continue; }
    let side = axis((a + 1) % 3);
    let up = axis((a + 2) % 3);
    var sum = 0.0;
    for (var i = 0; i < 9; i++) {
      let o = (i % 3) * side + (i / 3) * up;
      let c = 2 * q + o;
      if (any(c - way >= vec3i(A.n))) { continue; }
      // How much of the cubes before the face, behind it and behind the next one goes this way.
      var w = vec3f(0.0);
      var there_ = vec3f(0.0);
      for (var k = 0; k < 3; k++) {
        let b = c + (k - 1) * way;
        if (!within(b)) { continue; }
        let s = stays(b);
        let t = select(s, 1.0 - s, o == vec3i(2));
        let e = vec3f(vec3(k) == vec3(0, 1, 2));
        w += t[(a + 1) % 3] * t[(a + 2) % 3] * e;
        there_ += e;
      }
      var own = 1.0;
      if (there_.y > 0.0) { own = along(stays(c), a); }
      // The border lies before the cube, or behind it where that goes with those before.
      if (own > 0.0) {
        sum += along(face[lower(c)].xyz, a) * (w.x + w.y) / max(there_.x + there_.y, 1.0);
      } else {
        sum += along(face[lower(c + way)].xyz, a) * (w.y + w.z) / max(there_.y + there_.z, 1.0);
      }
      if (w.y == 0.0) { continue; }
      for (var k = 0; k < 4; k++) {
        let to = select(side, up, k > 1);
        let b = c + (2 * (k & 1) - 1) * to;
        if (!within(b)) { continue; }
        if (along(stays(b), a) != own) { sum += 0.5 * dot(face[lower(max(b, c))].xyz, vec3f(to)); }
      }
    }
    let k = dot(q, way);
    f += sum / 16.0 * select(1.0, A.edge, k == 0 || k == dot(n, way)) * vec3f(way);
  }
  let m = vec3u(n) + 1u;
  face[A.next.y + id.x + m.x * (id.y + m.y * id.z)] = vec4f(f, 0.0);
}
// What is still out of balance, for them.
@compute @workgroup_size(4, 4, 4)
fn ask(@builtin(global_invocation_id) id: vec3u) {
  let n = A.n / 2u;
  if (any(id >= n)) { return; }
  var sum = 0.0;
  var live = false;
  for (var i = 0; i < 27; i++) {
    let o = vec3i(i % 3, i / 3 % 3, i / 9);
    let q = 2 * vec3i(id) + o;
    if (any(q >= vec3i(A.n))) { continue; }
    let s = stays(q);
    let w = select(s, 1.0 - s, o == vec3i(2));
    let part = w.x * w.y * w.z;
    if (part == 0.0) { continue; }
    let want = press[A.all + cube(q)];
    if (want == DEAD) { continue; }
    let p = pushes(q);
    live = live || p.y > 0.0;
    sum += part * (want - p.x + p.y * press[cube(q)]);
  }
  let c = A.next.x + id.x + n.x * (id.y + n.y * id.z);
  press[c] = 0.0;
  press[A.all + c] = select(DEAD, 0.125 * sum, live);
}
// A cube that lies between the middles of two wide ones hears of both, but not through a wall.
fn hears(q: vec3i) -> vec3f {
  let l = lets(q);
  var after = vec3f(1.0);
  for (var a = 0; a < 3; a++) {
    let b = q + axis(a);
    if (within(b)) { after -= (1.0 - along(stays(b), a)) * vec3f(axis(a)); }
  }
  return select(1.0 - 0.25 * l.high * after, stays(q) * (1.0 - 0.25 * l.low), even(q));
}
// And what they found out.
@compute @workgroup_size(4, 4, 4)
fn hear(@builtin(global_invocation_id) id: vec3u) {
  if (any(id >= A.n)) { return; }
  let q = vec3i(id);
  let c = cube(q);
  if (press[A.all + c] == DEAD) { return; }
  let n = vec3i(A.n / 2u);
  let own = hears(q);
  var sum = vec2f(0.0);
  for (var i = 0u; i < 8u; i++) {
    let far = vec3i(vec3u(i & 1u, (i >> 1u) & 1u, i >> 2u));
    let g = q / 2 + far * (2 * (q & vec3i(1)) - 1);
    let w = select(own, 1.0 - own, far == vec3i(1));
    let k = w.x * w.y * w.z;
    if (any(g < vec3i(0)) || any(g >= n)) {
      // Through the bench it goes on as above it; outside there is none.
      if (g.z >= 0 || A.base == 0u) { sum += vec2f(0.0, k); }
      continue;
    }
    let j = A.next.x + u32(g.x + n.x * (g.y + n.y * g.z));
    if (press[A.all + j] == DEAD) { continue; }
    sum += vec2f(press[j], 1.0) * k;
  }
  // A little less than they say: what is overdone by more than a third grows from step to step, as every step begins with what
  // the last one found.
  if (sum.y > 0.0) { press[c] += 0.9 * sum.x / sum.y; }
}
// The pressure moves the air.
@compute @workgroup_size(4, 4, 4)
fn push(@builtin(global_invocation_id) id: vec3u) {
  if (any(id > A.grid)) { return; }
  let q = vec3i(id);
  let c = at(q);
  let o = open[c];
  let f = face[c].xyz;
  var own = 0.0;
  if (!outside(q)) { own = press[cell(q)]; }
  var u = goes[c].xyz;
  for (var a = 0; a < 3; a++) {
    let way = axis(a);
    let low = along(o.xyz, a);
    if (low == 0.0 || !there(q, a)) { continue; }
    var next = 0.0;
    if (!outside(q - way)) { next = press[cell(q - way)]; }
    u -= along(f, a) / low * (own - next) * vec3f(way);
  }
  goes[c] = vec4f(u, 0.0);
}
// All of it in a picture, and the fastest.
@compute @workgroup_size(4, 4, 4)
fn show(@builtin(global_invocation_id) id: vec3u) {
  if (any(id > A.grid)) { return; }
  let q = vec3i(id);
  let last = vec3i(A.grid) - 1;
  let u = vec3f(went[at(vec3i(q.x, min(q.yz, last.yz)))].x, went[at(vec3i(min(q.x, last.x), q.y, min(q.z, last.z)))].y, went[at(vec3i(min(q.xy, last.xy), q.z))].z);
  textureStore(picture, q, vec4f(u, thin(min(q, last))));
  // What is no number any more counts as faster than anything.
  let fast = dot(abs(u), vec3f(1.0));
  let none = (bitcast<u32>(fast) & 0x7f800000u) == 0x7f800000u;
  atomicMax(&heats[4u * A.grid.x * A.grid.y * A.grid.z], select(i32(min(1e4 * fast, 1e9)), 1000000000, none));
}
