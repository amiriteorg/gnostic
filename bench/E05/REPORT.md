# E05: what the viewport shows, and how fast

**Question.** Does the picture in the window show the true geometry in the right light, at 60 pictures a second?

**Answer.** Yes for the light and the geometry. For speed, nearly: the window keeps the 60 Hz of the screen at every stop,
with a median of 16.7 ms and at most 1.7 % of the refreshes missed while moving and 2.0 % at rest, on a computer that was
busy with other work. The docket's 16.7 ms at 95 % is missed by a little, 16.8 to 17.6 ms while moving, because frames arrive
a few tenths early or late around the beat of the screen.

What every stop looks like since it is drawn as a photograph, or as an electron microscope would show it, is in
[look/REPORT.md](look/REPORT.md). The line around the selected part, and the time for a frame since the signal traces were
added, are in [outline/REPORT.md](outline/REPORT.md).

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
| Board | 16.7 / 16.9 / 17.1 | 16.7 / 16.9 / 17.0 | 0.0 % / 0.0 % | 14.0 | 1920 x 1024 (1920 x 1018 to 1920 x 1024) | 91, 244, 777 |
| Chip and capacitors | 16.7 / 17.0 / 17.1 | 16.7 / 17.0 / 17.1 | 0.0 % / 0.0 % | 11.6 | 1200 x 640 (960 x 512 to 1920 x 1018) | 29, 79, 254 |
| Edge connector | 16.7 / 17.0 / 17.1 | 16.7 / 17.0 / 17.2 | 0.0 % / 0.0 % | 14.4 | 1440 x 768 (1440 x 768 to 1920 x 1018) | 55, 148, 474 |
| Supply pad | 16.7 / 17.0 / 17.2 | 16.7 / 17.0 / 17.2 | 0.0 % / 0.0 % | 11.6 | 1200 x 640 (1200 x 640 to 1920 x 1018) | 29, 78, 248 |
| Via | 16.7 / 16.8 / 18.3 | 16.7 / 17.0 / 17.2 | 0.6 % / 0.0 % | 17.4 | 1680 x 896 (1440 x 768 to 1920 x 1024) | 28, 76, 244 |
| Return plane from below | 16.7 / 16.8 / 17.0 | 16.7 / 16.9 / 17.3 | 0.0 % / 0.0 % | 14.9 | 1920 x 1024 (1920 x 1018 to 1920 x 1024) | 72, 197, 621 |
| Package contact | 16.7 / 16.9 / 19.7 | 16.7 / 17.0 / 17.1 | 0.0 % / 0.0 % | 12.0 | 1200 x 640 (480 x 256 to 1920 x 1018) | 19, 51, 167 |
| Memory array | 16.7 / 17.0 / 17.2 | 16.6 / 16.9 / 17.1 | 0.0 % / 0.0 % | 11.2 | 1920 x 1024 (1920 x 1018 to 1920 x 1024) | 140, 403, 1024 |
| Memory cell | 16.7 / 17.0 / 17.2 | 16.7 / 17.0 / 17.1 | 0.0 % / 0.3 % | 14.2 | 1680 x 896 (1680 x 896 to 1920 x 1024) | 56, 168, 565 |
| Memory array, volts | 16.7 / 16.9 / 17.0 | 16.6 / 16.9 / 17.0 | 0.0 % / 0.0 % | 10.9 | 1920 x 1024 (1920 x 1018 to 1920 x 1024) | 145, 401, 1024 |
| Memory cell, volts | 16.7 / 16.9 / 17.1 | 16.7 / 16.9 / 17.0 | 0.0 % / 0.0 % | 13.8 | 1920 x 1024 (1920 x 1018 to 1920 x 1024) | 68, 185, 587 |

**Window 1440 x 900**

| Stop | Moving, ms | At rest, ms | Refreshes missed, moving / at rest | Card done, 95 %, moving, ms | Pixels traced while moving, median (smallest to largest) | Samples after 1, 3, 10 s at rest |
|---|---|---|---|---|---|---|
| Board | 16.7 / 17.0 / 17.3 | 16.7 / 16.9 / 17.0 | 0.3 % / 0.0 % | 9.9 | 1440 x 904 (1440 x 900 to 1440 x 904) | 121, 348, 1024 |
| Chip and capacitors | 16.7 / 17.0 / 17.1 | 16.7 / 16.9 / 17.1 | 0.0 % / 0.0 % | 14.5 | 1080 x 680 (1080 x 680 to 1440 x 904) | 46, 126, 403 |
| Edge connector | 16.7 / 16.9 / 17.3 | 16.7 / 16.9 / 17.1 | 0.0 % / 0.0 % | 12.1 | 1440 x 904 (1440 x 900 to 1440 x 904) | 78, 216, 694 |
| Supply pad | 16.7 / 17.0 / 17.2 | 16.7 / 17.0 / 17.1 | 0.0 % / 0.0 % | 15.3 | 904 x 568 (720 x 456 to 1440 x 900) | 35, 95, 308 |
| Via | 16.7 / 16.9 / 17.0 | 16.7 / 16.9 / 17.1 | 0.0 % / 0.0 % | 12.2 | 1440 x 904 (1440 x 900 to 1440 x 904) | 34, 94, 304 |
| Return plane from below | 16.7 / 16.9 / 17.0 | 16.7 / 17.1 / 17.3 | 0.0 % / 0.3 % | 9.6 | 1440 x 904 (1440 x 900 to 1440 x 904) | 102, 288, 938 |
| Package contact | 16.7 / 17.0 / 17.2 | 16.7 / 17.0 / 17.1 | 0.0 % / 0.0 % | 13.7 | 1080 x 680 (904 x 568 to 1440 x 900) | 32, 86, 274 |
| Memory array | 16.7 / 17.1 / 18.6 | 16.6 / 17.0 / 17.1 | 1.7 % / 0.0 % | 10.5 | 1440 x 904 (1440 x 900 to 1440 x 904) | 139, 422, 1024 |
| Memory cell | 16.7 / 17.0 / 17.4 | 16.7 / 17.0 / 17.3 | 0.6 % / 0.2 % | 14.1 | 1440 x 904 (1440 x 900 to 1440 x 904) | 98, 255, 827 |
| Memory array, volts | 16.7 / 16.9 / 17.0 | 16.5 / 16.9 / 17.1 | 0.0 % / 0.0 % | 9.3 | 1440 x 904 (1440 x 900 to 1440 x 904) | 177, 495, 1024 |
| Memory cell, volts | 16.7 / 16.9 / 17.1 | 16.7 / 17.0 / 17.1 | 0.0 % / 0.0 % | 10.7 | 1440 x 904 (1440 x 900 to 1440 x 904) | 99, 269, 865 |

Source `a8b8de47`, one run each. No other program of ours used the card (large window: [raw](window/traces/1920x1080.json),
[card](window/traces/1920x1080-card.txt); small one: [raw](window/traces/1440x900.json), [card](window/traces/1440x900-card.txt)).
Smoothing ends at 1024 samples, and so does the count.

**A Windows laptop with an NVIDIA RTX 5070 Ti**, driver 576.65, Vulkan, 120 Hz screen of 2880 x 1800. Source `ad68f70d`, from
before the changes to the search trees, the rows at rest, the size of the picture and the shorter shaders, against
`a8b8de47`. Runs of the two took turns: two each at 1920 x 1080, one each at 2880 x 1800. A share of 0.4 % missed means none,
since the screen says 120 Hz and runs at about 119.5.

| Stop | 1920 x 1080: moving picture | missed, moving | samples after 10 s at rest | missed, at rest | 2880 x 1800: moving picture | missed, moving | samples after 10 s at rest | missed, at rest |
|---|---|---|---|---|---|---|---|---|
| Board | 480 x 272, now 1200 x 680 | 0.4, now 0.5 % | 202, now 464 | 0.4, now 0.4 % | 720 x 456, now 1080 x 680 | 0.4, now 0.4 % | 72, now 196 | 0.9, now 0.4 % |
| Chip and capacitors | 480 x 272 | 6.0, now 0.4 % | 46, now 134 | 0.4, now 0.6 % | 720 x 456 | 38.6, now 0.4 % | 21, now 56 | 6.2, now 0.5 % |
| Edge connector | 480 x 272, now 1200 x 680 | 0.4, now 0.4 % | 155, now 322 | 0.4, now 0.5 % | 720 x 456, now 1080 x 680 | 0.4, now 0.4 % | 67, now 131 | 3.5, now 0.4 % |
| Supply pad | 480 x 272, now 720 x 408 | 0.4, now 0.4 % | 55, now 150 | 1.8, now 0.4 % | 720 x 456 | 34.9, now 0.5 % | 22, now 58 | 5.6, now 0.4 % |
| Via | 480 x 272, now 960 x 544 | 0.4, now 0.4 % | 40, now 128 | 3.3, now 0.4 % | 720 x 456 | 20.2, now 0.4 % | 13, now 48 | 3.3, now 0.4 % |
| Return plane from below | 960 x 544, now 1200 x 680 | 0.4, now 0.4 % | 205, now 403 | 0.5, now 0.5 % | 720 x 456, now 1080 x 680 | 0.4, now 0.4 % | 90, now 142 | 2.2, now 0.4 % |
| Package contact | 480 x 272 | 26.1, now 0.4 % | 23, now 104 | 5.6, now 0.4 % | 720 x 456 | 46.8, now 0.4 % | 12, now 45 | 7.0, now 1.0 % |
| Memory array | 1440 x 816 | 0.4, now 0.4 % | 726, now 1024 | 0.4, now 0.0 % | 1080 x 680 | 0.4, now 0.6 % | 312, now 398 | 13.7, now 0.4 % |
| Memory cell | 960 x 544, now 1200 x 680 | 0.4, now 0.4 % | 188, now 404 | 0.4, now 0.4 % | 720 x 456, now 1080 x 680 | 0.4, now 0.4 % | 81, now 166 | 1.4, now 2.2 % |
| Memory array, volts | 1200 x 680, now 1440 x 816 | 0.4, now 0.4 % | 728, now 1024 | 0.5, now 0.0 % | 1080 x 680 | 0.4, now 0.4 % | 296, now 298 | 21.0, now 0.4 % |
| Memory cell, volts | 960 x 544 | 0.4, now 0.4 % | 187, now 405 | 0.4, now 0.4 % | 720 x 456, now 1080 x 680 | 0.4, now 0.4 % | 82, now 160 | 0.6, now 0.4 % |

Three values that looked worse were measured again, taking turns with the older version. The memory cell at rest missed 0.35
to 0.50 % in five more runs, the older one 0.40 to 0.48 %. The chip at rest missed 0.44 to 0.68 %, the older one 0.37 to 0.63 %.
The array in motion at 2880 x 1800 missed 0.41 to 0.71 % in twelve runs, 0.50 % on average, the older one 0.44 %: one or two
refreshes more in four of the twelve, mostly with a larger picture. The card ran at only about 190 MHz of 3090 and 31 to 37 W in all
of these runs, by its own power limit. The comparison is fair, but the card can do more. Another window lay over ours.

- **Without waiting for the screen**, measured with the earlier look, the slowest stop at the large size takes 5.9 ms in the middle and 7.1 ms at 95 %. So
  the time above 16.7 ms is the beat of the screen and not a lack of speed ([table](window/1920x1080-free.json)). In that
  mode frames queue up, and the memory was traced at only 480 x 256 pixels while moving.
- **While you move**, the picture is traced at fewer pixels where it has to be. One pixel in four of it is lit in every
  frame; the rest is carried over from the frames before and smoothed. At rest it is always drawn at full size, and
  smoothing ends after 1024 samples. Light may bounce 8 times in both. How far the moving picture is from the one at rest has its
  own gates for all nine stops and one view between two of them ([motion](gates/motion.json), 51 of 51).
- **At rest** new samples and the filter together may take 92 % of a refresh. Time that a frame gives up to the filter is made up in
  the following ones, and the rows of a frame come from all over the picture, since some parts of it cost twelve times as
  much as others. Before, a frame drew connected rows, was late where the dear ones began, and wasted time afterwards.
- **Stuck at a small picture.** The package contact was sometimes traced at only 480 x 256 pixels for a whole drag, though the
  card had time for more. A card with little to do slows its clock, so a small picture looks dear, and the window gave up a
  larger one after a single frame, before the card had sped up. Now it tries a larger one for 12 frames, and waits longer
  after every trial that failed. In the runs
  above its middle size was 1200 x 640 and 1080 x 680.
- **On a busy card**, measured with an earlier version. During one measurement another program took about half of the card. Before, up to 24 % of the
  refreshes were then missed ([before](window/before)). With a picture that gives way it was at most 0.6 % while moving and 2.1 % at
  rest ([busy](window/busy)). The load was not the same in both runs. With that program and a
  second, heavy one beside the window, missed refreshes on the board fell from 57 % to 23 %
  ([raw lines](window/overbooked.txt)), so a card that is overbooked still shows.
- **From input to the finished picture** our own work and the card take at most 18 ms at 95 %, at the via. That leaves out what
  an input waits before and after it: [From an input to the picture](#from-an-input-to-the-picture).
- **The card's own clock.** The size of the picture follows what the card needed for each frame. On this system the marks of
  a frame could be those of the frame before: 91 to 96 of 120 were. Every frame now has marks of its own, fetched once the
  card has finished, and a gate with a limit of 0 of 120 checks it. The first full pass failed that gate at one frame. The
  marks were right, but the time they were compared with was taken after the frame had been handed over, and the card does not
  wait for that. It is now taken before.
- The docket asks for 60 s after a warm-up. These rows are 6 and 10 s each.
- What else used the card is in the files ending in `-card.txt`.

## Specks while moving

At 1440 x 900 the package contact once failed the gate for specks in the moving picture. The gate compares the lightness L* of
a block of 8 x 8 pixels with the 49 blocks around it, less what the picture at rest does, and all but one block in a thousand
must stay below 5. It had looked at one turn of the eye only. In 24 turns the same stop went over the limit three times,
so both the picture and the gate were at fault.

**Cause.** Polished faces that mirror a lamp: the silicon die, a solder ball, bare copper. Each pixel threw its own dice. Now
and then a patch about 32 pixels wide got more light by chance than the ones beside it, the filter took that for a real
change of the light, and the whole patch was shifted for several frames. A smaller part were single pixels in almost black
places that caught the mirror image of the small key lamp at full strength. The size of the window is not the cause. At
1440 x 900 fewer areas are even, so that the third worst block already decides.

**Change.** While the eye moves, neighbouring pixels share their dice out evenly (Sobol's points, shuffled anew in every
frame). A highlight seen by way of another surface is at most four times as sharp as the choice of direction that led there.
The filter compares 25 neighbouring windows before it believes in a change. The gate now takes the worst of three turns,
and the pass runs it at 1440 x 900 as well as at 1920 x 1080.

Steps of L* over 24 turns, mean / worst, limit 5:

| Stop | 1440 x 900 before | now | 1920 x 1080 before | now |
|---|---|---|---|---|
| Board | 1.72 / 2.02 | 1.39 / 1.66 | 1.66 / 1.82 | 1.33 / 1.46 |
| Chip and capacitors | 1.55 / 2.65 | 1.20 / 1.51 | 2.18 / 3.27 | 1.45 / 1.86 |
| Edge connector | 2.01 / 3.02 | 1.41 / 1.88 | 2.12 / 2.64 | 1.33 / 1.44 |
| Supply pad | 1.67 / 1.98 | 1.25 / 1.38 | 2.58 / 4.94 | 2.14 / 4.56 |
| Via | 1.95 / 2.76 | 1.41 / 2.18 | 2.52 / 3.74 | 1.32 / 1.57 |
| Return plane from below | 2.64 / 3.50 | 1.05 / 1.14 | 2.69 / 3.13 | 1.15 / 1.22 |
| Package contact | 3.78 / 5.94 | 1.59 / 3.35 | 3.85 / 4.64 | 1.84 / 3.69 |
| Memory array | 0.45 / 0.55 | 0.37 / 0.40 | 0.47 / 0.57 | 0.35 / 0.38 |
| Memory array, 0.25 mm of it | 2.86 / 3.55 | 2.80 / 3.19 | 2.85 / 3.11 | 2.86 / 3.32 |
| Memory cell | 0.37 / 0.46 | 0.37 / 0.49 | 0.45 / 0.65 | 0.46 / 0.62 |

The picture at rest is the same to the last byte at all nine stops. Frames in motion take 3 to 6 % longer, at rest 1 to 3 %.

**What did not work.** Shared dice alone left the turning board too dark, 0.970 of the light at rest where 0.98 is the limit;
with the step that compares windows it is 0.988, before all this it was 0.982. A shorter memory of the filter changed nothing.
A lower threshold for a real change made the picture flicker.

**What was left.** The supply pad at 1920 x 1080 still came close to the limit, 4.56 in the worst of 24 turns. That is inside
the drilled hole, where light arrives after several reflections. The next part is about it. The memory cell and the wide view
of the array flickered a little more than before, by at most 0.009 with a limit of 0.02.

### The drilled hole while moving

It looked blotchy, and it was also too dark and too green: 4 L* darker than at rest. No gate sees that, because the gate for
the brightness looks at the whole picture. The causes, each found by switching it off:

- **Weak light was given up early.** In motion a path that has lost strength since its first place seldom goes on. In the
  hole nothing is found for several bounces, so the few paths that got through each counted for a lot. Now a path is measured
  against the light it has found, and goes on while it is in the dark. There it also asks every lamp and not one for all.
- **Five bounces were too few**, 1.4 L*. Now there are eight, as at rest.
- **Mirrored lamps were blurred too widely**, 2 L*. Light gets lost on the way. A highlight seen by way of another surface may
  now be eight times as sharp as the choice of direction that led there, before it was four times.
- **The filter forgot too fast.** While the eye turned at the speed of a hand it rested on about half a sample per pixel.
  Now it remembers up to 2.5 times the angle where the samples around are noisy, and as before where they are calm.

Steps of L* while turning, mean / worst, limit 5:

| Stop | Turns | 1440 x 900 before | now | 1920 x 1080 before | now |
|---|---|---|---|---|---|
| Supply pad | 100 | | | 2.32 / 4.28 | 1.28 / 1.69 |
| Package contact | 100 | | | 2.11 / 5.76 | 1.54 / 2.14 |
| Board | 24 | 1.48 / 1.61 | 1.52 / 1.60 | 1.41 / 1.52 | 1.43 / 1.56 |
| Chip and capacitors | 24 | 1.20 / 1.43 | 1.22 / 2.65 | 1.46 / 1.75 | 1.34 / 1.67 |
| Edge connector | 24 | 1.48 / 2.23 | 1.53 / 2.49 | 1.35 / 1.54 | 1.40 / 1.55 |
| Supply pad | 24 | 1.22 / 1.33 | 1.19 / 1.26 | 2.27 / 3.55 | 1.30 / 1.50 |
| Via | 24 | 1.81 / 6.72 | 1.29 / 2.04 | 1.31 / 1.65 | 1.30 / 1.90 |
| Return plane from below | 24 | 1.03 / 1.10 | 1.01 / 1.09 | 1.16 / 1.23 | 1.13 / 1.20 |
| Package contact | 24 | 1.66 / 2.57 | 1.49 / 1.96 | 1.73 / 2.15 | 1.45 / 1.85 |
| Memory array | 24 | 0.37 / 0.40 | 0.37 / 0.40 | 0.35 / 0.37 | 0.35 / 0.38 |
| Memory array, 0.25 mm of it | 24 | 2.92 / 3.40 | 2.90 / 3.29 | 2.85 / 3.23 | 2.83 / 3.14 |
| Memory cell | 24 | 0.37 / 0.43 | 0.37 / 0.43 | 0.45 / 0.71 | 0.45 / 0.70 |

The version before went over the limit in 3 of 100 turns at the package contact and in 2 of 24 at the via, more often than three
turns in the gate would show. The new one never did. In the middle of the hole the picture now differs by 1.7 L* from turn to
turn instead of 3.7, and is 0.8 L* darker than at rest instead of 4.

No limit was changed and nothing asks which stop it is. The flicker is lower or the same at all ten views and both sizes. The
turning board is as bright as before, 0.989 of the light at rest. The return plane is a little darker, 0.988 instead of
0.990. The picture at rest is the same to the last byte. Together with the shorter programs below, a sample in motion takes 7
to 8 % less time than before at the board, the chip and the edge connector, 2 % less at the via and the return plane, 3 % more
at the supply pad and 5 % more at the package contact.

**What did not work.** A longer memory everywhere left a trail of a highlight on the board, 2.0 instead of 1.4. A memory that
goes by a pixel's own noise made the picture up to 3 L* darker, because a dark pixel then keeps its light longer than a bright
one. With the longer memory and no blur for mirrored lamps the package contact went up to 6.7. Two paths instead of one from places that no lamp
reaches gave a little less noise, but a sample then took 26 to 52 % more time than before.

## The first start

On the very first start the system has to translate the shaders. The window used to stay away until all of it was done. Now
it opens at once, says what it is preparing, and up to eight threads do the work.

| Apple M5 Pro, seconds after the start | Before | Now |
|---|---|---|
| Shaders new to the system: window | 1.48 | 0.60 |
| Shaders new to the system: first picture | 1.48 | 1.26 |
| Shaders known: first picture | 0.50 | 0.46 |

While it prepares, the longest frame takes 22 ms, and the window can be closed: the program ends 6 to 12 ms after
it is closed, also in the middle of a translation. The 22 ms were measured with an artificial delay in every shader, since
this system is done too soon. A shader that does not compile gives a message that can be read. Eight unit tests cover this.
The browser build compiles with the change but was not run in a browser.

On a Windows laptop with an NVIDIA RTX 5070 Ti (driver 576.65, Vulkan, window of 2880 x 1800 pixels) the driver needs far
longer. Before, the window was frozen for about 2.5 minutes. Source `8e65b2a5`, one first start and three later ones:

| Seconds after the start | First start | Later starts |
|---|---|---|
| Window visible | 0.08 | 0.09 to 0.13 |
| Window answers | 1.35 | 1.30 to 1.37 |
| First picture, everything ready | 84.4 | 1.30 to 1.37 |

The longest wait for a frame was 34 ms while the driver worked. Closed in the middle of it, the program ended after 0.27 s.
Two shaders take nearly all of the time, the picture in light 83 s and the picture made with electrons 72 s, side by side.
In the first 1.3 s the window was there but did not answer.

**Shorter programs.** On a laptop with an NVIDIA card under Windows the first picture took 84 s, nearly all of it for two
programs that are translated side by side. A driver may put a copy of a function wherever it is called, and the search for
what a ray meets was called from many places. So was the height of a shape's surface, with its noise and its films. Now the
light has one place that sends the rays along its path and one for all others, and the electrons have one in all.

| Once every call is replaced by its code | Light before | now | Electrons before | now | Names before | now |
|---|---|---|---|---|---|---|
| Places that search for what a ray meets | 6 | 2 | 6 | 1 | 1 | 1 |
| Places that work out a surface's height | 28 | 2 | 28 | 2 | 14 | 2 |
| Seconds in Mesa's software driver, two rounds | 20.6, 19.7 | 1.7, 1.1 | 16.4, 15.3 | 0.5, 0.4 | 4.1, 3.9 | 0.3, 0.2 |

On the NVIDIA card the first picture now comes after about 7 s instead of 84 s: 5.0 s for light
instead of 83, 3.7 s for electrons instead of 72, side by side. The 7 s are put together from the times of the parts. A unit test counts the places, so that they do not
come back unnoticed.
On the Apple M5 Pro a sample takes 5 to 28 % less time at rest and 7 to 17 % less in motion, at every stop. The picture of the
electrons is the same to the last byte. In that of the light at most one pixel in 60 000 is off by more than a thousandth.

The window first waited until the run was read, about 0.4 s here and 1.2 s on a slower machine. Now the run is read by a
thread of its own. The window is there 66 to 172 ms after it is asked for, says "Reading the run" if that takes longer than
150 ms, and answers within 38 to 110 ms until it is done (six starts, three of them with 1.5 s added). Closed in the middle
of reading, the program ends without waiting for the rest.

**The card is opened beside the window too.** On the Windows laptop the window was still visible for 1.2 to 1.5 s before it
answered, because its own thread opened the card. That is now done by a second thread.
Only the surface that is drawn on is still made by the window's thread, since on Windows no other gets the window's handle.
That takes 1.1 to 1.3 ms on the Apple M5 Pro and at most 1 ms on the laptop. The time that a window does not answer was also
measured too short before: it was counted only from the step after the one in which the window came. It now counts from the
window's first moment, so the 38 to 110 ms above do not compare with these:

| Apple M5 Pro, every shader known, milliseconds | Three starts | Card 2 x 0.8 s slower | Card 2 x 5 s slower |
|---|---|---|---|
| Window visible | 103 to 115 | 92 | |
| Card open | 218 to 234 | 1726 | |
| Run read | 502 to 521 | | |
| Longest without an answer | 64 to 70 | 65 | 52 |

The start is as fast as before: 43 starts of each version, taken in turns while other programs kept the machine busy, had
everything ready after 0.84 s in the median, before 0.89 s. One start out of 165 took 3.9 s. It did not happen again, and
why is not known. The 65 ms do not depend on the card: they are the system's own work when a program starts and the first
frame with text. On the busy machine they were 51 to 120 ms in twelve starts.

While the card was being opened with 1.6 s added, the window was resized, and the picture then had the new size. The close
button was pressed after 0.01, 0.3 and 1.1 s, and the program ended 175, 30 and 52 ms later. If the card cannot be opened,
the program ends after 0.6 s with "No usable GPU" and the reason. Until the card is open the window is empty. If that takes
more than 150 ms, its title says "gnostic: opening the graphics card".

On the Windows laptop, ten starts of each version in turns: the window first answers after 14 ms, before after 850 ms, and
everything is ready after 920 ms as before. Nothing went wrong when it was closed or resized meanwhile. Without a card the
program ends after 94 ms with "No usable GPU".

One silence of 269 to 305 ms was left there. Nearly all of it, 268 ms, was the step that sets the size of the surface: the
driver then makes a second device and loads libraries. This too is now done by the second thread, and by the window's own
only if the window has another size by then. On the Windows laptop, ten starts of each version in turns (source `01f1e924`
before, `ef2633b1` now): the silence went from 303 ms (294 to 316) to 6 ms (6 to 7), and everything is ready after 935 ms,
before after 954. Resized while the card was being opened, the window was silent for 14 to 25 ms in 7 starts. Closed
meanwhile, it ended within 74 ms in 12 starts. Frame times there, all stops three times in turns: missed refreshes, picture
size and samples stayed within the spread of the runs. The card ran at a low clock and a dialog of the system lay over the
screen in both versions, so these runs only compare the two. On the Mac the step takes 0.2 ms and stays with the window's thread, because it changes a layer of the window. Fifteen starts of
each version there took the same time, 469 ms in the median.

## From an input to the picture

The docket wants 95 of 100 inputs to be visible within 50 ms. **That is still not proven at 60 pictures a
second.** The Mac used here had only a virtual screen, and macOS then never says when it showed a picture; a window with
nothing but one colour in it gets no answer either. So these times end when the card has finished the picture. They also
begin late: the events were put into the program's own queue, since acting as a mouse needs a permission. What is missing on
both ends makes the whole longer, never shorter.

**Before**, 1440 x 900, until the card is done:

| Stop | Inputs | Median / 95 % / 99 % ms | Mean ms | Window hears of it | Frame begins | A picture is free | Program done | Card done |
|---|---|---|---|---|---|---|---|---|
| Board | 240 from rest | 34.4 / 42.3 / 44.4 | 34.5 | 8.3 | 0.1 | 15.7 | 0.9 | 9.5 |
| Board | 1178 moving | 34.6 / 42.3 / 44.8 | 34.6 | 8.6 | 0.1 | 14.1 | 2.1 | 9.7 |
| Package contact | 240 from rest | 38.5 / 46.3 / 47.1 | 38.7 | 8.8 | 0.0 | 16.1 | 0.7 | 13.1 |
| Package contact | 1183 moving | 38.0 / 45.9 / 47.0 | 38.2 | 8.5 | 0.1 | 14.7 | 1.5 | 13.3 |
| Memory cell | 240 from rest | 34.5 / 42.4 / 43.1 | 34.8 | 8.6 | 0.0 | 16.0 | 0.6 | 9.5 |
| Memory cell | 1183 moving | 33.9 / 42.1 / 44.0 | 33.8 | 8.9 | 0.1 | 13.9 | 2.2 | 8.7 |

**Now**, the same inputs:

| Stop | Inputs | Median / 95 % / 99 % ms | Mean ms | Window hears of it | Frame begins | A picture is free | Program done | Card done |
|---|---|---|---|---|---|---|---|---|
| Board | 240 from rest | 18.6 / 25.6 / 26.1 | 18.2 | 8.1 | 0.0 | 0.7 | 0.7 | 8.7 |
| Board | 1182 moving | 18.3 / 32.9 / 54.3 | 19.3 | 8.9 | 0.0 | 0.0 | 0.7 | 9.7 |
| Package contact | 240 from rest | 22.9 / 30.3 / 31.0 | 22.7 | 8.5 | 0.0 | 0.4 | 0.7 | 13.2 |
| Package contact | 1182 moving | 22.4 / 30.0 / 30.8 | 22.3 | 8.3 | 0.0 | 0.0 | 0.6 | 13.3 |
| Memory cell | 240 from rest | 17.7 / 26.4 / 26.9 | 18.1 | 7.4 | 0.0 | 0.6 | 0.6 | 9.5 |
| Memory cell | 1185 moving | 18.3 / 26.0 / 27.7 | 18.3 | 8.4 | 0.0 | 0.0 | 0.6 | 9.3 |

The last five columns are means that follow each other and add up. "From rest" is one input every 0.25 to 0.45 s, while the
picture gains samples. A picture that has all its samples was not measured. Of the 1200 inputs in each movement 14 to 20 changed
nothing, since the view turned to and fro and two of them within one frame can cancel.

An input used to wait twice for the same thing. While a frame waits until the screen gives a picture back, the window's
thread hears nothing, on average for half a refresh. The input then asked for the next frame, and that one waited again,
for nearly a whole refresh. Only then was the input taken in. Now a frame waits first, then lets in whatever was done
meanwhile, and only then draws. That saves about one refresh, 16 to 17 ms in the median, at every stop. Program and card
still need 9 to 14 ms.

In the row of the board in motion the card needed 25 to 58 ms, three times for some tenths of a second, most likely because
another program used it. Two more rounds at the board, old and new in turns ([rows](input/board-again.json)), were 13 to 18
ms shorter in the median. There 0 to 6.7 % of the inputs took more than 50 ms before, and 0.2 to 1.3 % now.

The picture cannot be on the screen before the next refresh after the card is done. With that alone, 95 of 100 inputs take
up to 33 ms now instead of 47 to 49, worked out from the same inputs, and 42 ms in the row of the board in motion. The
system still has to put the windows together, and one refresh for that would make it about 50 ms. So the limit **is still
not proven at 60 Hz**.

What it costs was measured with old and new in turns: three runs of all stops at 1920 x 1018, each with about 360 refreshes
in motion and 606 at rest in every row ([raw](window/inputs-first.json)). Middle of the three runs:

| Stop | 95 % of the frames, ms, moving | at rest | Refreshes missed in three runs, moving | at rest | Picture in motion | Samples at the end, three runs before | now |
|---|---|---|---|---|---|---|---|
| Board | 16.9 | 16.9 | 0 | 3, now 1 | 1920 x 1024 | 782 / 766 / 731 | 746 / 745 / 755 |
| Chip and capacitors | 16.9, now 17.0 | 17.0 | 0 | 5, now 4 | 1200 x 640 | 256 / 253 / 255 | 255 / 257 / 258 |
| Edge connector | 16.9 | 16.9, now 17.0 | 0, now 2 | 0 | 1680 x 896, now 1440 x 768 | 485 / 476 / 485 | 483 / 484 / 447 |
| Supply pad | 17.0 | 17.0, now 17.1 | 0 | 0, now 1 | 1200 x 640 | 248 / 240 / 248 | 250 / 247 / 231 |
| Via | 16.9, now 17.0 | 17.0 | 0, now 7 | 5, now 6 | 1680 x 896 | 245 / 240 / 240 | 243 / 225 / 215 |
| Return plane from below | 16.9, now 17.0 | 16.9 | 3, now 0 | 4, now 2 | 1680 x 896 | 640 / 643 / 574 | 642 / 632 / 449 |
| Package contact | 17.0, now 16.9 | 17.0 | 0 | 1, now 5 | 1200 x 640 | 170 / 169 / 170 | 169 / 170 / 154 |
| Memory array | 16.9, now 17.0 | 16.9 | 0 | 0 | 1920 x 1024 | 1025 / 1026 / 1025 | 1025 / 1025 / 1025 |
| Memory cell | 16.9 | 17.0, now 16.9 | 0 | 1 | 1680 x 896, now 1920 x 1024 | 565 / 575 / 576 | 580 / 567 / 583 |
| Memory array, volts | 17.0, now 16.9 | 16.9 | 0 | 0 | 1920 x 1024 | 1024 / 1026 / 1025 | 1025 / 1025 / 1024 |
| Memory cell, volts | 17.0 | 17.0 | 0, now 2 | 0 | 1920 x 1024 | 587 / 586 / 590 | 589 / 568 / 588 |

Four more turns each at the board, the return plane and the package contact and twelve more at the board are in the same
file. In all, 23 of 20 694 refreshes were missed in motion before and 19 of 20 702 now, and at rest 35 of 34 532 before and
41 of 34 520 now. Sizes and samples differ from run to run as much as from old to new. A first version took the time from
frame to frame only after the inputs had been let in. At rest it missed up to 3.3 % of the refreshes in single runs, the
old order up to 0.8 % in the same turns. So that time is now taken where the screen gives the picture back. The running
window was given 200 other sizes, three times, and nothing went wrong.

One picture less in the queue was tried too, at the package contact. The card is then late too often: 10.9 % of the
refreshes were missed from rest and 1.9 % in motion. It is not in the program.

The way for Windows needs neither a permission nor a real mouse. It builds there and its unit tests pass, but the first trial
rightly refused to press anything, because another window covered the screen. So there are no figures from Windows yet.

There and with `--by system` on the Mac the button of the real mouse is held down. How it comes up again was tried on the Mac
in a copy that writes every input down instead of sending it. It took 6 ms after the window was killed, 1 to 5 ms after the
program was interrupted, told to end or killed, 28 ms after it broke down itself, and 23 to 28 ms after another window was
sent to the front, each counted from the outside. No movement followed. On Windows this has only been compiled.

Method and command: [docs/native.md](../../docs/native.md#from-an-input-to-the-picture). Every input: before in
[inside.json](input/inside.json), now in [inside-after.json](input/inside-after.json).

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
- Only two graphics cards were tried, Apple's and one of NVIDIA under Windows. Under Linux what calculates was run,
  and the gates of the pictures on a driver that draws with the processor ([second machine](../machines/REPORT.md)).

## Repeat

```
cargo run --release -p gnostic-cli -- verify look --report bench/E05/gates
cargo run --release -p gnostic -- measure runs/base --size 1920x1080 --report bench/E05/window/look/1920x1080.json
cargo run --release -p gnostic -- motion runs/base --out DIR --size 1920x1080
cargo run --release -p gnostic-cli -- picture measured-ball --size 960x720 --samples 4096 --out bench/E05/ball.png
cargo run --release -p gnostic --example input-lag -- runs/base --by inside --report bench/E05/input/inside-after.json
cargo run --release -p gnostic-cli -- picture via --size 960x720 --samples 2048 --out bench/E05/via.png
```
