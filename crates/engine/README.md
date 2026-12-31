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
```

## Three layers, one state

1. **Matter** (`crates/matter`). Nineteen materials, each a set of measurements with sources: refractive index from ultraviolet to far infrared, heat content through every phase, heat conduction, electrical resistance, density, X-ray attenuation. Colour, gloss, glow, emissivity and boiling points are never entered; they follow. `tools/make-matter.py` builds the tables from the published files.
2. **Laws** (`heat.rs`, `gpu/heat.wgsl`). Every body carries a grid of boxes cut by its true surface. Heat content is stored rather than temperature, so melting takes its latent heat. Heat leaves by radiation, warm air and evaporation; it comes in through held ends, a torch or a current. The card does this in single precision, `heat.rs` does the same in double precision to check it.
3. **Instruments** (`gpu/eye.wgsl`). A spectral path tracer for visible light, the same tracer from 7.5 to 13.5 µm as a heat camera, and X-rays along straight lines. All of them look at the same temperatures and the same surfaces.

`desk.rs` holds what a window needs: time, tools, view, and how much the card can do in a sixtieth of a second.

## What was checked

| Check | Result |
|---|---|
| Cooling ball, series solution | worst place 0.50 % of the drop |
| Melting front, Neumann's solution | 10.068 mm for 10.055 mm |
| Rod with one hot end | within 0.4 % |
| Glowing wire: electric power against radiation | within 0.01 % |
| Heat lost against heat missing | 5 parts in 10¹⁴ |
| Card against double precision | mean 0.001 K, single boxes 0.01 K, 3.7 K where a front is melting |
| Boiling points of eight elements | within 2.5 % of the CRC Handbook, which played no part in them |
| Light against an independent tracer in double precision | whole pictures 0.2 %, patches of 8 × 8 points 1 % rms, worst 2.9 % |
| Bodies in a furnace as hot as they are | vanish from the heat camera, 0.17 % at worst over 4 × 4 pixels |
| Glow of tungsten at 900, 1500 and 2500 K against Planck's law | within 0.01 % |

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

## What is missing

Molten metal keeps its shape. What boils away is not missing afterwards. Bodies do not heat each other or the bench. Nothing oxidises. Air is a rule from experiments (about 15 %). The optical data of metals were measured at room temperature; only their free electrons are adjusted for heat, which makes the light of hot tungsten 6 to 18 % too bright. Resistances of nickel, titanium, chromium and platinum are derived from their heat conduction and can be off by 40 %. Silica glass uses the heat capacity of quartz. The bench is black to the heat camera.
