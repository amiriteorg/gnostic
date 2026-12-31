# "Make the instrument look real", stages 1 and 2

*Since then the board got real signal traces, an edge connector and a larger package. What that changed, with new pictures:
[traces](../../traces/REPORT.md). Mask and moulding compound were then fitted to measured spectra of real boards, so both look a
little different from the pictures here: [photographs.md](photographs.md).*

**Question.** Would someone who works with circuit boards and chips take these pictures for photographs?

**Answer.** Several of them, at a glance: the cut via, the gold pad, the cut package, and the memory cell under the
electron microscope. The whole board and the chip pass from a distance only, because the board is almost empty and
everything on it is too clean. What gives each picture away is listed below.

Source `1d46f752`. All 570 gates hold on it ([table](../../pass/20261229T2357Z-1d46f7525ba5/TABLE.md)). Frame times were taken one
step earlier, on `5e61a919`. Since then the stop at the memory cell stands farther away, so that the window's panels leave the
transistors free; its frame time has not been taken again on a quiet machine. One attempt with another program filling the card
gave 2.7 % missed refreshes and 480 x 256 pixels while moving, and is not counted.

## Before and after

| | Before | After |
|---|---|---|
| Whole board | ![](before/board.png) | ![](after/board.png) |
| A, chip and four capacitors | ![](before/A-chip.png) | ![](after/A-chip.png) |
| B, supply pad | ![](before/B-pad.png) | ![](after/B-pad.png) |
| C, via, cut open | ![](before/C-via.png) | ![](after/C-via.png) |
| Power plane from below, cut open | ![](before/return-plane-from-below.png) | ![](after/return-plane-from-below.png) |
| Package contact, cut open | ![](before/package-contact.png) | ![](after/package-contact.png) |
| Bare die with its memory array, in light | ![](before/memory-array.png) | ![](after/memory-array.png) |
| The same array from close by, computed electron microscope | none, it looked like the row above | ![](after/memory-array-electrons.png) |
| Memory cell, computed electron microscope | ![](before/memory-cell.png) | ![](after/memory-cell.png) |

All pictures are 1600 x 1000 with no smoothing: 8192 samples a pixel in light, 4096 under electrons, 35 to
372 seconds each. The grain in the two electron pictures is meant: it is the noise of 1500 electrons a pixel. The few small
bright dots on the mask in A and B are modelled dust.

[Photographs used for comparison, with licences](references.md) · [Every surface with source and level](surfaces.md)

## What is shown, and why it looks that way

**Whole board, chip, pad and power plane.** A camera with a 100 mm macro lens at f/16. The room is dark, with two bright
boxes that have clear edges, as in a photographer's tent. Depth of field and softness follow from the lens. The power
plane is seen from below, with everything under its copper ground away.

**Via and package contact.** Polished sections under a stereo microscope, aperture 0.05, sharp along the cut. In the
package you see, from top to bottom: black moulding compound
with round grains of silica, the silicon chip, a copper post, the package's own small board with its glass cloth and a
filled copper hole, a solder ball, and the big board. The cut is turned by 18° so that it runs through ball, hole and
post at once.

- The dots in the ball and the grey seams at its pads are what tin, silver and copper leave behind when they freeze.
- Chosen, because no measurement was found: size and share of the silica grains, the dots, the seams. The style of the
  glass cloth is assumed. The gap below the package is empty because the package file has no underfill.

**Bare die.** The colours come from light that is thrown back by the top and the bottom of a clear oxide and then meets
itself. They are worked out from the whole visible spectrum for every angle, not picked. The oxide is 1.8 µm thick in the
layout file; that it varies by 2 % from place to place is assumed, and the thickness decides the colours. The dark strip
is the memory array: its parts repeat every 140 and 300 nm, less than a wavelength, and trap the light. That was worked
out with Maxwell's equations on one cell of the layout.

- The solver agrees with the formula for a plain film to 1e-5. Bare silicon reflects 34.8 % at 633 nm, published 34.9 %.
- Against a printed colour chart for oxide on silicon, 26 of 28 named colours are met within 9 nm of thickness. One is 16 nm
  off, one (560 nm, "green-yellow") is never met. The chart is by eye, so this is reported and not a gate.
- No stop was added. The stop "Memory array" shows the bare die well.

**Memory array from close by, and memory cell.** A computed electron microscope, and the screen says so with beam and
detector. The parts of a cell are 5 to 112 nm wide, green light has a wavelength of 550 nm: no lens could show them.

- *What makes it bright or dark.* How many electrons a material gives off, how steep the place is, how near an edge is,
  and what stands between it and the detector. Bright rims are edges, where electrons get out through two faces. Gaps are
  dark because electrons get caught.
- *The cut* is a cross-section as a beam of ions would leave it. The oxide between the parts is etched back by 80 nm, as is
  often done, so that they stand out.
- *Where light ends.* At a picture width of 0.289 mm the light picture is replaced by the electron picture, from one frame to
  the next and with no blend, because nothing in between would be true. The number: the best lens in air (aperture 0.95)
  resolves 550 / (2 x 0.95) = 289 nm, and a thousand such details fill the picture.
- *Finding the parts.* Grey tells them apart badly. A separate look, "Parts", paints storage capacitor, transistor, word
  line and bit line in four colours, under the heading "Added colour".
- *Yields disagree between laboratories.* At 2 keV silicon was measured between 0.27 and 1.58. The table gives the range
  and the value that was taken. None was found for zirconium oxide, so 1.0 is chosen.

## No value has changed

[same-values.txt](same-values.txt): all 243 recorded files of a run, curves and states, are the same as before stage 1, bit
by bit. What is
drawn for the eye is a separate set of solids that no solver reads, and every card says so. A gate checks that no drawn
part lies farther than 45 µm from its place in the solvers' geometry, 1 nm under electrons. Left out are ink, solder and
the ends of the capacitors, and under electrons the etched oxide, because only the eye has them in that shape.

## Is the light right?

Screen against our double-precision tracer, limit 2 %:

| | RMS | Expected from noise alone |
|---|---|---|
| Board | 0.87 % | 0.96 % |
| Chip and capacitors | 1.08 % | 0.98 % |
| Supply pad | 1.01 % | 1.00 % |
| Via | 1.13 % | 0.99 % |
| Power plane | 0.96 % | 0.98 % |
| Package contact | 0.94 % | 0.99 % |
| Bare die with array, in light | 0.97 % | 0.97 % |
| Array from close by, electrons | 1.05 % | 1.07 % |
| Memory cell, electrons | 1.20 % | 1.09 % |

Electrons against formulas on simple shapes, limit 2 %:

| | Largest or RMS difference |
|---|---|
| Brightness of a flat face at 0 to 80° of tilt | 0.05 % |
| Glow of an edge, 1 to 63 nm away | 0.40 % |
| Shadow beside a wall 0.4 µm high | 1.52 % |

Against Mitsuba 3.10.0: layered film, bumps, lens and, new, clear oxide on silicon, all below 1 %
([R02](../r02/REPORT.md)). Not compared with any outside program: the electron pictures, the memory array's colours, glass
filaments and dust.

## Speed

Measured in the real window, 1920 x 1018 on a 60 Hz screen. The card was otherwise nearly idle: apart from the system's window
server, no other program used more than 4 % of it ([log](../window/look/1920x1080-card.txt)). Median / 95 % / 99 % of the time
from one picture to the next. "Moving" is a steady drag for 6 s, "at rest" 10 s ([raw](../window/look/1920x1080.json)).

| Stop | Moving, ms | At rest, ms | Refreshes missed, moving / at rest | Card done, 95 %, moving, ms | Pixels traced while moving, median (smallest to largest) | Samples after 1, 3, 10 s at rest |
|---|---|---|---|---|---|---|
| Board | 16.7 / 17.0 / 17.3 | 16.7 / 17.1 / 20.4 | 0.3 % / 0.2 % | 14.5 | 1680 x 896 (1440 x 768 to 1920 x 1024) | 36, 146, 558 |
| Chip and capacitors | 16.7 / 17.2 / 17.5 | 16.7 / 17.0 / 17.2 | 0.3 % / 0.2 % | 13.2 | 1200 x 640 (960 x 512 to 1920 x 1018) | 17, 48, 156 |
| Supply pad | 16.7 / 16.9 / 17.1 | 16.7 / 16.9 / 17.0 | 0.3 % / 0.0 % | 14.3 | 1200 x 640 (960 x 512 to 1920 x 1018) | 23, 62, 200 |
| Via | 16.7 / 16.9 / 17.1 | 16.7 / 16.8 / 17.0 | 0.6 % / 0.0 % | 13.6 | 1200 x 640 (720 x 384 to 1920 x 1018) | 14, 44, 149 |
| Return plane from below | 16.7 / 16.9 / 17.7 | 16.7 / 17.0 / 22.1 | 0.3 % / 0.5 % | 15.2 | 1440 x 768 (960 x 512 to 1920 x 1024) | 24, 87, 351 |
| Package contact | 16.7 / 16.9 / 17.1 | 16.7 / 17.2 / 33.4 | 0.3 % / 4.5 % | 13.6 | 1200 x 640 (960 x 512 to 1920 x 1018) | 10, 27, 87 |
| Memory array | 16.7 / 17.0 / 17.1 | 16.6 / 17.0 / 17.1 | 0.0 % / 0.0 % | 11.5 | 1920 x 1024 (1920 x 1018 to 1920 x 1024) | 133, 373, 1025 |
| Memory cell | 16.7 / 17.1 / 17.2 | 16.7 / 16.9 / 17.1 | 0.0 % / 0.3 % | 13.5 | 1440 x 768 (1200 x 640 to 1920 x 1024) | 32, 92, 301 |
| Memory array, volts | 16.7 / 16.9 / 18.0 | 16.6 / 16.9 / 17.1 | 0.3 % / 0.3 % | 11.9 | 1920 x 1024 (1920 x 1018 to 1920 x 1024) | 142, 380, 1024 |
| Memory cell, volts | 16.7 / 17.1 / 26.9 | 16.7 / 17.2 / 17.4 | 1.1 % / 0.0 % | 14.3 | 1440 x 768 (1200 x 640 to 1920 x 1018) | 26, 86, 296 |

0.3 % is one picture in six seconds. At rest the picture is always drawn at full size and gets finer with every sample. At the
package contact 4.5 to 6.3 % of the refreshes come late then, in four runs. That is by design: nothing moves, so a strip of the
picture may take two refreshes. After stage 1 it was 0 %.

**Sharpness while moving**, median size of the traced picture:

| Stop | Before stage 1 | After stage 1 | Now |
|---|---|---|---|
| Board | 1920 x 1024 | 1680 x 896 | 1680 x 896 |
| Chip and capacitors | - | 960 x 512 | 1200 x 640 |
| Supply pad | 1680 x 896 | 960 x 512 | 1200 x 640 |
| Via | 1440 x 768 | 1200 x 640 | 1200 x 640 |
| Return plane from below | 1920 x 1018 | 1680 x 896 | 1440 x 768 |
| Package contact | 1440 x 768 | 480 x 256 | 1200 x 640 |
| Memory array | 1200 x 640 | 960 x 512 | 1920 x 1024 |
| Memory cell | 960 x 512 | 720 x 384 | 1440 x 768 |
| Memory array, volts | 1200 x 640 | 960 x 512 | 1920 x 1024 |
| Memory cell, volts | 960 x 512 | 960 x 512 | 1440 x 768 |

- The cell and the array are now traced at more pixels than before stage 1. In light and from afar the array is even drawn at
  full size.
- **The package contact misses its goal by one step**: 1200 x 640 instead of 1440 x 768. Three repeats gave 1200, 960 and
  1200 pixels in width, with 0.3, 1.4 and 0.0 % of the refreshes missed. A frame at 1440 x 768 takes 12.0 to 17.9 ms without
  a window, and only 16.7 ms are there ([raw](../window/look/whole-frame.txt)).
- What helped: each feature (film, glass cloth, measured paint, stacked layers, electrons) is now compiled out where a view
  has none of it. Together with fewer rays after the first bounce this brought a frame of the contact from 21.6 ms down to those
  12.0 to 17.9 ms. More cannot be left out there: the cut shows green film and glass cloth too.
- With another program filling the card, most stops drop by one or two sizes and up to 1.9 % of the refreshes are missed while
  moving ([raw](../window/look/1920x1080-busy.json)).

**From moving to finished.** Pieces of chip, package contact and memory cell at their true pixels. The left column is traced at
960 x 512, as in the motion gates. The window now traces these three stops finer than that.

![](seconds.png)

## What was wrong and is fixed

1. **Stripes in the moving picture**, also in stage 1. The correction for outdated light took a plain average over a square.
   Such an average answers ripples of a certain width with the wrong sign, so they grew from frame to frame. It showed on
   the table around the whole board. The motion check of stage 1 did not look at the board.
2. **Glitter over the array** where many cells share a pixel. Cells and the oxide between them were smoothed apart although
   each pixel sees both.
3. **One of my own shortcuts for speed** made edges wrong while moving, by up to 9 steps of lightness on the supply pad.
   The longer motion check found it, and it is gone.
4. **Two stop numbers** in the trips pointed at the wrong place, so they tested another stop than they named. All such
   numbers have names now.

## What still gives it away

1. **The board is empty.** Real boards are full of traces, planes and vias. No routing was added.
2. **Everything is too clean and regular.** No flux residue, scratches, fingerprints or crooked parts. The capacitors sit
   exactly straight and have the same solder joints. Real joints bulge and differ.
3. **The legend** has perfect strokes of one width.
4. **The sections are too neat.** No smear of copper, no torn glass, no scratches from polishing. Cut copper is paler than in
   the photograph.
5. **The moulding compound holds too few grains.** About four tenths of the face; real compounds hold up to about three
   quarters by volume, much of it finer than shown.
6. **The power plane is plain.** One even sheet of copper with holes, no scratches and no stains.
7. **The bare die has no wiring.** The layout file holds the array, its window and the lands of the posts, and nothing else. A
   real die is covered with patterns.
8. **The cell is ideal.** Word lines have sharp corners, all cells have the same size apart from 1.6 nm of unevenness, and the
   gate oxide is not etched. A real picture also shows bright and dark halos where glass charges up, and faint shades between
   doped and plain silicon. Neither is modelled.
9. **While moving, every picture is softer.** Dots in the solder and single glass threads vanish, and dark spots drift between the
   cells. About a second after you stop, the shapes are sharp; after three seconds the dots are back.

## Known limits

- 32 of the 60 rows in the surface table are chosen. 14 are measured, 2 are fitted to measured spectra of real boards, 8 come from
  data sheets and 4 are calculated. How the pictures compare with real boards: [first](photographs.md) and [second round](photographs-2.md).
- Three colour channels in the tracer. Only the die's colours were worked out from the spectrum.
- Light that has bounced meets simplified shapes: flat film, no filaments.
- The film is one surface. Where it stands free over a gap, light from below its rim is missing.
- Light that the rows of the array bend aside is left out. A real array shows rainbows at some angles.
- No free picture of a cell cut from top to bottom was found. The electron view was held against pictures from above only.
