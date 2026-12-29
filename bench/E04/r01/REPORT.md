# R01: one warming resistor, solved whole and in two parts

**Question.** Does the partitioned runner give the answer of a single equation, and of an independent coupling library?

**Answer.** Yes. Every arm is within 1e-5 K of the docket's table at 1, 5 and 20 s for both drives ([table.md](table.md)).

| Check | Limit | Result |
|---|---|---|
| One equation (Runge-Kutta) against the table | 1e-6 K | 4.1e-7 K, which is the table's own rounding |
| Two parts, windows of 100, 50 and 25 ms | 1e-5 K | at most 4.4e-7 K |
| Error against the single equation when the window is halved | falls | 1.19e-7, 2.96e-8, 7.41e-9 K (1 A), four times less each time |
| One window rejected on purpose at 1 s | same history | 1 rejected, digest of the whole history identical |
| Feedback switched off | tends to 320 K | 319.865241 K at 20 s, 320.000000 K at 100 s |
| Direction of the feedback | 1 A heats more as it warms, 10 V less | both correct |
| Energy out of balance | 0.1% | below 1e-11 J of 214 J |

**preCICE** ran at the same three windows with implicit coupling. It has no way for a participant to refuse a window, so
runs with at least 6 iterations stand in for that check: at 1 A they restore the checkpoint 2000 times instead of 1124 and end on
the same temperatures to 1e-11 K.

**Cost.** gnostic runs both parts in one process: 3 to 9 ms and 4.7 MB for all arms together. preCICE runs two
processes joined by sockets: 0.1 to 0.3 s, 7.7 MB each. The first preCICE run took 1.3 s because the program was cold.
This is one small fixture, so it says nothing about large meshes.

**Decision.** Keep the own runner. preCICE stays a separate program for comparison and is not linked or shipped.

## Repeat

```
cargo run --release -p gnostic-cli -- verify r01 --require-ledgers --report bench/E04/r01/gates
bench/E04/r01/precice/build.sh   # once, fills .tools/prefix
bench/E04/r01/precice/run.sh
cd bench/E04/r01 && python3 table.py
```

| | |
|---|---|
| preCICE | 3.5.0, LGPL-3.0, source sha256 cf60ae64b5f738a45c5bc06e39321c3b3a987f4115b401a30246222194797e99, built without MPI, PETSc and Python |
| Eigen | 3.4.0, MPL-2.0, source sha256 8586084f71f9bde545ee7fa6d00288b264a2b7ac3607b974e54d13e7162c1c72 |
| Machine | Apple M5 Pro, macOS 27.2.1 |

The two source hashes were taken from a second download of the same release archives, after the first copies were deleted.
