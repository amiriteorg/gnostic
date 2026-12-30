# Real signal traces on the board: what changed, and was it foreseen?

**Question.** The board got 20 signal traces, an edge connector, a larger package, a ground area on top and a bit that
leaves the memory. Which results moved, and do they move as worked out beforehand?

**Answer.** All but one do. The lowest voltage at the memory's pads moved 13 times further than estimated, and the estimate
was at fault.

| Value | Before | Estimate | Result |
|---|---|---|---|
| Supply path, connector to memory and back | 2.6204 mohm | 2.5712 mohm | 2.5706 mohm |
| Its inductance | 655.0 pH | 662.4 pH | 664.6 pH |
| Capacitance of the planes | 651.33 pF | 648.6 pF | 648.62 pF |
| Package | 1.9714 mohm, 91.29 pH | unchanged | unchanged |
| **Lowest voltage at the pads, first read** | 0.926024 V | 0.92601 V | **0.925896 V** |
| Die after 900 s | 314.02 K | 311.2 K | 311.07 K |
| Package after 900 s | 311.28 K | 306.7 K | 306.53 K |
| Board under the chip after 900 s | 303.14 K | 303.1 K | 302.97 K |
| A stored one keeps half its margin for | 1.73 s | about 2 s | 2.12 s |
| Impedance of a trace, 0.374 mm wide | no trace | 50.01 ohm | 49.90 ohm |
| The same between the balls, 0.13 mm wide | no trace | 81.25 ohm | 81.02 ohm |
| The bit on DQ0, time on the trace | no bit | 373.02 ps | 373.09 ps |
| Arrival after the start of the read | no bit | 31.873 ns | 31.873 ns |
| Level in the middle of the bit | no bit | 293.39 mV | 293.41 mV |
| Volume of the solder balls | 0.5707 mm3 (16 balls) | 1.2841 mm3 (36 balls) | 1.2841 mm3 |

"Before" is source `1d46f752`, "Result" is `2257a652`. All 625 gates hold on it ([table](../pass/20261230T0256Z-2257a6521586/TABLE.md)), with
the 135 unit tests. The estimates for path, heat and signals come
from programs that share no code with this one: [sheets.py](../E03/supply/sheets.py), [field.py](../E08/heat/field.py),
[send.py](../E03/bit/send.py). They were made before the program's own values. The volume of the balls was worked out by hand
from the shape of one ball, a sphere cut flat at both ends, and the count of 36.

**Where an estimate missed**

- **Lowest voltage at the pads.** 0.128 mV lower, not 0.01 mV. The estimate kept the memory's current as it was. In truth the planes
  and the inductances around the pads ring at 1.06 GHz from one read into the next, and 0.42 % less capacitance shifts the
  phase of that ring. ngspice finds the same change to 0.1 uV. [All of it](../E08/REPORT.md#why-the-lowest-pad-voltage-moved-further-than-expected)
- **The ground area on top.** The first separate value was 0.0646 mohm and the program found 0.0679. That first value assumed
  that the connector's pin conducts perfectly; with its plated hole it is 0.0676. [More](../E03/REPORT.md#a-first-value-that-was-wrong)

## What the pass found

The first full pass failed at the new stop: 1 of 478 gates ([kept](../pass/20261230T0230Z-f560cf304623/NOTE.txt)). The board file says that the
edge at the connector is slanted, but only the drawing for the eye had the slant. The plain model, against which the drawing is
checked, now has it too. How deep it goes is assumed: 0.5 mm along the board and 0.29 mm into it from both faces. The heat
model leaves it out, which is less than 0.1 % of the laminate.

## What is new

- **Signals.** 20 traces with the pins of a small low-power memory, all on the top layer, each 64.448 mm long. The return plane lies under
  all of them.
- **Edge connector.** 20 signal and 11 ground fingers, gold on nickel. It has its own stop.
- **Package.** 36 balls, 5.6 mm wide. The die sits 0.8 mm off its middle, above the supply balls, so the supply results can
  be compared.
- **Ground area on top**, on both boards. Without it the return path would be 0.068 mohm longer, 2.6 % of the whole path.
  A gate holds that difference, so that it cannot be lost unnoticed.
- **One bit.** It is the one that the simulated read finds in row 512, column 4096. The program takes it from the sense
  amplifiers. If they hold the wrong value, the wrong bit is sent; if the column is read too early, none is. Both have a gate.

**Assumed, and said so on the card:** 17.5 ns from the read command to the bit, a driver of 0.6 V and 50 ohm, an edge of 60 ps,
3200 Mbit/s, 50 ohm at the far end. **Not simulated:** crosstalk, the way from the driver through die and package to the
ball, the current that the driver takes from the supply, and the plane between capacitors and chip. **Left out:** reset,
calibration, data mask and separate supplies, which a real memory of this kind has.

## Pictures

| | |
|---|---|
| ![Board](board.png) | ![Chip and capacitors](chip.png) |
| ![Edge connector](edge.png) | ![Package contact, cut open](contact.png) |

The card of the bit in a small window: ![](card.png)

## Speed

These are the times when the traces were added. The program has become faster since, and `speed --against` now takes a
folder of recordings: [new times](../E05/outline/REPORT.md).

Timed frame by frame without a window, old and new board in turn, so that whatever else the card does slows both alike
(`gnostic-cli speed --against`). Median of 60 pairs per size, one 40 s run. The card was 91 to 98 % busy with another
program, so the milliseconds are too high; the ratios count. In brackets the middle half of the pairs
([raw](speed/new-old.txt)).

| Stop | 1200 × 640, old → new | new over old | 1440 × 768, old → new | new over old |
|---|---|---|---|---|
| Board | 6.1 → 7.0 ms | 1.15 (1.06 to 1.28) | 7.9 → 9.3 ms | 1.19 (1.10 to 1.30) |
| Chip and capacitors | 16.4 → 20.5 ms | 1.25 (1.22 to 1.30) | 22.4 → 28.1 ms | 1.25 (1.22 to 1.29) |
| Supply pad | 13.5 → 19.1 ms | 1.42 (1.35 to 1.46) | 18.3 → 26.8 ms | 1.46 (1.41 to 1.51) |
| Via | 14.4 → 17.8 ms | 1.23 (1.19 to 1.27) | 20.5 → 24.9 ms | 1.22 (1.18 to 1.24) |
| Return plane from below | 7.0 → 8.6 ms | 1.25 (1.13 to 1.37) | 9.6 → 11.8 ms | 1.25 (1.18 to 1.33) |
| Package contact | 22.2 → 26.8 ms | 1.20 (1.15 to 1.26) | 31.1 → 36.7 ms | 1.18 (1.15 to 1.20) |
| Memory array | 3.1 → 3.3 ms | 1.06 (0.99 to 1.21) | 4.4 → 4.6 ms | 1.05 (0.99 to 1.18) |
| Memory cell | 7.9 → 8.1 ms | 1.03 (0.98 to 1.06) | 11.2 → 11.5 ms | 1.02 (0.99 to 1.06) |

The edge connector is new; the old board has nothing there to compare with. It takes 10.9 and 14.4 ms, less than the chip.

Which part of the change costs the time, by the same comparison against two boards made only for it ([without the
area](speed/without-area.txt), [without area and vias](speed/without-area-and-vias.txt)):

- The ground area on the top costs nothing that can be measured: 0.92 to 1.11 with it against without it.
- Its 38 vias, which also cut openings into the supply plane, cost 1.33 to 1.36 at the supply pad. At the other stops
  the difference disappears in the scatter, which was larger in these two runs.
- What remains, about 1.2 at the board, chip, via, plane and contact, comes from the other changes: the traces, the edge
  connector and the package with 36 balls. These were not taken apart.

**Still open:** which window sizes each stop holds in a real window. That needs a quiet card, and this one was busy the
whole time. Until it is timed, the sizes in the [E05 report](../E05/REPORT.md) are those of the older board.
