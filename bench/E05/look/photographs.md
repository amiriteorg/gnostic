# The pictures against real boards

**Question.** Where do our pictures differ from real boards, by measurement and not by impression?

**Answer.** Measured spectra of real boards found three misses. Two are mended: solder mask over copper was too dark in green,
and the moulding compound of the chip was darker than any measured one, about half as bright as the middle board. The third is left: our gold is a
little too yellow. Photographs settle very little. Their cameras are unknown, and among themselves they differ by more than a
factor of two in every ratio but one. That one is a miss, and it is open: in a polished section our solder is too bright
beside copper.

*This is the first round. The [second round](photographs-2.md) worked through the list "Still off" below. Colours and thickness of the mask,
solder, laminate, drilled walls and foils have changed since.*

The new mask is closer to real boards on average, not on every board. See "The test".

## What was changed

| | Before | Now | Level in the surface table |
|---|---|---|---|
| Mask, absorption per mm in red, green, blue | 60, 10.5, 25 | 57.3, 8.5, 14.2 | fitted to measured spectra |
| Copper under the mask, share of its light that it keeps | 78 % | 100 % | same entry |
| Moulding compound, reflected below its skin | 0.75, 0.72, 0.70 % | 9.2 % | fitted, lamp angle assumed |
| Laser marks | 13.5, 12.7, 11.3 % | 31.5, 29.6, 26.4 % | chosen; raised with the compound, so that their contrast stays as it was (2.4 before, 2.3 now) |

Where the compound is cut open it shows black resin and is as dark as before. No spectrum of a cut face was found.

## Ours beside photographs

Drawn from about the same direction with one lamp in about the same place. Both of ours have the same exposure, set so that the new
one is as bright as the photograph.

![Capacitor on green board: ours before, ours now, photograph](photographs/capacitors.jpg)
![Chip with laser marks: ours before, ours now, photograph](photographs/chip.jpg)
![Tracks under mask: ours before, ours now, photograph](photographs/tracks.jpg)
![Polished sections lit through the lens: plated hole and solder ball, ours and photograph](photographs/sections.jpg)

Photographs: [Giovanna 27](https://commons.wikimedia.org/wiki/File:Ceramic_capacitors_mounted_on_a_PCB.jpg), CC BY 4.0;
[Slick](https://commons.wikimedia.org/wiki/File:Fritz!Box_Fon_WLAN_7270_v3_Details_2012-10-14-0778.jpg), CC0;
[oskay](https://commons.wikimedia.org/wiki/File:Solderpaste_3.jpg), CC BY 2.0;
[Grosshardt, Nagy and Laetsch 2019](https://doi.org/10.1186/s42649-019-0009-1), figures 5b and 8a, CC BY 4.0. All cropped and resized.
The sections have the exposure at which our copper is as bright as theirs. The edge connector has no pair here: its photographs are under share-alike licences, so only numbers were taken.

The same views of the instrument before and after:

![Six stops before and after](photographs/stops.jpg)

## The rules, written before anything was measured

**Spectra.** [PCB-Vision](https://zenodo.org/records/10617721) (Arbash and others 2024, CC BY 4.0) holds 53 real boards, reflectance
from 397 to 1005 nm against a white panel, with no camera processing. It counts as a published measurement. Colours are worked out
with the same observer and white as our metals. Compared with our own formula for light from 45° that leaves straight up.

- A miss lies outside the range of the boards, from the lowest to the highest, with at least four boards.
- The boards' drilled holes are not black, so some stray light lies on everything. How much of it to take off is not known. So
  everything was judged twice, as read and with all of it taken off, and only what lies outside both times is called a miss.

**Photographs.** White balance, exposure and tone curve are unknown. A ratio r in the picture may have been anything from r^0.7 to
r^1.5 in the scene. Compared are only ratios of surfaces side by side in the same light, hues after something white in the picture
is set to neutral, widths as a share of the part, and small-scale contrast.

| | A miss if |
|---|---|
| Ratio | two photographs by different people lie on the same side of ours, for every power from 0.7 to 1.5 |
| Width, contrast, hue | two photographs by different people lie on the same side, and the nearer one is farther from ours than the photographs are from each other |
| Nothing is said if | the photographs differ among themselves by more than a factor of two |

No limit was moved afterwards.

## Mask: the fit

Middle of six kinds of board; boards of one product count as one. Thicknesses stay as they are, 20 µm over copper and 30 µm over
laminate.

1. The plan was three values, one absorption per colour. That mended the green but lowered the contrast between copper and
   laminate from 1.48 to 1.32, and real boards have 1.48 or more. One miss would have been traded for another.
2. The cause was a fourth value, also chosen by eye: rough copper lost 22 % of its light in its pits. Such copper could never return
   more than 0.206 in green, even under a perfectly clear mask, and boards *with* a mask reach 0.254.
3. With that loss free, the fit takes it to zero and its error on the boards it saw falls from 0.0151 to 0.0086.

**Stray light: half is taken off.** The compound is filled with soot, so it should be neutral grey. With all stray light off it turns
yellowish, with none off bluish, and with 57 % off the middle board is neutral. That share scatters from 4 to 90 % between
boards, so "half" is a choice with weak support.

## The test

Boards 11, 12, 21, 48 and 52 were read only after the final fit had been written down. Error is the root mean square over red, green
and blue; 0.01 is 1 % of white.

| Stray light taken off | Before | Three values | Four values, used | Fitted with this treatment |
|---|---|---|---|---|
| all | 0.0435 | 0.0470 | 0.0405 | 0.0384 |
| half | 0.0472 | 0.0435 | **0.0379** | 0.0379 |
| none | 0.0547 | 0.0447 | 0.0408 | 0.0389 |

The error falls, but **nearly all of that is one board**. Only two of the five show enough copper and four enough laminate. With half
the stray light off, board 11 over copper improves clearly (green 0.247, ours 0.111 before and 0.164 now). In the other five places
the old values were slightly closer, by at most 0.013.

Because this test is small, a second one was added afterwards: each of eleven kinds of board was left out of the fit once and then
used as the test.

| Stray light taken off | Before | Fitted without the board | Smaller error in |
|---|---|---|---|
| all | 0.0405 | 0.0334 | 7 of 17 places |
| half | 0.0467 | 0.0338 | 10 of 17 |
| none | 0.0562 | 0.0345 | 15 of 17 |

So the new mask is better on average under every treatment, mostly over copper, where the old one was far off on the bright boards. For
laminate alone it depends on the stray light: slightly worse with all of it taken off (2 of 9 places better), slightly better with half
(4 of 9), clearly better with none (9 of 9). Boards differ from their own middle by 0.030 over copper and 0.016 over laminate, and no single
mask can do better than that.

## Moulding compound: the window

The data set does not say at which angle its lamps stand, and that decides how much of the skin's gloss is in the numbers. A value was
wanted that lies inside the range of 11 boards at 30° and at 45°, with and without stray light. There is one:

| | May reflect below its skin |
|---|---|
| red | 5.1 to 16.2 % |
| green | 5.1 to 16.3 % |
| blue | 8.9 to 13.9 % |
| all three, for a neutral grey | **8.9 to 13.9 %**; 9.2 % is taken |

9.2 % lies near the lower end, because most boards are darker than the middle of the window.

## Predictions, and where the pictures landed

Written down before the change, for one lamp at 45°. The first line belongs to the fit with three values that was then dropped.

| | Before | Predicted | Landed |
|---|---|---|---|
| Hue over laminate / copper, three values | 133° / 134° | 144° / 146° | 142° / 144° |
| Hue over laminate, final | 133° | 141 to 143° | 144°, **1° beyond**; 141° if the legend is not set to white first |
| Hue over copper, final | 134° | 142 to 145° | 146°, **1° beyond**; 142° without that step |
| Copper to laminate, green | 1.48 | 1.9 | 1.89 |
| Legend to copper, green | 5.48 | 3.8 | 3.79 |

The bluer green of the photographs is thus reached at its near end: they lie at 145 to 170° over laminate and 137 to 162° over copper.

## Every comparison

### With spectra

Ranges from the lowest to the highest board. "One of two": inside for one treatment of the stray light and outside for the other.

| | Boards | As read | All stray light off | Before | Now |
|---|---|---|---|---|---|
| Mask over copper, red | 12 | -0.005 to 0.146 | -0.016 to 0.135 | 0.022 fits | 0.031 fits |
| green | 12 | 0.132 to 0.254 | 0.117 to 0.239 | 0.111 **miss** | 0.164 fits |
| blue | 12 | 0.057 to 0.122 | 0.010 to 0.074 | 0.038 one of two | 0.081 one of two |
| hue | 12 | 108 to 154° | 97 to 136° | 131° fits | 142° one of two |
| Mask over laminate, red | 12 | 0.005 to 0.054 | -0.007 to 0.042 | 0.004 one of two | 0.005 one of two |
| green | 12 | 0.044 to 0.131 | 0.029 to 0.116 | 0.074 fits | 0.086 fits |
| blue | 12 | 0.051 to 0.094 | 0.003 to 0.047 | 0.017 one of two | 0.033 one of two |
| hue | 12 | 153 to 208° | 106 to 142° | 131° one of two | 141° one of two |
| Copper to laminate, green | 9 | 1.48 to 2.50 | 1.55 to 3.02 | 1.50 one of two | 1.92 fits |
| Compound, green, lamp at 30° | 11 | 0.049 to 0.127 | 0.033 to 0.112 | 0.040 one of two | 0.077 fits |
| Compound, green, lamp at 45° | 11 | 0.049 to 0.127 | 0.033 to 0.112 | 0.030 **miss** | 0.067 fits |
| Gold, green to red | 8 | 0.63 to 0.74 | 0.60 to 0.71 | 0.75 **miss** | 0.75 **miss** |
| Gold, blue to red | 8 | 0.21 to 0.44 | 0.03 to 0.27 | 0.36 one of two | 0.36 one of two |
| Bare laminate | 3 | too few for a verdict | | | |

Red and blue of the compound behave like green. All numbers: [boards.txt](boards.txt).

### With photographs

Ratios in green. "Says nothing": the photographs differ by more than a factor of two.

| | Photographs | Range | Before | Now | By the rule |
|---|---|---|---|---|---|
| Mask: copper to laminate | 9 | 1.15 to 4.41 | 1.48 | 1.89 | says nothing |
| Compound to mask over copper | 5 | 0.13 to 0.65 | 0.23 | 0.37 | says nothing |
| Gold to mask over copper | 2 | 0.37 to 2.92 | 2.78 | 1.92 | says nothing |
| Legend to mask over copper | 4 | 2.63 to 6.69 | 5.48 | 3.79 | says nothing |
| Laser marks to compound | 6 | 2.20 to 12.9 | 2.39 | 2.31 | says nothing |
| Capacitor to legend | 4 | 0.16 to 0.45 | 0.22 | 0.22 | says nothing |
| Hue of mask over copper | 5 | 137 to 162° | 134° | 146° | no miss |
| Hue of mask over laminate | 5 | 145 to 170° | 133° | 144° | no miss, all on one side |
| Track yellower than the mask beside it | 5 | 6 to 80° | 0° | -1° | no miss, all on one side |
| Edge contacts: gold's share of the pitch | 4 | 0.71 to 0.82 | | 0.64 | no miss, all on one side; ours comes from the board file |
| Edge contacts: gold to the gap | 4 | 5.6 to 38 | | 1.7 | says nothing, all on one side |
| Capacitor's metal ends: brightest twentieth to middle | 6 | 1.2 to 5.2 | | 5.2 | says nothing |
| Metal ends: small-scale contrast | 6 | 0.12 to 0.61 | | 0.51 | says nothing |
| Metal ends: length to the body's | 6 | 0.16 to 0.23 | | 0.15 to 0.20 | no miss; read off by hand |
| Section: laminate to copper | 6 | 0.013 to 0.133 | | 0.08 | says nothing |
| Section: solder to copper | 4, by 3 groups | 0.71 to 1.40 | | 1.56 | **miss** |
| Section: teeth of a foil to its thickness | 4 | 0.07 to 0.22 | | 0.05 | says nothing, all on one side |
| Section: drilled wall's waviness to the plating | 3 | 0.13 to 0.31 | | 0.04 | says nothing, all on one side |
| Solder ball, width to height | 5 | 1.05 to 1.9 | | 1.85 | no miss; read off by hand |

All numbers with the photographs' names: [photographs.txt](photographs.txt).

## Still off

1. **Solder in a section is too bright beside copper**: 1.56, against 0.71 and 1.15 in two photographs and 1.40 in the third
   group's. Our solder has the colour of pure tin, continued from infrared into visible light, which is a chosen value. Not
   changed yet.
2. **Gold is too yellow**: green to red 0.75, boards at most 0.74. Our value is that of pure, smooth gold from a published table. Real
   gold on a board is a very thin layer over nickel. Left as it is, because the miss is small and the value is measured.
3. **Gaps between edge contacts are too light.** Gold is 1.7 times as bright as what lies in the gap, in four photographs 5.6 to 38
   times. The rule says nothing here, because the photographs differ too much, but no reading of them reaches ours.
4. **Tracks have the hue of the mask around them.** In all five photographs narrow tracks are yellower or greyer, because the
   mask is thinner on them. In a published section it is 14.5 to 15 µm on top of a track and 4.9 µm at its edge, and 37 to 56 µm beside
   it. That copper is 80 µm high, more than twice ours, so the numbers cannot simply be taken over.
5. **Drilled walls and the bonded side of foils are too smooth**, walls by a factor of 3 to 8, foils by 1.4 to 4.
6. **Metal ends of capacitors are straight.** In the photographs their edge towards the body is bowed.

Points 3 to 6 were proposals for a next step. What became of all six: [second round](photographs-2.md).

## Three colour channels

Two different things, kept apart. Errors are CIEDE2000; about 1 is just visible side by side. For scale: two real boards of different
kinds differ by 6.0 (1.4 to 15.2).

**Greens that no sRGB screen can show.** On 3 of 15 boards the mask needs less than no red light. More channels would not help, only
another screen. The nearest colour it can show is off by at most:

| Stray light taken off | all | half | none |
|---|---|---|---|
| Largest error | 3.0 | 1.8 | 0.8 |

**Greens that three channels get wrong.** Three absorptions can be right at one thickness only, because a thick mask filters each part of
the spectrum differently. Set to be right at 20 µm over copper, on five boards:

| Mask, µm | 5 | 10 | 15 | 20 | 30 | 40 | 60 |
|---|---|---|---|---|---|---|---|
| Error, smallest to largest | 0.6 to 5.8 | 0.6 to 4.1 | 0.3 to 2.0 | 0 | 0.5 to 3.1 | 1.2 to 5.2 | 2.7 to 7.3 |
| Board 3, the deepest green | 16.6 | 8.3 | 2.1 | 1.7, the screen's limit | 5.6 | 7.3 | 5.6 |

So for the thicknesses the instrument draws, 20 to 30 µm, three channels cost up to 3 on usual boards, half of what separates two
boards. It becomes visible once the mask gets thinner over tracks (point 4 above). Nothing was rebuilt for it.

## Conditions

**Gates.** On source `3e4243f4` all 607 gates and 185 unit tests hold ([table](../../pass/20261230T2244Z-3e4243f46433/TABLE.md)). No gate
has another expected number than before: the gates on pictures compare the window with the exact tracer, and both draw the new
values. New is one unit test, "mask and compound are as bright as on real boards". It holds the brightness of
mask over copper and over laminate, their ratio, and the compound inside the ranges of the boards. The old values fail it.

**Work.** What a ray looks at (boxes, solids, openings, steps) and how many rays a pixel needs is the same to the last printed digit at
every stop (`gnostic-cli speed --count`).

**Noise of one sample**, in shares of the picture's mean brightness: 16 samples against 1024, 480 x 270, on a software driver.

| Stop | Root mean square, before / now | Typical pixel, before / now |
|---|---|---|
| Board | 0.103 / 0.101 | 0.0351 / 0.0351 |
| Chip and capacitors | 0.593 / 0.474 | 0.0493 / 0.0503 |
| Edge connector | 0.234 / 0.228 | 0.0466 / 0.0457 |
| Supply pad | 0.280 / 0.264 | 0.0235 / 0.0247 |
| Via | 0.208 / 0.207 | 0.0794 / 0.0795 |
| Return plane from below | 0.180 / 0.180 | 0.0810 / 0.0810 |
| Package contact | 0.286 / 0.286 | 0.0696 / 0.0703 |

**Frame times in the real window, on a quiet card.** Old and new in turns, 36 pairs. A pair counts only if no other program took more
than 5 % of the card in either half; disturbed ones were taken again. 1920 x 1080, 60 Hz. Averages, and in brackets the range of all
runs; for the old version that range is the spread to judge by.

| Stop | Pairs | Missed while moving, before / now | Width of the moving picture, before / now | Samples after 10 s at rest, before / now |
|---|---|---|---|---|
| Board | 4 | 0.69 / 0.41 % | 1680 once, 1920 / 1920 | 756 (714 to 789) / 746 (663 to 791) |
| Chip and capacitors | 4 | 0.28 / 0.34 % | 1200 / 1200, 1440 once | 250 (232 to 258) / 249 (235 to 257) |
| Edge connector | 2 | 0.83 / 0.00 % | 1440 / 1440 | 464 (457 to 472) / 486 (484 to 487) |
| Supply pad | 4 | 0.00 / 0.07 % | 1200 twice, 1440 twice / 1200 three times, 1440 once | 247 (240 to 255) / 244 (234 to 252) |
| Via | 5 | 0.06 / 0.00 % | 1440 twice, 1680 three times / 1440 three times, 1680 twice | 244 (240 to 248) / 241 (232 to 246) |
| Return plane from below | 5 | 0.00 / 0.00 % | 1920 / 1920 | 623 (591 to 647) / 620 (603 to 644) |
| Package contact | 7 | 0.08 / 0.16 % | 960 once, 1200 / 1200 | 167 (158 to 171) / 168 (164 to 170) |
| Memory array | 3 | 0.00 / 0.00 % | 1920 / 1920 | 1025 / 1025, the most there is |
| Memory array, volts | 3 | 0.27 / 0.00 % | 1920 / 1920 | 1025 / 1025, the most there is |
| Memory cell | 2 | 0.00 / 0.00 % | 1920 / 1920 | 576 (574 to 579) / 585 (580 to 590) |
| Memory cell, volts | 2 | 0.14 / 0.00 % | 1680 once, 1920 once / 1920 | 578 (574 to 583) / 572 (559 to 586) |

- **On average nothing got worse beyond the spread.** No size of picture occurs now that did not occur before. Missed refreshes come in single
  runs of either version, up to 2.7 % before and 1.6 % now. The average of samples lies within the old range at every stop but the last
  one, by 1 %, from two pairs; none of the changed surfaces is in view there. Judged by averages, that is: single runs of the
  new version fell below the lowest old one at the board (663 against 714), the supply pad (234 against 240) and the via (232 against
  240), and rose above the highest old one at the board, the edge connector and the memory cell.
- The old version twice at the chip: 244 and 256 samples, 1200 and 1440 pixels wide.
- The least clear case is one run at the package contact, 1.1 % missed while moving. The old version missed at most 0.3 % there in
  nine runs, the new one nothing in the other six.
- **Both cut views cost a little more**, 0.4 to 1.1 % for each sample, whole pictures in turns on the quiet card. In the window that shows
  at the via, with 1.6 % fewer samples on average, and is lost in the spread at the package contact. Two lines of the shader changed.
  With only the first put back (the colour of the black resin, now a constant, read from the table of materials again) both views are as
  fast as before, to 0.2 %. With only the second put back (copper losing 22 %) the difference shrinks too, less clearly. The work of a
  ray is the same, so it is probably how the driver arranges the program; that is a guess. It was left, because it stays within the spread.

Every run: [window.txt](window.txt). An earlier comparison under load, in bursts of frames without a window, and the search for the
line: [bursts.txt](bursts.txt), script: [bursts.py](bursts.py).

## Sources

Every picture was looked at before use. Those with unclear licences were not used, not even to measure them.

| By | Shows | Licence | Address |
|---|---|---|---|
| Arbash and others 2024, PCB-Vision | spectra of 53 boards; 23 read, 18 used | CC BY 4.0 | https://zenodo.org/records/10617721 |
| J.smith | memory module: mask, contacts, chip | CC BY-SA 3.0 | https://commons.wikimedia.org/wiki/File:RAM_-_closeup_of_connector.jpg |
| D-Kuru | edge contacts | CC BY-SA 3.0 at | https://commons.wikimedia.org/wiki/File:Sapphire_Radeon_HD_5870_%E2%80%93_CrossFire_connection_PNr%C2%B00312.jpg |
| Raimond Spekking | memory module: contacts, laser marks | CC BY-SA 4.0 | https://commons.wikimedia.org/wiki/File:Lifetec_LT9303_-_Motherboard_-_RAM_module-92681.jpg |
| Mister rf | memory module: contacts, laser marks | CC BY-SA 4.0 | https://commons.wikimedia.org/wiki/File:MH4V6445AXJJ-6S.jpg |
| Dllu | microcontroller, mask, capacitors | CC BY-SA 3.0 | https://commons.wikimedia.org/wiki/File:MSP430FR5739.jpg |
| Slick | chip with laser marks | CC0 | https://commons.wikimedia.org/wiki/File:Fritz!Box_Fon_WLAN_7270_v3_Details_2012-10-14-0778.jpg |
| Samtoucan | two small chips, capacitors | CC BY-SA 3.0 | https://commons.wikimedia.org/wiki/File:Two_JRC_RC4580_dual_op_amps_on_a_sound_card_PCB_(144128909).jpg |
| Giovanna 27 | ceramic capacitors | CC BY 4.0 | https://commons.wikimedia.org/wiki/File:Ceramic_capacitors_mounted_on_a_PCB.jpg |
| Alex Khimich | ceramic capacitor | CC BY-SA 3.0 | https://commons.wikimedia.org/wiki/File:SMD_capacitor.jpg |
| Crispin Semmens | ceramic capacitors | CC BY-SA 2.0 | https://commons.wikimedia.org/wiki/File:Surface_mounted_capacitors_(1569347431).jpg |
| oskay | capacitor in solder paste, tracks | CC BY 2.0 | https://commons.wikimedia.org/wiki/File:Solderpaste_3.jpg |
| Phiarc | mask, filled holes, capacitors | CC BY-SA 4.0 | https://commons.wikimedia.org/wiki/File:Filled_vias.jpg |
| marsupium photography | controller board | CC BY-SA 2.0 | https://commons.wikimedia.org/wiki/File:Controller_board_(14837601847).jpg |
| Gabriela P. | section through pins in plated holes | CC BY 4.0 | https://commons.wikimedia.org/wiki/File:Cross-section_of_PCB_pins,_magnification_x50.jpg |
| Grosshardt, Nagy and Laetsch 2019 | sections: plated holes, solder balls, mask over a track | CC BY 4.0 | https://doi.org/10.1186/s42649-019-0009-1 |
| Doranga, Schuldt and Khanal 2022 | sections of solder joints | CC BY 4.0 | https://doi.org/10.3390/ma15186208 |
| Kiernich and others 2025 | sections of plated holes | CC BY 4.0 | https://doi.org/10.3390/s25010140 |

In the repository are only the crops shown above and numbers derived from the rest.

## How to repeat

[boards_read.py](boards_read.py) reads the spectra of PCB-Vision and writes [boards.json](boards.json), the middle spectrum of each
surface on each board. [boards.py](boards.py) needs only that file and prints [boards.txt](boards.txt).
[photographs.py](photographs.py) holds the place of every area that was measured, and the commands for our pictures; it needs the
photographs themselves. The new option `--lamp` of `gnostic-cli picture` sets a single lamp by direction, height, size and share of
room light.
