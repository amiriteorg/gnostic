# R02: do our two path tracers see what Mitsuba sees?

**Question.** Is the light in the pictures right, judged by a renderer that shares no code with ours?

**Answer.** Yes, on the shared scenes. Both tracers stay below the docket's limit of 2 % RMS in all five. They differ
from Mitsuba mostly by noise. This says nothing about how a real board looks: the scenes are drawn, not photographed.

![RMS difference against samples per pixel](convergence.png)

RMS radiance against Mitsuba 3.10.0, no denoising, divided by the mean radiance of the reference:

| Scene | gnostic GPU | its own noise | gnostic CPU | its own noise | Mitsuba's noise |
|---|---|---|---|---|---|
| Copper plate, from above | 0.63 % | 0.34 % | 0.92 % | 0.68 % | 0.49 % |
| Copper plate, 80° from the normal | 0.31 % | 0.14 % | 0.43 % | 0.28 % | 0.26 % |
| Glass slab, from above | 1.12 % | 1.01 % | 1.50 % | 1.43 % | 0.47 % |
| Glass slab, 70° from the normal | 0.55 % | 0.39 % | 0.66 % | 0.55 % | 0.41 % |
| Ball with measured paint | 0.78 % | 0.48 % | 1.09 % | 0.92 % | 0.45 % |

The error falls with the square root of the samples until the noise of the reference takes over. The table behind the
plot is [convergence.csv](convergence.csv).

![The same scenes in both programs and what is left between them](pictures.png)

Differences are shown as a share of the picture's mean radiance. On the ball they pass 10 % in one small spot, the
reflection of the lamp, which is many times brighter than the mean: added up, that highlight is 0.7 % brighter than
Mitsuba's. There our material is a table of 96 x 40 x 25 values made from the measurement, and Mitsuba reads the
measurement itself.

## Scenes

All values are in [scenes.json](../../../fixtures/r02/scenes.json), which both programs read.

| | Copper plate | Glass slab | Ball |
|---|---|---|---|
| Camera | pinhole, 50 mm away, 28.6° wide; 0° and 80° from the normal | 25.8° wide; 0° and 70° | 22.9° wide; 65° |
| Lamp | rectangle 17.2 x 12 mm, radiance 12, 11.4, 10.2 | 107.7 x 100 mm, 0.9, 0.85, 0.77 | as for copper |
| Sky | even, 0.25, 0.28, 0.32 | same | same |
| Material | rough conductor (GGX 0.15) with measured constants of copper | index 1.5, no absorption | measured metallic paint |

- **Spectrum.** Three linear channels with the primaries of sRGB. No wavelengths are traced, so dispersion and metamerism
  are out of reach.
- **Exposure.** Radiance 1 is white. Numbers are compared before any tone curve, highlights included.
- **Picture.** 160 x 120 pixels, box filter, at most 17 path segments in both programs, no random ending of paths.

## What this comparison found

1. Our CPU tracer was 1.2 % too dark. Its random numbers overlapped between pixels. Fixed, and now part of the gates.
2. It could **not** find that light passed through the wall of a drilled hole, because no scene has a hole and both our
   tracers made the same mistake. A closed hole and a view into the supply pad now test that
   ([E05 report](../REPORT.md)). Mitsuba has not seen a scene with a hole.

## Time

On this machine Mitsuba needs 0.5 to 1.1 s for 256 samples in its plain scalar mode, our GPU tracer about 0.03 s.
Mitsuba's fast modes were not tried, so this is no comparison of the programs.

## Not run

**pbrt-v4** was not built: Mitsuba answers the question, and one adapter per question is the rule. Mitsuba itself was
removed after its pictures were stored to save space. The gates compare with the stored pictures; [render.py](render.py)
makes them again.

## Repeat

```
.tools/venv/bin/python bench/E05/r02/render.py scene copper-normal 20480 <file.bsdf> bench/E05/r02/mitsuba
cargo run --release -p gnostic-cli -- verify optics --report bench/E05/gates
.tools/venv/bin/python bench/E05/r02/plot.py bench/E05/gates bench/E05/r02/convergence.png
.tools/venv/bin/python bench/E05/r02/pictures.py bench/E05/r02/pictures.png
```
Mitsuba 3.10.0 (BSD-3-Clause), scalar_rgb, CPU. Paint: `ilm_l3_37_metallic` from the RGL database (CC0-1.0), sha256
5a6a5ed609d718f4fd752038fa091644c13d23816994a0bfbd6fad505e7c2fa6. Apple M5 Pro, macOS 27.2.1. Hashes of the stored
pictures: [SHA256SUMS](mitsuba/SHA256SUMS).
