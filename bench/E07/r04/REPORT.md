# R04: matched line and one memory bit in four solvers

**Question.** Do the line and the one-bit read agree with ngspice, with Xyce and with equations written separately?

**Answer.** Yes, 114 of 114 checks ([compare.txt](raw/compare.txt)).

| Check | Limit | Largest found |
|---|---|---|
| Line plateaus before and after the echo; matched, open and shorted end | 1e-6 V | below the limit in every arm, 2e-11 V at the shorted end |
| Arrival at the far end against 577.750 ps | 1 ps | 0.08 ps (gnostic) |
| Bit line after sharing, stored 1 and 0 | 0.1 mV | 0.031 mV below 0.545455 V, the same in all four: at 6 ns sharing is 99.9% complete |
| Bit line, its partner and the cell, gnostic against each reference and each of these against Xyce | 1 mV | 0.067 mV; Xyce against the equations 0.011 mV |
| Time at which the cell is back within 5% of its rail | 5 ps | 0.23 ps |
| Energy from the 1 V supply, 6 to 32 ns | 0.5% | 158.076 fJ for a one, 158.710 fJ for a zero, equal to all digits shown |
| Cell voltage below which a one is read as a zero, 0 and 10 mV mismatch, 358 K | 1 mV | 0.12 mV |

All four use the same transistor formula and the same numbers. This checks the solver and the wiring. It does not show
that the numbers describe a real part.

- **ngspice** solves its own netlists, written by hand, with behavioural current sources.
- **equations.py** is seven differential equations and SciPy's Radau solver. The line is a sum of echoes.
- **Xyce** solves netlists of its own, written by hand from the list of design values: transistors, amplifier and
  equaliser as subcircuits, one file for all three lines ([netlists](xyce)). It also adds up the energy from the supply by
  itself, as the voltage of a capacitor. It ran once, on another machine. The comparison reads its stored curves and stops
  if one of them is not the file that was stored.

With a cell of 30 fF instead of 25 fF in Xyce's netlist 32 of the 114 checks fail ([mistakes.txt](xyce/mistakes.txt)).

**Decision.** Wave and bit traces may be shown, labelled as a synthetic device.

## Repeat

```
cargo build --release -p gnostic-cli
bench/E07/r04/run.sh     # about 11 s
XYCE=/path/to/Xyce bench/E07/r04/xyce/run.sh     # Xyce's curves again, about 2 s; CCELL=30f makes the mistake
```

| | |
|---|---|
| ngspice | 47, BSD-3-Clause, source sha256 894e649651f1838a14095e5a5439e7d3aa63e87ede14d283173fda4fcdef675f |
| Xyce | 7.10.0, GPL-3.0-or-later, commit a592a42ae7472151d1c8e3bca0ca62d27476f2f3 of github.com/Xyce/Xyce, built without changes in 10 minutes |
| Trilinos, for Xyce | 14.4.0, commit 975307431d60d0859ebaa27c9169cbb1d4287513 of github.com/trilinos/Trilinos, built in 15 minutes |
| SciPy, NumPy | 1.18.1, 2.6.0, BSD-3-Clause |
| Machine | Apple M5 Pro, macOS 27.2.1; Xyce on a Linux machine with an AMD processor, GCC 12.4 |
