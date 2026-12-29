# E05: what the viewport shows, and how fast

**Question.** Does the picture in the window show the true geometry in the right light, at 60 pictures a second?

**Answer.** Yes for the light and the geometry. For speed, nearly: the window keeps the 60 Hz of the screen at every stop,
with a median of 16.7 ms and at most 1.1 % of the refreshes missed. The docket's 16.7 ms at 95 % is missed by a hair,
17.0 to 17.2 ms, because frames arrive a few tenths early or late around the beat of the screen.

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
([gates](gates/look.json), 34 of 34 passed). No denoising in the comparison.

| Stop | RMS radiance, limit 2 % | Expected from noise alone | Pixels that name another part |
|---|---|---|---|
| Board | 1.00 % | 0.99 % | 0 of 144000 |
| Supply pad | 0.88 % | 0.98 % | 0 of 144000 |
| Via | 0.99 % | 0.98 % | 1 of 144000 |
| Return plane from below | 1.00 % | 0.98 % | 2 of 144000 |
| Package contact | 0.99 % | 0.98 % | 0 of 144000 |
| Memory array | 1.06 % | 0.98 % | 53 of 144000 |
| Memory cell | 0.99 % | 0.97 % | 7 of 144000 |
| Inside the supply pad | 0.98 % | 0.99 % | 0 of 144000 |

The largest error in the place of a face is 0.0012 pixel, limit 0.02. A closed hole must stay dark; what gets in is
5.6e-06 of the light outside, limit 1e-4. Single precision loses about one ray in three million at the corners.

## Frame times

Measured in the real window on an Apple M5 Pro with a 60 Hz screen. Median / 95 % / 99 % of the time from one picture to
the next; "moving" is a steady drag for 6 s, "at rest" 4 s. "Volts" is the look with voltages painted on.

**Window as large as the screen allows, 1920 x 1018**

| Stop | Moving, ms | At rest, ms | Refreshes missed, moving / at rest | Card done, 95 %, moving, ms | Pixels traced while moving |
|---|---|---|---|---|---|
| Board | 16.7 / 17.1 / 17.3 | 16.7 / 17.1 / 17.4 | 0.8 % / 0.0 % | 13.3 | 1920 x 1024 |
| Supply pad | 16.7 / 17.1 / 17.4 | 16.7 / 17.1 / 17.3 | 0.3 % / 0.0 % | 12.3 | 1680 x 896 |
| Via | 16.7 / 17.1 / 17.2 | 16.7 / 17.2 / 17.3 | 0.0 % / 0.4 % | 12.4 | 1440 x 768 |
| Return plane from below | 16.7 / 17.2 / 17.4 | 16.7 / 17.1 / 17.3 | 1.1 % / 0.4 % | 12.4 | 1920 x 1018 |
| Package contact | 16.7 / 17.1 / 17.3 | 16.7 / 17.1 / 17.4 | 0.3 % / 0.0 % | 12.8 | 1440 x 768 |
| Memory array | 16.7 / 17.1 / 17.3 | 16.7 / 17.2 / 17.5 | 0.3 % / 0.4 % | 9.6 | 1200 x 640 |
| Memory cell | 16.7 / 17.1 / 17.3 | 16.7 / 17.1 / 17.2 | 0.0 % / 0.0 % | 9.9 | 960 x 512 |
| Memory array, volts | 16.7 / 17.2 / 17.3 | 16.7 / 17.2 / 17.3 | 0.0 % / 0.0 % | 10.5 | 1200 x 640 |
| Memory cell, volts | 16.7 / 17.2 / 17.4 | 16.7 / 17.2 / 24.7 | 0.5 % / 0.8 % | 10.9 | 960 x 512 |

**Window 1440 x 900**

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

- **Without waiting for the screen** the slowest stop at the large size takes 5.9 ms in the middle and 7.1 ms at 95 %. So
  the time above 16.7 ms is the beat of the screen and not a lack of speed ([table](window/1920x1080-free.json)). In that
  mode frames queue up, and the memory was traced at only 480 x 256 pixels while moving.
- **While you move**, the picture is traced at fewer pixels where it has to be, with 3 bounces, and smoothed. At rest it is
  always drawn at full size with 8 bounces, and the smoothing ends after 384 samples.
- **On a busy card.** During one measurement another program took about half of the card. Before, up to 24 % of the
  refreshes were then missed ([before](window/before)). Now the picture gives way: at most 0.6 % while moving and 2.1 % at
  rest ([busy](window/busy)). The load was not the same in both runs. With that program and a
  second, heavy one beside the window, missed refreshes on the board fell from 57 % to 23 %
  ([raw lines](window/overbooked.txt)), so a card that is overbooked still shows.
- **From input to the finished picture** our own work and the card take at most 16 ms at 95 %. The delay of mouse and
  screen comes on top and was not measured, so the 50 ms of the docket are not proven.
- The docket asks for 60 s after a warm-up. These rows are 4 to 6 s each, about 90 s for a window.
- What else used the card is in the files ending in `-card.txt`.

## What was wrong first

1. **Rays that started inside a hole passed through its wall**, in both tracers, so the light in every barrel was wrong.
   They agreed because both had the same mistake, and Mitsuba's scenes have no holes. The hundred trips of
   [E06](../E06/REPORT.md) found it. Both are fixed, and two new checks would catch it.
2. The gate for the place of a face measured along the ray. One pixel in 144000 that grazes a rim then counted as 2.7
   pixels off. It now asks how far the exact ray must move to meet the same face. The limit is unchanged.
3. The memory cell took about 60 ms a pass. The size of the picture in motion now follows the time the card needs.
4. The return plane was overexposed on its right side. Level cuts have their own lamps now.
5. Frame times fell apart when another program used the card, because the size of the picture followed only our own time
   there. It now also follows whether the last frame was finished in time.

## Limits

- Copper has measured optical constants. All other colours are chosen: L0. The geometry is L1.
- Three colour channels, no spectrum. No photograph was compared.
- Not run: pbrt-v4, other graphics cards, Windows, Linux.

## Repeat

```
cargo run --release -p gnostic-cli -- verify look --report bench/E05/gates
cargo run --release -p gnostic -- measure runs/base --size 1440x900 --report bench/E05/window/1440x900.json
cargo run --release -p gnostic-cli -- picture measured-ball --size 960x720 --samples 4096 --out bench/E05/ball.png
cargo run --release -p gnostic-cli -- picture via --size 960x720 --samples 2048 --out bench/E05/via.png
```
