# The line around the selected part, and the time for a frame

**Question.** Does the orange line show where the selected part ends, and is the picture as fast again as before the
signal traces?

**Answer.** The line: yes, at all nine stops and for a trace, a via and the printed letters by themselves. The time: yes,
with one view right at the limit. A whole frame with the part selected takes 0.80 to 1.04 times as long as before the
traces, where 1.05 is allowed. The tight view is the board in motion at 960 x 544: 1.03 to 1.04 in eight repeats, but
1.05 and 1.06 in two longer runs while another program kept the card busier.

Source `530c852e`. Apple M5 Pro. Another program used the card nearly all the time, so everything here was timed without a
window, one frame of each version in turn. The full pass and the times in a real window followed with source `32ba4fe0`:
[pass](../../pass/20261230T0753Z-32ba4fe04857/TABLE.md), [frame times](../REPORT.md#frame-times).

## The line

![Before and now](stops.png)
![A trace, a via and the letters](parts.png)

Before, the line went around everything on the screen that had another name than the part. The solder mask is one part, so
every letter, pad and chip on it got its own line. Now the part is also looked at by itself, as if nothing else were
there. The line runs where it ends, or where it bends away below something else. Where the same face simply goes on
underneath, as below a letter, there is none.

The new gate `gnostic-cli verify outline` has 42 checks on 14 parts, all passed ([raw](gates/outline.json)). What is right
is worked out in double precision from the part alone, not taken from the shader:

| Check | Limit | Worst |
|---|---|---|
| Line where the part does not end | 1 % of the line | 0.5 % (ball of the package contact, 7 of 1350 pixels) |
| Visible end of the part without a line | 1 % of that end | 0.1 % (chip, 1 of 917 pixels) |
| Line found while the eye moves against the line found at rest | 1 % of the line | 0 pixels at all 14 |

The third check was tried with a mistake put in on purpose; it then failed at 9 of 14 parts.

By the old rule 644 of 2645 pixels of line would be wrong on the board, 516 of 2495 at the return plane, 96 of 1043 at the
via and 8197 of 8942 at the memory cell.

Where a trace runs on into its next stretch, or a land into the barrel of its via, the copper has no end that one could
see. There the gate accepts the line on either side.

## Time for a whole frame

**With the line**, the filter, the overlays and the panels, and the stop's part selected. From the version before the
traces (`26c2d3e`) to this one. In bold the ratio of the fastest quarter of the frames, which other programs disturb
least; in brackets the ratio of the median pair. 225 frames of each ([raw](speed/frames.tsv)).

| Stop | Window 1920 x 1080, moving, 1440 x 816 | The same, 960 x 544 | Window 2880 x 1800, moving, 1080 x 680 | The same, at rest |
|---|---|---|---|---|
| Board | 14.7 → 15.1 ms, **1.03** (0.99) | 8.0 → 8.1 ms, **1.01** (1.13) | 9.1 → 9.2 ms, **1.01** (1.04) | 5.7 → 5.7 ms, **0.99** (1.04) |
| Chip and capacitors | 22.7 → 20.7 ms, **0.91** (0.94) | 12.6 → 11.3 ms, **0.90** (0.99) | 13.7 → 12.4 ms, **0.91** (0.91) | 11.7 → 10.4 ms, **0.89** (0.89) |
| Supply pad | 16.7 → 16.6 ms, **0.99** (1.00) | 8.9 → 8.7 ms, **0.98** (0.99) | 12.5 → 11.9 ms, **0.95** (0.93) | 9.5 → 8.9 ms, **0.94** (0.95) |
| Via | 14.2 → 12.9 ms, **0.91** (0.96) | 8.1 → 7.3 ms, **0.90** (0.93) | 11.7 → 10.3 ms, **0.88** (0.89) | 19.3 → 15.4 ms, **0.80** (0.81) |
| Return plane from below | 11.4 → 11.5 ms, **1.00** (1.04) | 5.8 → 5.8 ms, **0.99** (0.99) | 8.7 → 7.7 ms, **0.88** (0.93) | 6.4 → 5.8 ms, **0.90** (0.94) |
| Package contact | 15.8 → 15.4 ms, **0.98** (0.99) | 8.9 → 9.1 ms, **1.02** (1.02) | 12.0 → 11.2 ms, **0.93** (0.95) | 32.3 → 26.7 ms, **0.83** (0.83) |
| Memory array | 9.2 → 9.0 ms, **0.98** (1.03) | 3.9 → 3.7 ms, **0.95** (0.95) | 5.5 → 4.8 ms, **0.87** (0.88) | 3.0 → 2.9 ms, **0.95** (0.95) |
| Memory cell | 9.6 → 8.7 ms, **0.91** (0.91) | 4.9 → 4.5 ms, **0.91** (0.91) | 6.8 → 5.8 ms, **0.86** (0.86) | 20.9 → 18.0 ms, **0.86** (0.86) |

The edge connector is new, so there is nothing to compare it with. At rest a frame is a strip of the picture, equally tall
in both versions and averaged over all strips. The milliseconds are too high because of the other program.

Two stops were repeated because they are tight ([raw](speed/frames-again.tsv)):

| Stop | Repeats | 1440 x 816 | 960 x 544 | 1080 x 680 | At rest |
|---|---|---|---|---|---|
| Board | 8 | 0.97 to 1.03 | 1.03 to 1.04 | 0.96 to 0.99 | 0.94 to 0.98 |
| Package contact | 2 | 0.91 to 0.93 | 0.97 to 0.99 | 0.92 to 0.93 | 0.82 to 0.83 |

- The median pairs scatter much more while the other program works: 1.02 to 1.39 on the board at 960 x 544, and 1.02 to
  1.05 in the six repeats when it was quieter.
- Two runs of 1200 frames each on a busier card gave 1.05 and 1.06 for the board at 960 x 544. They were made with a
  script outside the repository, so their raw numbers are not here.
- **Where the limit is.** With the line and the part's panel switched off, the board at 960 x 544 takes 0.97 to 0.99. The
  line and the panel cost 0.24 to 0.36 ms there, about 5 % of a short frame. About half of the rest is the filter, which
  is the same as before.
- The goal for the package contact was to be faster than before. It is in every view but one: at 960 x 544 one run gave
  1.02 and two gave 0.97 and 0.99.

## Time for the samples alone

**Without the line**, filter, overlays and panels: `gnostic-cli speed --against`, 96 pairs ([raw](speed/samples.txt)).
The first column is the version with the traces before this work, from the [report on the traces](../../traces/REPORT.md);
it gives the median pair, the others the fastest quarter of the frames.

| Stop | With the traces, 1200 x 640 / 1440 x 768 | Now, 1200 x 640 | Now, 1440 x 768 | Now, moving, 1200 x 640 |
|---|---|---|---|---|
| Board | 1.15 / 1.19 | 0.91 | 0.92 | 0.92 |
| Chip and capacitors | 1.25 / 1.25 | 0.85 | 0.84 | 0.87 |
| Supply pad | 1.42 / 1.46 | 0.93 | 0.93 | 0.93 |
| Via | 1.23 / 1.22 | 0.80 | 0.80 | 0.77 |
| Return plane from below | 1.25 / 1.25 | 0.97 | 0.97 | 0.92 |
| Package contact | 1.20 / 1.18 | 0.80 | 0.81 | 0.94 |
| Memory array | 1.06 / 1.05 | 1.04 | 1.04 | 0.89 |
| Memory cell | 1.03 / 1.02 | 0.86 | 0.86 | 0.86 |

## Where the time went

What a ray of the eye looks at on average: boxes of the search tree / solids / openings
([before the traces](speed/count-before.txt), [with them](speed/count-traces.txt), [now](speed/count.txt); other kinds of
rays are in the same files).

| Stop | Before the traces | With the traces | Now |
|---|---|---|---|
| Board | 14.8 / 1.6 / 2.4 | 21.6 / 1.6 / 3.2 | 18.2 / 0.7 / 2.5 |
| Chip and capacitors | 54.1 / 5.0 / 7.4 | 79.6 / 5.6 / 7.3 | 67.5 / 3.0 / 6.6 |
| Edge connector | none | 40.6 / 3.0 / 5.8 | 32.8 / 1.4 / 4.3 |
| Supply pad | 54.6 / 4.8 / 7.0 | 85.7 / 7.4 / 7.9 | 71.5 / 3.3 / 7.9 |
| Via | 44.3 / 4.4 / 4.5 | 53.9 / 4.8 / 4.1 | 45.2 / 1.4 / 3.9 |
| Return plane from below | 40.6 / 3.9 / 4.6 | 61.2 / 6.8 / 5.6 | 49.1 / 2.2 / 5.6 |
| Package contact | 50.0 / 3.3 / 1.4 | 44.4 / 3.2 / 2.6 | 36.0 / 1.8 / 2.2 |
| Memory array | 44.3 / 4.2 / 1.0 | 45.3 / 6.4 / 1.0 | 38.0 / 2.2 / 1.0 |
| Memory cell | 24.0 / 5.9 / 0.0 | 24.4 / 5.9 / 0.0 | 27.2 / 3.9 / 0.0 |

- **The openings were not the reason.** They hardly changed, and no solid has more than three, so a tree over them would
  save nothing. The boxes of the search tree did grow, by more than half at the supply pad and the return plane.
- **One tree for each kind of light.** Before, a ray went through two trees, a shared one and one of its own. The boxes of
  both children now lie in one node, and what lies behind a hit is dropped without another look at its box.
- **One solid at the end of each branch** instead of up to two. That means a few more boxes, but only 29 to 66 % of the
  solids, and a solid costs far more.
- Grouping by net was not needed.

## The pictures are the same

The new program against the one before it, with the same dice, 6 144 000 pixels at each stop ([raw](speed/same.txt)):

| Stop | Other part | Other place, over 1e-6 | Other light | Light over light before |
|---|---|---|---|---|
| Board | 8 | 0 | 28 | 1.000000 |
| Chip and capacitors | 0 | 0 | 1214 | 0.999999 |
| Edge connector | 272 | 0 | 166 | 1.000002 |
| Supply pad | 0 | 0 | 634 | 1.000001 |
| Via | 0 | 0 | 1 | 1.000000 |
| Return plane from below | 0 | 0 | 0 | 1.000000 |
| Package contact | 0 | 0 | 5 | 1.000000 |
| Memory array | 0 | 0 | 0 | 1.000000 |
| Memory cell | 40 | 40 | 141 | 0.999999 |

What is left are ties: two parts share a face, and the order of the search decides which one is named.

| Gate, source `530c852e` | Result |
|---|---|
| Light and geometry against double precision, limits unchanged ([look](gates/look.json)) | 95 of 95 |
| Optics ([optics](gates/optics.json)) | 42 of 42 |
| The line ([outline](gates/outline.json)) | 42 of 42 |
| The picture in motion, window 1920 x 1080 ([motion](gates/motion.json)) | 50 of 50 |
| Unit tests, three of them new for the search trees | 138 of 138 |
| Format and lint, native and web | clean |

Not run: the full pass, the hundred trips and the journey.

**Found on the way, not caused by this change and not fixed.** Every recorded pass ran the motion gate for a window of
1920 x 1080. For one of 1440 x 900 the package contact misses a limit: specks of 6.1 on the scale L*, where 5 is allowed.
The version before this work gives the same number, 6.0841.

## What did not help

- All steps of the filter in one pass on the card instead of one pass each: 1.03 and 1.07 against 1.05 and 1.06 on the
  board, no difference. Taken out again.
- Preparing the line costs the processor 27 µs a frame, and drawing it nothing that can be measured. What costs is
  reading the picture's names, the rays to the part alone and the search for its edge.

## Do it again

```sh
gnostic-cli verify outline --report DIR
gnostic shots runs/base DIR --stop 0 --part "legend F.SilkS"

# an older build that can take part: 26c2d3e with speed/older-build.patch. It draws as it did; the patch adds the
# recording, the counting and strips of a given height.
gnostic beside runs/base OLDER/target/release/gnostic RUN_OF_THAT_BUILD [--stop 0]

# in the older build, then in this one
gnostic-cli speed --save DIR
gnostic-cli speed --against DIR          # time of the samples
gnostic-cli speed --same --against DIR   # is it the same picture
gnostic-cli speed --count [--against DIR]
```

The samples, the comparison of the pictures and the whole frames were measured with source `88908f7c`. The only later
change is in the counting command; the program `gnostic` is byte for byte the same.
