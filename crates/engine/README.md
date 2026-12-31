# The engine

Real materials on a bench: what they are made of, what happens to them, and instruments that look at them. One Rust core runs in a window and in a browser ([gnostic.sh/engine](https://gnostic.sh/engine/)).

```sh
cargo run --release -p gnostic-bench -- WORLD.txt   # in a window
tools/build-bench.sh                                # the page, into web/bench (needs WebGPU to run)
cargo test -p gnostic-matter -p gnostic-engine      # against paper solutions and an independent tracer
```

A world is a few lines of text:

```text
light 500 lux
ball 20 mm iron 1100 C at -26 0 skin magnetite finish matte
rod 6 x 90 mm copper at 0 20 hold left 1000 C
wire 0.4 x 50 mm tungsten current 11 A at 0 0 12
ball 14 mm gold at 40 0 100 moving 0.2 0 0 spinning 3 z
```

Places are in millimetres; a third number is a height to fall from. `fixed` holds a thing there. Lines of their own: `vacuum`, `floating`, `room 20 C`, `gravity 1.62`, `friction 0.2`.

## Three layers, one state

1. **Matter** (`crates/matter`). Nineteen materials, each a set of measurements with sources: refractive index from ultraviolet to far infrared, heat content through every phase, heat conduction, electrical resistance, density, X-ray attenuation, stiffness and hardness. Colour, gloss, glow, emissivity, boiling points and how high things bounce are never entered; they follow. `tools/make-matter.py` builds the tables from the published files.
2. **Laws** (`heat.rs`, `gpu/heat.wgsl`). Every body carries a grid of boxes cut by its true surface. Heat content is stored rather than temperature, so melting takes its latent heat. Heat leaves by radiation, warm air and evaporation; it comes in through held ends, a torch or a current.
   Between bodies, and into the granite of the bench, it takes two ways. `share.rs` finds the surfaces that lie close together and lets heat cross the peaks of their roughness and the air between them ([Song and Yovanovich 1988](https://doi.org/10.2514/3.60)); what is tied together is stepped together, so nothing gets lost on the way. `gpu/glow.wgsl` sends rays from every patch of surface and counts what it receives from others, over up to eight reflections.
   The card does this in single precision, `heat.rs` does the same in double precision to check it.
   Bodies move by `motion.rs`, on the processor. `form.rs` takes corners, edges and round faces from the exact surfaces and finds where two bodies touch by Newton's method. Flight and spin are followed with the full equations of a rigid body, in steps of a millisecond or shorter up to the next impact. How much speed an impact gives back follows from stiffness, hardness, radius and mass ([Thornton 1997](https://doi.org/10.1115/1.2787319)). Contacts and friction are solved together for everything that hangs together, with a correction for how surfaces bend away from each other, so that rolling loses nothing by itself.
   What begins to melt loses its formula and becomes a form on a grid of cubes (`blob.rs`). `gpu/flow.wgsl` moves its surface as a level set and its liquid by the Navier-Stokes equations for a constant density, with speeds on the faces of the cubes, surface tension as a pressure step at the surface, and `gpu/press.wgsl` for the pressure. What is still solid is one rigid piece in it, which the liquid carries and pushes. `gpu/melt.wgsl` hands heat back and forth between those cubes and the boxes of the heat solver. Density, surface tension and viscosity of eleven molten metals are from Valencia and Quested (2008).
3. **Instruments** (`gpu/eye.wgsl`). A spectral path tracer for visible light, the same tracer from 7.5 to 13.5 µm as a heat camera, and X-rays along straight lines. All of them look at the same temperatures and the same surfaces.

`desk.rs` holds what a window needs: time, tools, view, and how much the card can do in a sixtieth of a second.

## What was checked

| Check | Result |
|---|---|
| Cooling ball, series solution | worst place 0.46 % of the drop |
| Melting front, Neumann's solution | 10.056 mm for 10.055 mm |
| Rod with one hot end | within 0.4 % |
| Glowing wire: electric power against radiation | within 0.2 % |
| Heat lost against heat missing | 5 parts in 10¹⁴ |
| Card against double precision | mean 0.001 K, single boxes 0.01 K, 3.8 K where a front is melting |
| Two blocks that become one piece | within 1.2 K of the paper solution on the way, 0.02 K at the end |
| Heat handed from body to body, and into the bench | arrives to ten digits in double precision; the card differs by 0.003 K in the worst box |
| Air under a ball on the bench, against its integral | within 0.3 % |
| Granite warmed from above | 44.2 K for 43.7 K |
| Radiation between two squares, and between two balls | 4.253 W for 4.255 W, 0.4727 W for 0.4733 W |
| A closed hollow of any metal fills with black light | within 3 % |
| A hot ball in a tray on the whole bench: heat missing against heat reported | 2 % |
| Boiling points of eight elements | within 2.5 % of the CRC Handbook, which played no part in them |
| Light against an independent tracer in double precision | whole pictures 0.2 %, patches of 8 × 8 points 1 % rms, worst 2.9 % |
| Bodies in a furnace as hot as they are | vanish from the heat camera, 0.17 % at worst over 4 × 4 pixels |
| Glow of tungsten at 900, 1500 and 2500 K against Planck's law | within 0.01 % |
| Throw, slide, and ball, rod and tube rolling down a slope | same to six digits |
| Ball swinging in a hollow | 0.41122 s for 0.41119 s, no swing lost |
| Disc rolling on its edge, Euler's equations | 9.215 rounds a second for 9.222 |
| Block spinning in free flight, four seconds with flips | energy to a millionth, momentum exact |
| Push through a row of five balls | speed of the last one exact, momentum exact |
| Drops of aluminium, gold and silver at rest, Young and Laplace | 10.30 mm high for 10.25 mm, 4.77 for 4.69, 5.01 for 4.95 |
| Surface of a melt at the wall of a cup, Young and Laplace | dips 1.84 mm for 1.85 mm (aluminium in a 12 mm cup); silver and gold within 1 % too |
| Swing of a free drop, Lamb's formula | 40.3 ms for 40.1 ms |
| A cube that melts into a puddle on the bench | volume to 0.1 %, heat to 1.5 % |
| A film of oxide against all waves in it added up one by one, and against its field matrix | nine digits; on the card 0.05 % straight on, about 1 of 100 slanted and up to 12 where light all but grazes |
| Oxide that grows on the card against double precision | 0.7 % at worst, where one oxide takes over from another |

### Oxide on iron

`crates/matter/data/oxide.json` holds how fast it grows: the seconds until it is 100 nm thick, and the power of its thickness that the time goes by, from 100 to 900 °C. Up to 570 °C both are fitted to 43 readings from two sources that share nothing: colours of electrolytic iron (McAdam and Geil, 1939) and weights (Desgranges and others, 2004). The thickness that belongs to a colour comes from the optics of iron, haematite and magnetite in `matter.json`, laid over the reflectance that McAdam and Geil measured for straw, brown and blue. Only the thickness was free there: 4.2, 16.7 and 40.6 nm, off by 1.4, 2.2 and 2.5 of 100. The law is then typically 1.29 times too thick or too thin, from 4 nm after two weeks at 100 °C to 30 µm after eleven days at 500 °C. The readings are in `crates/matter/tests/oxide.txt`.

The film sits on the boxes of the heat grid. In the picture, film and metal together answer like one surface with an index of its own (`under` in `eye.wgsl`), which is exact straight on. In the heat, tables for ten thicknesses say how much more the surface radiates and takes.

### Against measurements by others

`crates/matter/tests/measured.txt` holds 466 values for bare, smooth metal from 21 papers, 1916 to 1967, most of them by way of [EKHI](https://thermomat.ehu.eus/ekhi). They were used for one thing: where several papers give the optics of copper, gold, nickel and titanium, the nearest was taken. The number is what the engine says divided by what was measured, in the middle of each series.

| Metal | Emissivity here ÷ measured |
|---|---|
| Tungsten, all heat, 300 to 3540 K | 1.01 (Langmuir), 1.21 (Allen) |
| Tungsten, visible light, 1600 to 2800 K | 1.13 (De Vos), 1.03 and 1.05 (two others) |
| Iron, 1.2 to 15 µm | 0.98 |
| Nickel, 620 to 1600 K | 0.99, 1.00, 1.08, 0.89, 0.88; at room temperature 0.75 |
| Platinum | 1.04, 1.08, 1.13 |
| Titanium | 0.95, 0.94; commercial wire 0.71 |
| Copper, 0.44 to 2.5 µm, electropolished | 1.05; the reflectance is never more than 3 points off |
| Gold, visible | 0.96, 0.97 |
| Silver and gold films made in ultrahigh vacuum, mostly infrared | 1.7 and 1.5 (about 1 % where they gave off about 0.5 %) |
| Polished plating of silver, gold, copper, room temperature | 0.60, 0.54, 0.35 |

Joints: `crates/engine/tests/joints.txt` holds 86 values that [Hegazy](https://uwspace.uwaterloo.ca/handle/10012/10844) (1985) measured between blocks of rough stainless steel. Here, in vacuum, 0 and 1 % less heat gets through on average in two sets (single values up to 19 % off). In nitrogen it is 7, 10 and 13 % less in three sets. His blocks were pressed together a hundred times harder, or more, than things lie on this bench.

Bounces: copper balls of 9.4 mm dropped on steel by [King, White, Maxwell and Menon](https://doi.org/10.1209/0295-5075/93/14002) (2011) kept 0.79, 0.74 and 0.67 of their speed at 0.13, 0.26 and 0.64 m/s, as read from their figure. Here they keep 0.82, 0.71 and 0.57.

## What is missing

Bodies are rigid: they keep no dents, do not ring and do not break. Air does not slow them down. Friction (0.35) and rolling resistance (0.001) are the same for all materials and were chosen. The hardness of the stone bench is an estimate. How readily a melt spreads is chosen, not measured: its edge creeps on above 140° and draws back below 115°, for every metal on every ground. What is still solid in it sinks upright and cannot tip. Melts do not mix where they meet, there are no currents by warmth in them, and they shine as the solid does. What has melted, and what holds it, cannot be carried. Thin sheets, wires, and what is heated by a current or held at a temperature keep their shape when they melt. Solids do not grow with heat; all of the growth comes in melting. What boils away is not missing afterwards. Flat undersides are perfectly flat, so things lie closer to the bench than most real ones. Warm air rising from one thing does not reach another. The bench takes up heat as far as 20 mm around the places where things started, not beyond. Only iron oxidises, in air and unless it has a `skin`; its oxide is taken for an even mixture of haematite and magnetite, never flakes off, takes nothing from the metal, and comes off where that melts. Air is a rule from experiments (about 15 %). The optical data of metals were measured at room temperature; only their free electrons are adjusted for heat, which makes the light of hot tungsten 6 to 18 % too bright. Resistances of nickel, titanium, chromium and platinum are derived from their heat conduction and can be off by 40 %. Silica glass uses the heat capacity of quartz. The bench has the heat data of Westerly granite, looks grey and is black to heat.
