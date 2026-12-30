# R02: do our two path tracers see what Mitsuba and pbrt see?

**Question.** Is the light in the pictures right, judged by two renderers that share no code with ours?

**Answer.** Yes, on the shared scenes. Both tracers stay below the docket's limit of 2 % RMS in all ten scenes against
Mitsuba and in all eight against pbrt-v4. What is left is mostly noise; the oxide is the exception, see below. This says
nothing about how a real board looks: the scenes are drawn, not photographed.

![RMS difference against samples per pixel](convergence.png)

RMS radiance against Mitsuba 3.10.0, no denoising, divided by the mean radiance of the reference:

| Scene | gnostic GPU | its own noise | gnostic CPU | its own noise | Mitsuba's noise |
|---|---|---|---|---|---|
| Copper plate, from above | 0.63 % | 0.34 % | 0.92 % | 0.68 % | 0.49 % |
| Copper plate, 80° from the normal | 0.32 % | 0.14 % | 0.43 % | 0.28 % | 0.26 % |
| Glass slab, from above | 1.11 % | 1.01 % | 1.50 % | 1.43 % | 0.47 % |
| Glass slab, 70° from the normal | 0.56 % | 0.39 % | 0.66 % | 0.55 % | 0.41 % |
| Ball with measured paint | 0.74 % | 0.46 % | 1.09 % | 0.92 % | 0.45 % |
| Tinted film on six paints, from above | 0.80 % | 0.70 % | 1.18 % | 1.40 % | 0.48 % |
| Tinted film, 60° from the normal | 0.73 % | 0.58 % | 1.31 % | 1.16 % | 0.38 % |
| Bumpy copper and bumpy varnish | 0.63 % | 0.38 % | 1.00 % | 0.75 % | 0.40 % |
| Blocks of six heights through a lens | 0.69 % | 0.56 % | 1.20 % | 1.12 % | 0.38 % |
| Clear oxide on silicon | 0.87 % | 0.23 % | 0.97 % | 0.45 % | 0.14 % |

The error falls with the square root of the samples until the noise of the reference takes over. The table behind the
plot is [convergence.csv](convergence.csv).

![The same scenes in both programs and what is left between them](pictures.png)

Differences are shown as a share of the picture's mean radiance. On the ball they pass 10 % in one small spot, the
reflection of the lamp, which is many times brighter than the mean: added up, that highlight is 0.7 % brighter than
Mitsuba's. There our material is a table of 96 x 40 x 25 values made from the measurement, and Mitsuba reads the
measurement itself.

## The same scenes in pbrt-v4

![RMS difference against samples per pixel](convergence-pbrt.png)

The same measure and the same limits. The last column holds the two outside programs against each other.

| Scene | gnostic GPU | its own noise | gnostic CPU | its own noise | pbrt's noise | Mitsuba against pbrt |
|---|---|---|---|---|---|---|
| Copper plate, from above | 0.56 % | 0.34 % | 0.89 % | 0.68 % | 0.41 % | 0.63 %, mean +0.01 % |
| Copper plate, 80° from the normal | 0.36 % | 0.14 % | 0.45 % | 0.28 % | 0.32 % | 0.56 %, mean -0.14 % |
| Polished copper plate, from above | 0.68 % | 0.40 % | 1.04 % | 0.79 % | 0.39 % | not drawn by Mitsuba |
| Polished copper plate, 80° from the normal | 0.29 % | 0.07 % | 0.38 % | 0.15 % | 0.29 % | not drawn by Mitsuba |
| Glass slab, from above | 1.09 % | 1.01 % | 1.49 % | 1.43 % | 0.42 % | 0.63 %, mean 0.00 % |
| Glass slab, 70° from the normal | 0.55 % | 0.39 % | 0.67 % | 0.55 % | 0.39 % | 0.55 %, mean 0.00 % |
| Ball with measured paint | 0.70 % | 0.46 % | 1.07 % | 0.93 % | 0.40 % | 0.60 %, mean 0.00 % |
| Blocks of six heights through a lens | 0.69 % | 0.56 % | 1.21 % | 1.12 % | 0.41 % | 0.56 %, mean 0.00 % |

The table behind the plot is [convergence-pbrt.csv](convergence-pbrt.csv).

![The same scenes in pbrt and in ours, and what is left between them](pictures-pbrt.png)

[pbrt.py](pbrt.py) writes the scenes for pbrt from the same file. What had to be matched:

- **Spectrum.** pbrt traces wavelengths and has no picture of three plain channels. Each of our channels became a band of
  100 nm in which light, reflectance and optical constants are constant, and its spectral film gives the bands back
  unchanged. No colour is ever turned into a spectrum. Dispersion stays out of reach here too.
- **Light.** pbrt brings every light to the same brightness first. The factor that undoes this is measured in an empty scene
  that shows only the sky. A lamp that is darker towards its edges became 32 x 32 even ones.
- **Facets.** pbrt and Mitsuba disagree on how the facets of a rough face hide each other: pbrt treats the way in and the way
  out together, Mitsuba multiplies them. Ours can do both, and each comparison uses the rule of the other program.
  On the copper plate at 80° the two rules differ by 0.14 % in the mean, which both programs and ours show alike.
  The window uses pbrt's rule.
- **Polished copper** has a roughness of 0.001, the smallest that pbrt still treats as rough. A perfect mirror in pbrt differs
  from it only along the rim of the mirrored lamp.
- **Paint.** The measurement comes in three colours, pbrt reads spectra. The three colours became three bands, with every
  number unchanged.
- **Few samples.** The film writes a part of the spectrum that no light has reached as black. With 30 parts and 4 samples more
  than half of the light was missing that way. The short runs behind the plot therefore have three parts, one for each band.
- **Camera, exposure, picture** as for Mitsuba: a pinhole or the lens of 6 mm, radiance 1 is white, 160 x 120 pixels, box
  filter, 17 path segments.

Not compared with pbrt, and why:

- **Tinted film.** pbrt's own model of a coat has one depth for all colours and cannot be tinted. A real slab, as in Mitsuba's
  scene, needs pbrt's other integrator, the one for light inside matter. That was not tried.
- **Bumps.** pbrt takes heights from a picture or from its own patterns. Our height function is not among them, and a picture of it
  would have steps.
- **Oxide.** pbrt has no thin films that interfere.

Would the gates notice a mistake? [mistakes.py](mistakes.py) makes seven, one at a time, and all are caught
([log](pbrt/mistakes.txt)): copper of roughness 0.18 instead of 0.15, polished copper of 0.01 instead of 0.001, glass of index
1.52 instead of 1.5, a lens focused 2 mm too near, red and blue of the lamp swapped, reference pictures with too few samples,
and one altered bit in a stored picture. The glass is only just caught, with 2.2 to 2.5 %, so a smaller mistake there would
pass. The wrong rule for the facets is **not** caught: with 0.5 % it stays below the limit.

## Scenes

All values are in [scenes.json](../../../fixtures/r02/scenes.json), which both programs read.

| | Copper plate | Glass slab | Ball |
|---|---|---|---|
| Camera | pinhole, 50 mm away, 28.6° wide; 0° and 80° from the normal | 25.8° wide; 0° and 70° | 22.9° wide; 65° |
| Lamp | rectangle 17.2 x 12 mm, radiance 12, 11.4, 10.2 | 107.7 x 100 mm, 0.9, 0.85, 0.77 | as for copper |
| Sky | even, 0.25, 0.28, 0.32 | same | same |
| Material | rough conductor (GGX 0.15) with measured constants of copper | index 1.5, no absorption | measured metallic paint |

The last five scenes came with the realistic look of the board and the chip:

- **Film.** A clear, tinted layer of 60 µm with a slightly rough top on six paints. Mitsuba traces it as a real slab with
  absorption inside, ours as one surface. Its pictures are 80 x 60 pixels with 393216 samples.
- **Bumps.** The same height function in both programs, written a second time in [render.py](render.py).
- **Lens.** An opening with a plane of sharpness, blocks in front of it and behind it.
- **Oxide.** Silicon under 1.8 and 1.773 µm of clear oxide, the stack of the bare die, seen 20 to 70° from the normal. The
  colour of each angle is worked out twice: for us in steps of 10 nm by [die.py](../look/die.py), for Mitsuba in steps
  of 1 nm with another formula and Mitsuba's own tables of daylight and of the eye, in [render.py](render.py). The two
  colour tables differ by at most 1.6 %.

- **Spectrum.** Three linear channels with the primaries of sRGB. No wavelengths are traced, so dispersion and metamerism
  are out of reach. Only the colours of the oxide and of the memory array were worked out from the whole spectrum before.
- **Exposure.** Radiance 1 is white. Numbers are compared before any tone curve, highlights included.
- **Picture.** 160 x 120 pixels, box filter, at most 17 path segments in both programs, no random ending of paths.

## What this comparison found

1. Our CPU tracer was 1.2 % too dark. Its random numbers overlapped between pixels. Fixed, and now part of the gates.
2. It could **not** find that light passed through the wall of a drilled hole, because no scene has a hole and both our
   tracers made the same mistake. A closed hole and a view into the supply pad now test that
   ([E05 report](../REPORT.md)). Mitsuba has not seen a scene with a hole.

3. **The film must not stand free.** At first the film reached 0.5 mm out over an open gap, and the view at 60° differed
   by 2.03 % (GPU) and 2.32 % (CPU), above the limit. Two rows of pixels at that rim were up to 14 % too dark, the rest
   agreed to 0.5 %: light that enters from below through the side of the film has no way in ours. The scene now ends
   the film with the paints, as on a board. The model keeps this limit, and
   [the pass that failed](../../pass/20261229T1747Z-7b5184c118b3/NOTE.txt) is kept.
4. **Mitsuba loses light under a rough coat.** In an evenly bright room a white body that absorbs nothing must vanish.
   Under a coat of roughness 0.05, 0.15 and 0.38 ours gives back 0.9999, 0.9991 and 0.993 of the light, Mitsuba's slab
   0.975, 0.865 and 0.628 ([coat.csv](coat.csv)). It follows only one bounce between the facets of a rough face. The film
   scenes therefore use a nearly smooth top, 0.05; the mask on the board has 0.03. A rougher coat, 0.15, is compared on
   dark varnish only, where little light goes round more than once.

5. **The oxide differs by more than noise**, 0.87 % where noise would give 0.23 %. The rest is smooth: faint rings from
   the two colour tables, and at the mirrored lamp up to 4 % of the picture's mean, which is 2 % of the light there.
   Mitsuba takes the colour for the angle of the eye, ours for the angle at the tiny facet that throws the light.

## What it cannot check

The picture made with electrons: Mitsuba traces light only. Programs made for electrons, such as CASINO and Nebula, were
not tried. Formulas stand in: the tilt law, the glow of an edge and the shadow beside a wall ([E05 report](../REPORT.md)).

## Time

On this machine Mitsuba needs 0.5 to 1.1 s for 256 samples in its plain scalar mode, our GPU tracer about 0.03 s.
Mitsuba's fast modes were not tried, so this is no comparison of the programs.

## Not run

Neither program runs with the gates, which compare with the stored pictures and stop if one of them is not the file that was
stored. Mitsuba was removed to save space, and pbrt was built and run once, on another machine. [render.py](render.py) and
[pbrt.py](pbrt.py) make the pictures again.

## Repeat

```
.tools/venv/bin/python bench/E05/r02/render.py scene copper-normal 20480 <file.bsdf> bench/E05/r02/mitsuba
cargo run --release -p gnostic-cli -- verify optics --report bench/E05/gates
.tools/venv/bin/python bench/E05/r02/plot.py bench/E05/gates bench/E05/r02/convergence.png
.tools/venv/bin/python bench/E05/r02/pictures.py bench/E05/r02/pictures.png

python bench/E05/r02/pbrt.py <pbrt> copper-normal 28672 <file.bsdf> bench/E05/r02/pbrt
.tools/venv/bin/python bench/E05/r02/plot.py bench/E05/gates bench/E05/r02/convergence-pbrt.png pbrt-v4
.tools/venv/bin/python bench/E05/r02/pictures.py bench/E05/r02/pictures-pbrt.png pbrt-v4
.tools/venv/bin/python bench/E05/r02/mistakes.py
```
Mitsuba 3.10.0 (BSD-3-Clause), scalar_rgb, CPU. Paint: `ilm_l3_37_metallic` from the RGL database (CC0-1.0), sha256
5a6a5ed609d718f4fd752038fa091644c13d23816994a0bfbd6fad505e7c2fa6. Apple M5 Pro, macOS 27.2.1. Hashes of the stored
pictures: [SHA256SUMS](mitsuba/SHA256SUMS).

pbrt-v4 (Apache-2.0), commit b606ad9939ba076952c99e3a1a3e0a5d10f37fd9 of github.com/mmp/pbrt-v4, built with GCC 12.4 and run on
the CPU of a Linux machine with an AMD processor. Hashes: [SHA256SUMS](pbrt/SHA256SUMS).
