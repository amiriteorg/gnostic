# E03: does the reference board hold together, and are its numbers right?

**Question.** Does the reader understand the board file, and do its line, copper and supply path agree with other tools?

**Answer.** Yes, for a board drawn for this project. KiCad itself has never opened the file.

| Check | gnostic | Independent | By |
|---|---|---|---|
| Separate pieces of labelled copper | 3 | 3 | KLayout net extraction |
| Ground and supply plane areas | equal within 0.001 mm2 | 4630.9816, 3004.9822 mm2 | KLayout regions |
| Impedance of the 0.374 mm line | 49.90 ohm | 50.00 ohm | [section.py](line/section.py), another field solver |
| Effective permittivity | 3.0011 | 3.000 | same |
| Delay over 100 mm | 577.86 ps | 577.75 ps | same |
| Impedance over the slot in the return plane | 119.4 ohm | 119.8 ohm | same |

The gates are in [gates/board.json](gates/board.json). Three of them damage the board or its supply network on purpose
and must fail.

The independent line values are limits: the program solves three grids and extrapolates, since its error falls in step
with the grid ([found.txt](line/found.txt)).

**Not from a field solution:** inductance of vias and loops (closed formulas). The capacitor values and their losses are
assumptions. **Evidence:** L2 for the line, copper and direct current. L1 for the inductances.

## Repeat

```
cargo run -p gnostic-cli -- verify board --report bench/E03/gates
.tools/venv/bin/python bench/E03/copper/check.py fixtures/board-read-01/board.kicad_pcb
.tools/venv/bin/python bench/E03/line/section.py
```
KLayout 0.30.14 (GPL-3.0, run as a separate tool, not linked or shipped), NumPy 2.6.0, SciPy 1.18.1.
