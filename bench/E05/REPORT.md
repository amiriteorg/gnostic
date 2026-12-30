# E05: what the viewport shows, and how fast

**Question.** Does the picture in the window show the true geometry in the right light, at 60 pictures a second?

**Answer.** Yes for the light and the geometry. For speed, nearly: the window keeps the 60 Hz of the screen at every stop,
with a median of 16.7 ms and at most 0.6 % of the refreshes missed while moving (1.1 % at the cell with voltages painted on).
The docket's 16.7 ms at 95 % is missed by a hair, 16.9 to 17.2 ms, because frames arrive a few tenths early or late around the
beat of the screen.

What every stop looks like since it is drawn as a photograph, or as an electron microscope would show it, is in
[look/REPORT.md](look/REPORT.md).

| Part | State | Evidence |
|---|---|---|
| Path reference without a window | done, double precision, on the exact solids | [r02/REPORT.md](r02/REPORT.md) |
| The same tracer on the graphics card for the window | done, single precision | gates below |
| Material ball | done, measured paint against Mitsuba | [r02/REPORT.md](r02/REPORT.md), [picture](ball.png) |
| Via section | done | [picture](via.png) |

![Material ball](ball.png)
![A via cut open](via.png)

## Light and geometry

Every stop of the journey, and a view from inside the supply pad, drawn by the window's tracer and by the reference
([gates](gates/look.json), 95 of 95 passed). No denoising in the comparison. "As it looks" is what the window shows, in
light or, for the last two rows, with electrons; the other rows are the plain solids, which stand where the solvers'
parts are.

| Stop | RMS radiance, limit 2 % | Expected from noise alone | Pixels that name another part |
|---|---|---|---|
| Board | 1.18 % | 1.03 % | 0 of 144000 |
| Chip and capacitors | 0.98 % | 0.99 % | 1 of 144000 |
| Edge connector | 1.02 % | 0.98 % | 0 of 144000 |
| Supply pad | 0.91 % | 0.97 % | 6 of 144000 |
| Via | 0.96 % | 0.97 % | 3 of 144000 |
| Return plane from below | 0.97 % | 0.97 % | 2 of 144000 |
| Package contact | 1.04 % | 0.99 % | 2 of 144000 |
| Memory array | 1.06 % | 0.98 % | 53 of 144000 |
| Memory cell | 1.02 % | 0.98 % | 3 of 144000 |
| Inside the supply pad | 1.10 % | 1.08 % | 0 of 144000 |
| Board, as it looks | 1.11 % | 1.03 % | 0 of 144000 |
| Chip and capacitors, as it looks | 0.88 % | 1.09 % | 4 of 144000 |
| Edge connector, as it looks | 1.00 % | 0.98 % | 0 of 144000 |
| Supply pad, as it looks | 1.00 % | 0.99 % | 7 of 144000 |
| Via, as it looks | 1.03 % | 1.03 % | 4 of 144000 |
| Return plane from below, as it looks | 0.96 % | 0.98 % | 2 of 144000 |
| Package contact, as it looks | 0.96 % | 1.00 % | 1 of 144000 |
| Memory array, as it looks | 0.97 % | 0.98 % | 15 of 144000 |
| Memory array, 6 um of it, as it looks | 1.05 % | 1.08 % | 48 of 144000 |
| Memory cell, as it looks | 1.20 % | 1.07 % | 4 of 144000 |

The largest error in the place of a face is 0.0078 pixel, limit 0.02. A closed hole must stay dark; what gets in is
2.5e-06 of the light outside, limit 1e-4. Single precision loses about one ray in three million at the corners.

The plain solids are measured in an even light, the one they always had. The small lamps of the dark room hardly reach
into a hole: there, 65536 samples on the card and 32768 in the reference still left 15 % of noise.

**Electrons.** The formula of the picture was held against simple shapes whose brightness can be worked out by hand, limit
2 %:

| Shape | Difference | Worked out with |
|---|---|---|
| Brightness of a flat face at 0 to 80° of tilt | 0.05 % | the integral over the depth of the beam, by hand |
| Glow of an edge, 1 to 63 nm away | 0.40 % | a sum over a quarter space, by hand |
| Shadow beside a wall 0.4 µm high | 1.52 % | the view factor of a strip |

What the numbers of the materials are worth is another question: laboratories disagree by a factor of two or more
([list](look/surfaces.md)).

## Frame times

Measured in the real window on an Apple M5 Pro with a 60 Hz screen. Median / 95 % / 99 % of the time from one picture to
the next; "moving" is a steady drag for 6 s, "at rest" 10 s. "Volts" is the look with voltages painted on.

**Window as large as the screen allows, 1920 x 1018**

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

Source `5e61a919`, before the stop at the memory cell was moved a little farther away, with the card otherwise nearly idle ([raw](window/look/1920x1080.json), [what used the card](window/look/1920x1080-card.txt)).

**Window 1440 x 900, measured with the earlier look** (source `042b5ef5`; not measured again)

| Stop | Moving, ms | At rest, ms | Refreshes missed, moving / at rest | Card done, 95 %, moving, ms | Pixels traced while moving |
|---|---|---|---|---|---|
| Board | 16.7 / 17.1 / 17.4 | 16.5 / 17.0 / 17.3 | 0.3 % / 0.0 % | 10.6 | 1440 x 904 |
| Supply pad | 16.7 / 17.0 / 17.2 | 16.7 / 17.2 / 17.3 | 0.0 % / 0.4 % | 10.9 | 1440 x 904 |
| Via | 16.7 / 17.2 / 17.3 | 16.7 / 17.2 / 17.3 | 0.3 % / 0.0 % | 12.1 | 1440 x 904 |
| Return plane from below | 16.7 / 17.1 / 17.2 | 16.7 / 17.2 / 17.3 | 0.0 % / 0.4 % | 10.0 | 1440 x 904 |
| Package contact | 16.7 / 17.2 / 17.3 | 16.7 / 17.1 / 17.4 | 0.3 % / 0.4 % | 11.4 | 1440 x 904 |
| Memory array | 16.7 / 17.1 / 17.5 | 16.6 / 17.2 / 17.3 | 0.5 % / 0.0 % | 11.3 | 1264 x 792 |
| Memory cell | 16.7 / 17.1 / 17.3 | 16.7 / 17.2 / 17.3 | 0.0 % / 0.0 % | 10.3 | 904 x 568 |
| Memory array, volts | 16.7 / 17.2 / 17.5 | 16.7 / 17.2 / 17.4 | 1.1 % / 0.4 % | 11.3 | 1264 x 792 |
| Memory cell, volts | 16.7 / 17.2 / 21.5 | 16.7 / 17.2 / 17.3 | 1.1 % / 0.0 % | 10.0 | 904 x 568 |

- **Without waiting for the screen**, measured with the earlier look, the slowest stop at the large size takes 5.9 ms in the middle and 7.1 ms at 95 %. So
  the time above 16.7 ms is the beat of the screen and not a lack of speed ([table](window/1920x1080-free.json)). In that
  mode frames queue up, and the memory was traced at only 480 x 256 pixels while moving.
- **While you move**, the picture is traced at fewer pixels where it has to be. One pixel in four of it is lit in every
  frame, with 5 bounces; the rest is carried over from the frames before and smoothed. At rest it is always drawn at full
  size with 8 bounces, and smoothing ends after 1024 samples. How far the moving picture is from the one at rest has its
  own gates for all nine stops and one view between two of them ([motion](gates/motion.json), 50 of 50).
- **Dearer than before.** The new surfaces cost time where the board is in view. Compared with the earlier look, the board, the
  pad, the via, the power plane and the package contact are traced one or two sizes smaller while moving. The memory array and the cell are traced at more pixels than before
  ([sizes](look/REPORT.md#speed)).
- **At rest** 4.5 to 6.3 % of the refreshes at the package contact come late. Nothing moves then, so a strip of the picture may take
  two refreshes.
- **On a busy card.** During one measurement another program took about half of the card. Before, up to 24 % of the
  refreshes were then missed ([before](window/before)). Now the picture gives way: at most 0.6 % while moving and 2.1 % at
  rest ([busy](window/busy)). The load was not the same in both runs. With that program and a
  second, heavy one beside the window, missed refreshes on the board fell from 57 % to 23 %
  ([raw lines](window/overbooked.txt)), so a card that is overbooked still shows.
- **From input to the finished picture** our own work and the card take at most 17 ms at 95 %. The delay of mouse and
  screen comes on top and was not measured, so the 50 ms of the docket are not proven.
- The docket asks for 60 s after a warm-up. These rows are 6 and 10 s each.
- What else used the card is in the files ending in `-card.txt`.

## What was wrong first

1. **Rays that started inside a hole passed through its wall**, in both tracers, so the light in every barrel was wrong.
   They agreed because both had the same mistake, and Mitsuba's scenes have no holes. The hundred trips of
   [E06](../E06/REPORT.md) found it. Both are fixed, and two new checks would catch it.
2. The gate for the place of a face measured along the ray. One pixel in 144000 that grazes a rim then counted as 2.7
   pixels off. It now asks how far the exact ray must move to meet the same face. The limit is unchanged.
3. The memory cell took about 60 ms a pass. The size of the picture in motion now follows the time the card needs.
4. The return plane was overexposed on its right side. Level cuts have their own lamps now.
5. The moving picture grew stripes on even areas, and glittered over the array. The gates looked at three stops and at
   blocks of 40 pixels only. They now look at every stop and at blocks of 8 pixels, and find both.
6. Frame times fell apart when another program used the card, because the size of the picture followed only our own time
   there. It now also follows whether the last frame was finished in time.

## Limits

- Copper, gold and silicon have measured optical constants. Most other surfaces are chosen: L0
  ([list](look/surfaces.md)). The geometry is L1.
- Three colour channels. Only the colours of the bare die were worked out from the whole spectrum. Photographs were
  compared by eye only.
- Not run: pbrt-v4, other graphics cards, Windows. Under Linux only what calculates was run, and `optics` in software
  ([second machine](../machines/REPORT.md)).

## Repeat

```
cargo run --release -p gnostic-cli -- verify look --report bench/E05/gates
cargo run --release -p gnostic -- measure runs/base --size 1920x1080 --report bench/E05/window/look/1920x1080.json
cargo run --release -p gnostic -- motion runs/base --out DIR --size 1920x1080
cargo run --release -p gnostic-cli -- picture measured-ball --size 960x720 --samples 4096 --out bench/E05/ball.png
cargo run --release -p gnostic-cli -- picture via --size 960x720 --samples 2048 --out bench/E05/via.png
```
