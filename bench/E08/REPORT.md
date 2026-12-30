# E08: a board, a memory and the heat of 20 billion reads

**Question.** Do supply, board, package, memory and heat give one consistent answer when each is solved by itself and
they only exchange voltages, currents, joules and temperatures?

**Answer.** Yes, for this synthetic device: 45 of 45 gates ([gates](gates/board-read-01.json)). The coupled run still
needs an independent reviewer before it can be called L3.

| Check | Limit | Found |
|---|---|---|
| Five parts against the same netlist in one piece | 1 mV, 5 ps | 0.028 mV, 0.01 ps |
| Energy out of balance after 900 s, of what was exchanged | 0.1% | 0.005% |
| Step halved | 1 mV | 0.012 mV |
| Cycle model on cycles it never saw | 1e-4 of a cycle | 7.2e-5 |
| Cycle model against 80 cycles solved in full | 1% of the rise | 0.07% |
| No air: warmth gained against heat put in | 0.1% | 0.022% |
| Cooling changed and set back | same digest | same digest |
| The bit on DQ0 at the connector, against [another program](../E03/bit/send.py) | 1%: 373.02 ps, 293.39 mV | 373.09 ps, 293.41 mV |
| Lowest pad voltage of a read, against [ngspice](pad/check.py) | 2 uV | 0.02 uV |

**What more cooling does** (h from 10 to 25 W/m2K, after 900 s): the die is 1.24 K cooler, a stored one holds half its
margin for 2.31 s and not 2.12 s, and the margin left after 64 ms is 0.075 mV higher. The lowest pad voltage falls by
0.11 mV. That hangs on the ringing described below, so treat it as a trend.

**With the feedback cut**, the circuit never notices that it is warm and the die ends 0.53 K cooler.

## Why the lowest pad voltage moved further than expected

With the signal traces on the board the lowest voltage at the pads went from 0.926024 to 0.925896 V. The estimate had been
0.01 mV, the change is 0.128 mV. The estimate was wrong, not the program.

- **What the estimate assumed.** It took the current that the memory draws from a recorded read and kept it. But that current
  rings with the network, and the ring's pitch moves with it.
- **What happens.** Half the capacitance of the planes, 324 pF, swings against the inductances around the pads (package
  91 pH, near capacitors 516 pH, board 665 pH) at 1.06 GHz. That is 48.8 swings in the 46 ns from one read to the next, and
  they hardly die down. So each read starts in the swing that the last one left, and its phase decides how low the voltage
  falls. The supply plane lost 0.42 % of its capacitance to the new gaps in it, which shifts that phase.
- **How we know.** [check.py](pad/check.py) has ngspice solve the whole read again, with a netlist of its own for the memory. Change
  in all: -130.0 uV there, -130.1 uV in the program. From the inductance alone: +36.7 and +36.6 uV. From the capacitance of the
  planes alone: -157.4 uV in both. Raised by 0.42 % for ngspice alone, the capacitance makes the check fail, as it must.
- **What this says about reality.** The planes are modelled as one capacitor at each end, without loss in the dielectric. A real
  board would damp this ringing more, and it would depend less on such small changes. Read the third digit of the lowest
  voltage as a property of the model.

## Three things this ticket got wrong first

1. The first heat model was three bodies with textbook formulas. A field solution ([field.py](heat/field.py)) put the die
   13.9 K above the air and not 5.1 K, with the package of that time: the thin traces in the package carry little heat, and the formulas skipped them.
   The bodies are now cut out of a field solved in Rust. Both programs agree within 0.8% at rest.
2. The averaging check first used bodies so small that the die settled inside one cycle. That hides the error it looks
   for. All bodies in the check are now slower than a cycle, and the error falls with the number of cycles as it should.
3. After 10 s, femtosecond ticks no longer fit a floating-point number. The solvers now count from the start of each
   window, and a gate demands the same bits at 900 s as at 0 s.

## How well six bodies follow the field

Die temperature above the start, constant power, from [field.json](heat/field.json):

| | 10 s | 60 s | 240 s | 900 s |
|---|---|---|---|---|
| Field, second program | 8.31 K | 9.35 K | 10.39 K | 10.85 K |
| Run | 9.02 K | 9.84 K | 10.69 K | 11.07 K |

So the die temperature carries a model error of up to 0.7 K while it warms and 0.2 K at rest. With the smaller package it was
0.5 and 0.1 K. At rest most of it is the grid: the run's bodies come from a field with steps of 0.05 mm, where the second
program finds 10.99 K too, and 10.85 K at 0.025 mm. The effect of cooling, 1.24 K, is larger than both. The film coefficient
and the material values are assumptions with no measurement behind them.

## Repeat

```
cargo run -p gnostic-cli -- verify board-read-01 --backend cpu --refine 2 --report bench/E08/gates
cargo run -p gnostic-cli -- run board-read-01 --out runs/base
cargo run -p gnostic-cli -- branch runs/base --set heat.h_W_m2K=25 --out runs/cooled
cargo run -p gnostic-cli -- compare runs/base runs/cooled --align physical-time
.tools/venv/bin/python bench/E08/heat/field.py runs/base bench/E08/heat/field.json     # 1 to 4 minutes
.tools/venv/bin/python bench/E08/pad/check.py out/pad                                  # ngspice, a few seconds
```
MFEM, MOOSE, deal.II, hypre and AMReX from section 11 were not run: the field program above answers the question at hand.
