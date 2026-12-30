# A second machine: do the same sources give the same numbers there?

**Question.** Do the checks that only calculate also pass on another kind of processor and another system, and does a run made
there hold the same numbers?

**Answer.** Yes, on a 16-core x86 machine under Linux, against the Apple M5 Pro on which everything else was recorded.

| | Source `1d46f752` | Source `2257a652` | Source `a8b8de47` |
|---|---|---|---|
| audit | 20 of 20 | 20 of 20 | 20 of 20 |
| r01 | 39 of 39 | 39 of 39 | 39 of 39 |
| line | 21 of 21 | 21 of 21 | 21 of 21 |
| dram | 48 of 48 | 48 of 48 | 48 of 48 |
| board | 50 of 50 | 69 of 69 | 69 of 69 |
| board-read-01 | 37 of 37 | 45 of 45 | 45 of 45 |
| optics, with Vulkan in software | 42 of 42 | not run | not run |
| unit tests | 129 of 129 | 135 of 135 | 170 of 170 |

**The run, number by number** ([same-run.py](../../tools/same-run.py)). It follows the log of both runs and compares what stands
at the same place. Digests are left out: one last digit that differs changes them.

| | `1d46f752` | `2257a652` | `a8b8de47` |
|---|---|---|---|
| Numbers | 1 011 100 | 1 010 305 | 1 010 305 |
| Equal to the last bit | 522 147 | 491 100 | 491 100 |
| Anything else that differs | 0 | 0 | 0 |
| Furthest apart: a measure of error | 5.0e-7 | 6.1e-7 | 6.1e-7 |
| Furthest apart among physical quantities: energy stored in the board | 4.8e-10 | 4.2e-10 | 4.2e-10 |

Shares are of the largest value of the same kind.

**Why not equal to the last bit.** Probably because the two systems round sine, exponential and the like differently. It was
not looked into. A run's digest therefore proves sameness on one machine only.

**Not run there:** the pictures, their speed, and some of the outside programs (KLayout, ngspice, preCICE). The machine has no
graphics card that could be used. pbrt-v4 and Xyce were built and run there ([R02](../E05/r02/REPORT.md),
[R04](../E07/r04/REPORT.md)).

**What GitHub's machines run** (`.github/workflows/ci.yml`) was chosen by these times, at `--refine 1`. Every gate held in
both. The software driver is Mesa's llvmpipe 26.2.4 on four processors of the Linux machine, source `ef2633b1`; the other
column is GitHub's own macOS machine with a virtual Apple M1 card, source of the first public version. An earlier run on the
four processors took a quarter to a third longer for the last two rows.

| Seconds | GitHub, macOS | Linux, four processors, software driver |
|---|---|---|
| line, dram, r01 together | 4 | 3 |
| board | 86 | 65 |
| board-read-01 | 78 | 50 |
| outline | 11 | 22 |
| optics | 649 | 722 |
| look | 1522 | 1085 |

So what calculates runs on all three systems, and the pictures on macOS and Linux, in two jobs side by side.

**A third machine**, a Windows laptop with an NVIDIA card, ran the pictures and their speed ([E05](../E05/REPORT.md#frame-times)).

## Repeat

On each machine, from the same source (`gnostic-cli source` prints its digest):

```
cargo build --release --locked -p gnostic-cli
gnostic-cli audit fixtures/browser --expect-stops 52
gnostic-cli verify <case> --refine 2 --report DIR       # r01 with --refine 1; line, dram, board, board-read-01
cargo test --workspace --locked
gnostic-cli run board-read-01 --out RUN
```
Then bring one run to the other machine: `python3 tools/same-run.py RUN OTHER`.
