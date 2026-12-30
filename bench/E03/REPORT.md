# E03: does the reference board hold together, and are its numbers right?

**Question.** Does the reader understand the board file, and do its line, copper and supply path agree with other tools?

**Answer.** Yes, for a board drawn for this project. KiCad itself has never opened the file.

| Check | gnostic | Independent | By |
|---|---|---|---|
| Separate pieces of copper: 23 nets and 3 alignment marks | 26 | 26 | KLayout net extraction |
| Ground area on top, return plane, supply plane, lower ground plane | equal within 0.001 mm2 | 1396.8395, 4630.9816, 2992.4902, 4630.9816 mm2 | KLayout regions |
| Impedance of the 0.374 mm line | 49.90 ohm | 50.01 ohm | [section.py](line/section.py), another field solver |
| Effective permittivity | 3.0011 | 3.000 | same |
| Delay over 100 mm | 577.86 ps | 577.75 ps | same |
| Impedance over the slot in the return plane | 119.4 ohm | 119.8 ohm | same |
| Supply, connector to memory, planes and holes | 1.6524 mohm | 1.6639 mohm | [sheets.py](supply/sheets.py), another solver for sheets of copper |
| Return, connector to memory, planes and holes | 0.5692 mohm | 0.5666 mohm | same |
| What the ground area on top takes off the return path | 0.0679 mohm | 0.0676 mohm | same |

The gates are in [gates/board.json](gates/board.json). Three of them damage the board or its supply network on purpose
and must fail.

The independent line values are limits: the program solves three grids and extrapolates, since its error falls in step
with the grid ([found.txt](line/found.txt)).

## The signal traces

20 traces lead from the memory to the edge connector, all on the top layer. KLayout measures the same length for every
one, 64.4482 mm, on both boards ([check.py](signals/check.py)). Between the balls a trace is 0.13 mm wide, elsewhere
0.374 mm.

| | gnostic | Independent |
|---|---|---|
| 0.374 mm wide | 49.90 ohm, 20.81 ohm/m at 1 GHz | 50.01 ohm, 20.88 ohm/m |
| 0.13 mm wide | 81.02 ohm, 40.53 ohm/m at 1 GHz | 81.25 ohm, 40.67 ohm/m |
| DQ0 from end to end | 371.76 ps, 90.866 mohm, 0.3599 dB at 1.6 GHz | 371.67 ps, 90.866 mohm, 0.3599 dB |

The return plane lies under every trace over its whole length. A gate moves a trace over the slot and must notice it.

**The bit on DQ0.** The program follows the pulse in time, [send.py](bit/send.py) in frequency, with a field solution and
a reading of the board file of its own. Limits: 1 % for the way and the level, 3 mV for six instants on the edges.

| | Independent |
|---|---|
| Half the height arrives after | 373.02 ps |
| Middle of the bit | 293.39 mV |

The program's own values stand in [E08's gates](../E08/gates/board-read-01.json). The highest point of the pulse is not
compared: the program's grid adds a ripple there, and a test shows that it shrinks with the step: 2.17, 1.27, 0.79 and
0.51 mV at 1, 0.5, 0.25 and 0.125 ps. The cards give the level in the middle of the bit.

**Assumed:** the driver (0.6 V, 50 ohm, an edge of 60 ps), 3200 Mbit/s, 17.5 ns from the read command to the bit, and 50 ohm at
the far end. **Not simulated:** crosstalk, the way from the driver to the ball, the driver's own supply current, and the
plane between capacitors and chip.

## A first value that was wrong

The separate program first found 0.0646 mohm for the ground area on top, and the gate failed at the program's 0.0679. That
first value assumed that the pin of the connector conducts perfectly. Through such a pin
the current reaches the lower planes without loss, so the area on top seems to help less. With the pin's plated hole as it is, the separate program finds 0.0679,
0.0676 and 0.0674 mohm at steps of 0.2, 0.1 and 0.05 mm. The gate expects 0.0676 within 2 %.

**Not from a field solution:** inductance of vias and loops (closed formulas). The capacitor values and their losses are
assumptions. **Evidence:** L2 for the line, copper and direct current. L1 for the inductances.

## Repeat

```
cargo run -p gnostic-cli -- verify board --report bench/E03/gates
.tools/venv/bin/python bench/E03/copper/check.py fixtures/board-read-01/board.kicad_pcb
.tools/venv/bin/python bench/E03/line/section.py
.tools/venv/bin/python bench/E03/signals/check.py fixtures/board-read-01/board.kicad_pcb
.tools/venv/bin/python bench/E03/supply/run.py fixtures/board-read-01/board.kicad_pcb        # about 55 s
.tools/venv/bin/python bench/E03/bit/send.py fixtures/board-read-01/board.kicad_pcb
```
KLayout 0.30.14 (GPL-3.0, run as a separate tool, not linked or shipped), NumPy 2.6.0, SciPy 1.18.1.
