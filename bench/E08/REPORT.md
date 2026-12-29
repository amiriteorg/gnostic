# E08: a board, a memory and the heat of 20 billion reads

**Question.** Do supply, board, package, memory and heat give one consistent answer when each is solved by itself and
they only exchange voltages, currents, joules and temperatures?

**Answer.** Yes, for this synthetic device: 37 of 37 gates ([gates](gates/board-read-01.json)). The coupled run still
needs an independent reviewer before it can be called L3.

| Check | Limit | Found |
|---|---|---|
| Five parts against the same netlist in one piece | 1 mV, 5 ps | 0.036 mV, 0.07 ps |
| Energy out of balance after 900 s, of what was exchanged | 0.1% | 0.005% |
| Step halved | 1 mV | 0.036 mV |
| Cycle model on cycles it never saw | 1e-4 of a cycle | 7.2e-5 |
| Cycle model against 80 cycles solved in full | 1% of the rise | 0.07% |
| No air: warmth gained against heat put in | 0.1% | 0.023% |
| Cooling changed and set back | same digest | same digest |

**What more cooling does** (h from 10 to 25 W/m2K, after 900 s): the die is 1.42 K cooler, a stored one holds half its
margin for 1.91 s and not 1.73 s, and the margin left after 64 ms is 0.100 mV higher. The lowest pad voltage moves by
0.13 mV. That is only four times the error of the time step, so treat it as a trend.

**With the feedback cut**, the circuit never notices that it is warm and the die ends 0.84 K cooler.

## Three things this ticket got wrong first

1. The first heat model was three bodies with textbook formulas. A field solution ([field.py](heat/field.py)) put the die
   13.9 K above the air and not 5.1 K: the thin traces in the package carry little heat, and the formulas skipped them.
   The bodies are now cut out of a field solved in Rust. Both programs agree within 0.8% at rest.
2. The averaging check first used bodies so small that the die settled inside one cycle. That hides the error it looks
   for. All bodies in the check are now slower than a cycle, and the error falls with the number of cycles as it should.
3. After 10 s, femtosecond ticks no longer fit a floating-point number. The solvers now count from the start of each
   window, and a gate demands the same bits at 900 s as at 0 s.

## How well six bodies follow the field

Die temperature above the start, constant power, from [field.json](heat/field.json):

| | 10 s | 60 s | 240 s | 900 s |
|---|---|---|---|---|
| Field, second program | 11.34 K | 12.43 K | 13.46 K | 13.90 K |
| Run | 11.83 K | 12.75 K | 13.64 K | 14.02 K |

So the die temperature carries a model error of up to 0.5 K while it warms and 0.12 K at rest. The effect of cooling,
1.42 K, is far larger. The film coefficient and the material values are assumptions with no measurement behind them.

## Repeat

```
cargo run -p gnostic-cli -- verify board-read-01 --backend cpu --refine 2 --report bench/E08/gates
cargo run -p gnostic-cli -- run board-read-01 --out runs/base
cargo run -p gnostic-cli -- branch runs/base --set heat.h_W_m2K=25 --out runs/cooled
cargo run -p gnostic-cli -- compare runs/base runs/cooled --align physical-time
.tools/venv/bin/python bench/E08/heat/field.py runs/base bench/E08/heat/field.json     # about 50 s
```
MFEM, MOOSE, deal.II, hypre and AMReX from section 11 were not run: the field program above answers the question at hand.
