// What a body does at every temperature, as heat.rs writes it down: kelvin over heat content, then tables over kelvin,
// then how much of the heat from a black body its surface takes. Metals that get a film of oxide have more: how it grows,
// and for each of FILMS thicknesses what it radiates more than when bare, and what it takes.
const CONTENTS = 16384u;
const STEPS = 2025u;
const COLD = 200.0;
const HOT = 4248.0;
const SURFACES = 12u;
const SOURCES = 24u;
// Which table: conduction added up, all that the surface loses, heat made inside; and of the loss, what the open air takes
// and what is radiation.
const FLOW = 0u;
const LOSS = 1u;
const GAIN = 2u;
const AIR = 3u;
const GLOW = 4u;

fn even(at: u32, n: u32, x_: f32) -> f32 {
  let x = min(x_, f32(n - 1u));
  let i = min(u32(max(x, 0.0)), n - 2u);
  let a = law[at + i];
  return a + (law[at + i + 1u] - a) * (x - f32(i));
}
fn table_of(at: u32, which: u32, kelvin: f32) -> f32 {
  return even(at + CONTENTS + which * STEPS, STEPS, (kelvin - COLD) * f32(STEPS - 1u) / (HOT - COLD));
}
fn conducts(at: u32, kelvin: f32) -> f32 {
  return 0.25 * (table_of(at, FLOW, kelvin + 2.0) - table_of(at, FLOW, kelvin - 2.0));
}
// Thicknesses of 40 nm and more, each twice the last; as film_level in heat.rs.
const FILMS = 10u;
fn film_level(nm: f32) -> f32 {
  let x = clamp(nm / 40.0, 0.0, f32(1u << (FILMS - 1u)) - 1e-3);
  if (x < 1.0) { return x; }
  let twice = firstLeadingBit(u32(x));
  return f32(twice) + x / f32(1u << twice);
}
fn film_table(at: u32, which: u32, kelvin: f32) -> f32 {
  return even(at + CONTENTS + 5u * STEPS + SURFACES * SOURCES + which * STEPS, STEPS, (kelvin - COLD) * f32(STEPS - 1u) / (HOT - COLD));
}
// W/m² that a surface under a film radiates more than a bare one.
fn film_glow(at: u32, kelvin: f32, nm: f32) -> f32 {
  let x = film_level(nm);
  let i = u32(x);
  var low = 0.0;
  if (i > 0u) { low = film_table(at, 1u + i, kelvin); }
  return mix(low, film_table(at, 2u + i, kelvin), x - f32(i));
}
fn takes(at: u32, kelvin: f32, source: f32, nm: f32) -> f32 {
  let x = clamp(log(vec2f(kelvin, source) / COLD) / log(HOT / COLD) * vec2f(f32(SURFACES - 1u), f32(SOURCES - 1u)),
    vec2f(0.0), vec2f(f32(SURFACES), f32(SOURCES)) - 1.001);
  let i = vec2u(x);
  let f = fract(x);
  let c = at + CONTENTS + 5u * STEPS + i.x * SOURCES + i.y;
  if (nm <= 0.0) { return taken(c, f); }
  let films = c + SURFACES * SOURCES + (2u + FILMS) * STEPS;
  let l = film_level(nm);
  let k = u32(l);
  let low = select(films + (max(k, 1u) - 1u) * SURFACES * SOURCES, c, k == 0u);
  return mix(taken(low, f), taken(films + k * SURFACES * SOURCES, f), l - f32(k));
}
fn taken(c: u32, f: vec2f) -> f32 {
  return mix(mix(law[c], law[c + 1u], f.y), mix(law[c + SOURCES], law[c + SOURCES + 1u], f.y), f.x);
}
