# The pictures against real boards, second round

**Question.** The [first round](photographs.md) ended with six things that were still off. Which of them can be mended with published
measurements, and what does that cost in speed?

**Answer.** Tracks under mask, drilled walls and the ends of capacitors are now as in the photographs. Solder has a measured colour and lies within
their range, but by our rule it is still a miss. The gaps between edge contacts are darker, and still not dark enough. Gold stays too
yellow, because no table of the colour of plated gold was found. Six of the nine
stops are faster than before, by 3 to 9 % at rest, because a ray now finds the face of the mask in fewer steps. At one stop, the
return plane, the window drew a smaller moving picture a little more often. No cause was found.

| | Before | Now | Photographs or boards | |
|---|---|---|---|---|
| Solder to copper in a section, green | 1.56 | 1.35 | 0.71, 1.15, 1.39, 1.40 | inside, but by the rule still a miss |
| the same in blue | 2.28 | 1.63 | 0.72, 1.37, 1.65, 1.69 | inside |
| Track yellower than the mask beside it | -1° | 15° | 6 to 80° | hit |
| Drilled wall's waviness to the plating | 0.04 | 0.18 | 0.13 to 0.31 | hit |
| Teeth of a foil to its thickness | 0.05 | 0.07 | 0.07 to 0.22 | just inside |
| Rim of a capacitor's end, bow to the body's width | 0 | 0.08 | 0.05 to 0.12 | hit; read off by hand |
| Gold to the gap between contacts, green | 1.7 | 2.8 | 5.6 to 38 | **miss** |
| Gold, green to red | 0.75 | 0.75 | at most 0.74 | **miss**, unchanged |

"Before" is source `3e4243f4`. The rules are those of the first round. What counts as a hit was written down before anything was measured.

## Before and after

One lamp in about the same place as in the photograph, one exposure for both of ours.

![Tracks under mask: ours before, ours now, photograph](photographs/2-tracks.jpg)
![Contacts: ours before, ours now](photographs/2-contacts.jpg)
![Capacitor: ours before, ours now, photograph](photographs/2-capacitors.jpg)
![Plated hole, polished and lit through the lens: ours before, ours now, photograph](photographs/2-holes.jpg)
![Solder ball, polished and lit through the lens: ours before, ours now, photograph](photographs/2-balls.jpg)

Photographs: [oskay](https://commons.wikimedia.org/wiki/File:Solderpaste_3.jpg), CC BY 2.0;
[Giovanna 27](https://commons.wikimedia.org/wiki/File:Ceramic_capacitors_mounted_on_a_PCB.jpg), CC BY 4.0;
[Grosshardt, Nagy and Laetsch 2019](https://doi.org/10.1186/s42649-019-0009-1), figures 5b and 8a, CC BY 4.0. All cropped and resized.
Of contacts there is no photograph here, because those that were measured are under share-alike licences.

![Six stops before and after](photographs/2-stops.jpg)

## 1. Solder

The colour of tin was a chosen value, continued from infrared light. It is now a measured one: Coblentz and Stair polished a block of
cast tin in 1930 and measured what it reflects, 75.0 % in red, 71.3 % in green and 59.2 % in blue
([table](nk/Sn_reflectance_Coblentz-1930.txt), [colours](metals.py)).

- **By the rule solder is still a miss.** Two photographs by different people, 0.71 and 1.15, lie below ours however their cameras were set.
  The other two, by a third group, lie above. The value was not moved towards any of them.
- **Tarnish.** The same block was measured again after one night in the laboratory: 67.2, 61.0 and 45.8 %. Worked out from the colours alone that
  would give 1.06 beside copper in place of 1.24. It is not used, because sections are photographed soon after polishing. The ends of capacitors and
  the joints have been in air for longer, and that is not shown.
- **Polish.** Scratches only take light away, so the real value is at least the measured one. Tin evaporated in vacuum reflects 83 % at 730 nm,
  this block about 75 %.
- **The alloy.** No optical constants were found for lead-free solder or for its phases of silver and copper with tin. They cover a
  few per cent of a section.
- The ends of capacitors have the same colour now. Beside white legend they are a little yellow, blue to red 0.89; in the one photograph where both can be
  read it is 0.83 and 0.86. Before it was 1.12.

## 2. Gaps between contacts

**Why they were too light.** In a gap lies bare laminate, without mask, 0.3 mm wide between copper 35 µm high. Its walls shade almost
nothing. What was missing is light inside the laminate: it wanders 0.17 mm sideways on average before it comes out again, and what gets
under the contacts is lost.

[laminate.py](laminate.py) follows light through a slab that scatters and absorbs. Its values for red and green were set on one
photograph, by D-Kuru, that shows both a wide bare strip and gaps: it is met to 1 to 6 %. On our board this gives, in shares of laminate
without copper on it:

| | Red | Green | Blue |
|---|---|---|---|
| Gap between contacts, 0.3 of every 0.8 mm | 0.57 | 0.58 | 0.74 |
| Gap of 0.2 mm in wide copper | 0.45 | 0.46 | 0.63 |
| Right beside a wide edge | 0.91 | 0.93 | 0.95 |

The program works out once, at the start, how much copper lies around every place, and darkens the laminate by it. That is off by 0.02 on
average, in blue by 0.05.

**It is still a miss**, 2.8 against 5.6 to 38. Shape and material are as well known as we could make them, so nothing was turned
darker by hand. Part of the rest is our board: gold covers 0.63 of its pitch and 0.71 to 0.82 in the photographs, which leaves
wider and lighter gaps. Weak points: blue could not be fitted and was set by eye, and what the lower side of copper throws back, 30 %,
was chosen.

## 3. Mask over tracks

**Thickness.** The mask was 20 µm over all copper and 30 µm over laminate. Now it follows from what a wet coat does: it flows off the
tracks, dries, and sinks more where it was thicker. [mask.py](mask.py) solves the equation for that. Its three free values were set on one
published section and tried on three others.

| Section | On top of the track, measured | Worked out |
|---|---|---|
| Grosshardt and others 2019, copper 80 µm high; set on this one | 14.7 µm, at the edge 4.9 | 17.2, at the edge 5.1 |
| Signal Integrity Journal 2018, a pair of tracks | 10.0 | 13.1, 31 % more |
| Tang and others, first board | 20.0 | 16.8, 16 % less |
| Tang and others, second board | 25.0 | 43.9, **76 % more** |

The last one is a clear miss. That board has much thicker mask than the others, and probably another way of coating. On our
copper, 35 µm high:

| Track | In the middle | 8 µm from its edge | Most beside it |
|---|---|---|---|
| 0.2 mm wide | 20.7 µm | 15.4 | 45 |
| 0.4 mm | 25.4 | 18.7 | 49 |
| wide copper | 35 to 37 | 20 | 50 |

The program takes a shortcut that is off by 0.3 to 0.8 µm.

**Colour.** With more mask on it the laminate came out too yellow. Two boards show mask over copper, mask over laminate and bare laminate, and
no absorption alone explains all three: the mask itself must throw back some light, more of it in blue. That is what fine pigment does. Its
strength is **chosen**, 0.8 per mm at 550 nm: one board asks for 0.8, the other for about 2, and a fit to all boards for 0.5.
Absorption was then fitted to the boards again ([pigment.py](pigment.py)): 34.5, 6.7 and 16.9 per mm.

| | Boards as read | All stray light off | Before | Now |
|---|---|---|---|---|
| Mask over copper, green | 0.132 to 0.254 | 0.117 to 0.239 | 0.164 | 0.160 |
| blue | 0.057 to 0.122 | 0.010 to 0.074 | 0.081, one of two | 0.073 fits |
| Mask over laminate, green | 0.044 to 0.131 | 0.029 to 0.116 | 0.086 | 0.095 |
| hue | 153 to 208° | 106 to 142° | 141°, one of two | 144°, **miss**, between the two |
| Copper to laminate, green | 1.48 to 2.50 | 1.55 to 3.02 | 1.92 | 1.68 |

- **What it costs.** The five boards that the fit has not seen are met a little worse, 0.0403 against 0.0379. The limit set beforehand was
  0.0406. Copper stands out less from laminate than before, and less than on the middle board (1.8 to 2.0).
- **Three colour channels** do not matter here. They are right at 36 µm. From 18 to 36 µm they are off by at most 2.9 on usual boards and
  3.3 on the deepest green one; 1 is just visible side by side. Only the thin edges, 14 µm, reach 3.6 and 5.1. Two real boards differ by 6.0.

## 4. Drilled walls and foils

| | Waves | From highest to lowest | Source |
|---|---|---|---|
| Drilled wall | 7 µm over 31 µm, 2 µm over 5 µm | 14 µm over the board's thickness | **chosen**, two thirds of what a drill maker measured |
| Bonded side of a foil | 1.5 µm over 31 µm, 3 µm over 5 µm | 5.7 µm (Rz) | data sheet, 5 to 6 µm |
| What was etched | 1.5 µm over 31 µm, 0.7 µm over 5 µm | | chosen, as before |

- The drill maker, Union Tool, gives 20.9 µm, the average of ten holes after 5000 hits. The full value would make the wall as rough as 0.6 of its
  plating. The photographs show 0.13 to 0.31, probably with fresher drills. So something in between was taken.
- The foil is at the lower edge of the photographs. Rougher foils are sold, up to 10 µm, but ours is described by the sheet above.
- Where the bonded side is seen from the front, at the return plane, the same waves tilt the light.

**No jump while zooming.** Waves are shape where a pixel can show them and a spread of slopes where it cannot. [zoom.py](zoom.py) looks at one
patch in steps of 1.1. Its brightness leaves the line through its neighbours by at most 0.4 % at the wall and 1.0 % at the foil; the limit was 2 %. The
smooth walls from before do the same, so this is the grid of pixels and not the roughness. A first patch, half as wide, gave 2.5 %, because
its rim lay on the bright plating; [zoom.py](zoom.py) says more ([numbers](zoom.txt)).

## 5. Ends of capacitors

The rim stands 0.08 of the body's width farther back at the sides than in the middle. In four photographs by three people it is 0.05 to 0.12, measured by eye on
the enlarged picture. The mean length of the ends stays as it was.

## 6. Gold: left alone

One paper on electroplated gold was found, and it gives differences of colour only. Without a table a new value would be a guess against a
measured one.

## Speed

The face of the mask is found by walking along the ray in safe steps. They used to assume that the
mask could be as steep everywhere as at its steepest place. Now they also use the slope right below and how strongly the mask can bend.
At the whole board a ray needs 0.9 steps where it needed 2.2, at the package contact 1.4 where it needed 5.7. Without this the new shape of the
mask would have made both 3 % slower while moving. This step was not on the list; the list made it necessary.

**Whole pictures without a window**, before and now in turns on a quiet card. Time of a picture now, as a share of before, with its standard error:

| Stop | At rest | Moving |
|---|---|---|
| Board | 0.953 ± 0.003 | 1.005 ± 0.005 |
| Chip and capacitors | 0.931 ± 0.001 | 0.957 ± 0.004 |
| Edge connector | 0.912 ± 0.002 | 0.928 ± 0.002 |
| Supply pad | 0.947 ± 0.001 | 0.963 ± 0.004 |
| Via | 0.972 ± 0.001 | 0.931 ± 0.003 |
| Return plane from below | 1.000 ± 0.001 | 0.999 ± 0.001 |
| Package contact | 0.927 ± 0.001 | 0.944 ± 0.002 |
| Memory array | 1.009 ± 0.007 | 1.001 ± 0.003 |
| Memory cell | 1.001 ± 0.001 | 1.000 ± 0.005 |

The memory array may have lost 1 %. It stays below the refresh time either way.

**Step by step**, at rest. Every column holds the steps before it. The last one is from another evening.

| Stop | Resin's colour | + solder | + mask | + laminate, walls | + ends | + shorter walk |
|---|---|---|---|---|---|---|
| Chip and capacitors | 0.995 | 0.995 | 0.966 | 0.979 | 0.975 | 0.931 |
| Via | 0.993 | 0.991 | 0.985 | 0.993 | 0.985 | 0.972 |
| Package contact | 0.992 | 0.983 | 0.993 | 0.998 | 0.994 | 0.927 |

The first column is the small slowdown of the first round, won back: against the version before that round the via is at 0.999 and the
package contact at 0.999. Pictures are the same to the last bit. Every row: [bursts-2.txt](bursts-2.txt), script: [turns.py](turns.py).

**In the real window**, 1920 x 1080, 60 Hz, before and now in turns. A pair counts only if no other program took more than 5 % of the card.
Averages, in brackets the range:

| Stop | Pairs | Missed while moving, before / now | Width of the moving picture, before / now | Samples after 10 s at rest, before / now |
|---|---|---|---|---|
| Board | 4 | 0.08 / 0.14 % | 1920 / 1920 | 757 (720 to 786) / 811 (786 to 833) |
| Chip and capacitors | 4 | 0.07 / 0.01 % | 1200 twice, 1440 twice / the same | 252 (246 to 255) / 272 (266 to 275) |
| Edge connector | 4 | 0.21 / 0.14 % | 1440 three times, 1680 once / 1440 once, 1680 twice, 1920 once | 459 (450 to 471) / 496 (486 to 505) |
| Supply pad | 4 | 0.07 / 0.01 % | 1200 twice, 1440 twice / the same | 246 (235 to 254) / 256 (243 to 261) |
| Via | 10 | 0.11 / 0.69 % | 1440 six times, 1680 four times / 720 once, 1440 five times, 1680 four times | 243 (237 to 248) / 248 (225 to 254) |
| Return plane from below | 20 | 0.04 / 0.24 % | 1440 once, 1680 once, else 1920 / 1440 once, 1680 four times, else 1920 | 618 (587 to 646) / 612 (577 to 653) |
| Package contact | 10 | 0.14 / 0.22 % | 960 once, else 1200 / 480 once, 960 once, 1200 five times, 1440 three times | 169 (163 to 171) / 187 (181 to 191) |
| Memory array | 2 | 0.01 / 0.00 % | 1920 / 1920 | 1024 / 1025, the most there is |
| Memory array, volts | 2 | 0.26 / 0.13 % | 1920 / 1920 | 1026 / 1024, the most there is |
| Memory cell | 4 | 0.27 / 0.00 % | 1440 once, else 1920 / 1920 | 571 (555 to 584) / 570 (557 to 585) |
| Memory cell, volts | 4 | 0.07 / 0.28 % | 1920 / 1440 once, else 1920 | 579 (571 to 587) / 577 (564 to 591) |

- **Four runs stood out on the first evening**, all of the new version and all while moving: the via twice, the return plane and the package
  contact, 1.1 to 3.9 % missed. One of the two at the via fell into a heavy search of ours on the same computer. These stops and the memory
  cell were measured again, with a rule written down before. At the via, the package contact and the cell it did not come back: 0.23 against 0.18 %
  missed, 0.18 against 0.23 %, none against none. Nothing was taken out of the table.
- **The return plane misses that rule.** Narrower pictures were allowed at most once more often than wider ones. After 20 pairs it is four times
  against two. The samples at rest hold: 1.0 ± 0.7 % fewer, 1.5 % allowed. The card does not have more work there: 13.1 ms before
  and 13.0 ms now for a moving picture 1920 wide. In the last ten pairs no refresh was missed by either version, and the new one had 0.2 % more
  samples. So it may be chance, but that is not shown.
- Other programs kept the processor 20 to 99 % busy on the second evening. The rule only looks at the graphics card.

Every run: [window-2.txt](window-2.txt).

**Noise** is about the same: at 16 samples the error of the whole picture is equal or lower at all seven stops of the board, and the median error lies
between 1.6 % lower and 5.5 % higher.

## Checks

The [full run](../../pass/20261231T0436Z-9b0ed0f9fa5a/TABLE.md) on source `9b0ed0f9` holds: 622 of 622 gates, 187 of 187 unit tests, one Mac.
Programs and tests of every step were also linted and tested one by one under Linux; the last one was linted for Windows too.

- **Reference tracer and window draw the same.** Three close-ups were added where the new shapes and surfaces fill the picture: the
  wall of the via, laminate between contacts, and the rim of a capacitor's end.
- **One of the checks had a gap.** It asks whether every part lies where the solvers have it. Where a track runs into a contact both share one face,
  and it only saw the first of the two. That showed in the close-up of the contacts, 0.2 % of its pixels against 0.1 % allowed. It now asks for each part by
  itself. No limit was changed.
- **One script had a fault.** The threshold in [photographs.py](photographs.py) could divide by zero in its last step. None of the
  numbers of the first round depended on it; they were worked out again and are the same.
- New unit tests: the mask's thickness against the levelling equation, light beside an edge against its exact form, the bend of the mask,
  and the hue of a track against that of the laminate beside it.

## Still off

1. **Gaps between contacts**: gold is 2.8 times as bright, 5.6 to 38 times in the photographs.
2. **Gold** is a little too yellow, 0.75 against at most 0.74.
3. **Solder** is inside the range of the photographs and still a miss by the rule. Tarnish is not shown.
4. **Mask over laminate** has a hue of 144°. Boards have 153 to 208° as read and 106 to 142° with all stray light taken off, so by the rule this
   is a miss, and it was none before. Copper also stands out less under the mask than on the middle board, 1.7 against 1.8 to 2.0.
5. **Cut mask is bluish green**, because of its own pigment. No photograph of a cut mask was measured, so this is unchecked.
6. **Foils** have the smallest teeth that the photographs allow.
7. **The levelling of the mask misses one of four published sections** by 76 %.
8. **Values chosen in this round**: the light of the mask's pigment, blue of the bare laminate, what the lower side of copper throws back, and two
   thirds of the drill maker's roughness.
9. **The return plane** drew a smaller moving picture in four of 20 pairs and a larger one in two. See "Speed".
10. **Slanted tracks**: where the highlight along their edge fades, it still has a faint ripple.
11. The circuit solver keeps the 20 µm of mask that the board file names. Only the picture has the new thickness.

## Sources

The photographs are those of the [first round](photographs.md#sources), with their licences. New:

| What | Where |
|---|---|
| Coblentz and Stair 1930, reflectance of tin; public domain | https://nvlpubs.nist.gov/nistpubs/jres/4/jresv4n2p189_A2b.pdf |
| Tang and others, mask over tracks, table 1; numbers only | https://www.ipc.org/system/files/technical_resource/E39%26Rongyao%20Tang.pdf |
| Signal Integrity Journal, section of a pair of tracks; numbers only | https://www.signalintegrityjournal.com/articles/1002-ghz-pcb-interconnect-validation-expectations-vs-reality |
| JX, data sheet of foil JTCS-P1; numbers only | https://insulectro.com/wp-content/uploads/2023/08/JX-JTCS-P1-Grade-3-foil-TDS.pdf |
| CCP, data sheet of foil PLS; numbers only | https://insulectro.com/wp-content/uploads/2024/12/CCP_PLS_TDS-1.pdf |
| Union Tool, roughness of drilled walls; numbers only | https://www.uniontool.co.jp/en/product/drill_router/technical_info/evaluation/inner_wall.html |

## How to repeat

[mask.py](mask.py), [laminate.py](laminate.py), [pigment.py](pigment.py) and [metals.py](metals.py) need nothing but this folder and print
[mask.txt](mask.txt), [laminate.txt](laminate.txt), [pigment.txt](pigment.txt) and the constants of the metals. [zoom.py](zoom.py) needs the built program.
[photographs.py](photographs.py) needs the photographs; what it says now is in [photographs-2.txt](photographs-2.txt).
