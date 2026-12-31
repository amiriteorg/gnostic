// What a body does at every temperature, as heat.rs writes it down: kelvin over heat content, then tables over kelvin,
// then how much of the heat from a black body its surface takes.
const CONTENTS = 16384u;
const STEPS = 2025u;
const COLD = 200.0;
const HOT = 4248.0;
const SURFACES = 12u;
const SOURCES = 24u;
// Which table: conduction added up, all that the surface loses, heat made inside; and of the loss, what still air takes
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
fn takes(at: u32, kelvin: f32, source: f32) -> f32 {
  let x = clamp(log(vec2f(kelvin, source) / COLD) / log(HOT / COLD) * vec2f(f32(SURFACES - 1u), f32(SOURCES - 1u)),
    vec2f(0.0), vec2f(f32(SURFACES), f32(SOURCES)) - 1.001);
  let i = vec2u(x);
  let f = fract(x);
  let c = at + CONTENTS + 5u * STEPS + i.x * SOURCES + i.y;
  return mix(mix(law[c], law[c + 1u], f.y), mix(law[c + SOURCES], law[c + SOURCES + 1u], f.y), f.x);
}
