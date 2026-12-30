# E06: from a pad on the board to one memory cell, a hundred times and back

**Question.** Can you go all the way in and out again without losing the place, the part, the cell or a value?

**Answer.** Yes. All 28 gates of the traversal and all 17 of the registration passed ([gates](gates/trips.json),
[registration](r03/registration.json)). The eye comes 1500 times closer, from 48 mm to 31.5 um.

## Traversal

One trip: click a place on the supply pad J1.1, go 30 to 1000 times closer there with the wheel, fly on to the storage
rod of row 512, column 4096, click it, return by the bookmark, and go in and out by hand once more. Half of the trips
go down the plated hole. Every fifth is caught on the way and sent off again.

| Check | Limit | Found |
|---|---|---|
| Drift of the picked point | 0.5 physical pixel | 0.000044 pixel |
| Bookmark against the view it was made from | exact | exact |
| Trips that ended on another part or cell | 0 of 100 | 0 |
| Values of the run that changed, compared bit by bit | 0 | 0 |
| Trips on which the eye was inside the plated hole | 50 of 50 | 50 |
| Requests given up when the eye left early | at least 1 | 11, and none of them turned up later |
| Bricks evicted under a budget of 512 KiB | at least 1 | 12864; every one came back the same |
| Most memory held under that budget | 528 KiB | 512 KiB |
| Focus after five changes of window size | 0.5 pixel | 0.000000 |
| Jump in brightness where the level of detail changes, whole picture | 2 % | 0.0001 % |
| The same in the worst block of 20 x 20 pixels | 2 % | 0.04 % |

**Cold and warm.** The first trip had to make 45 bricks. The other 99 made none, since the rest was still in memory. The cold
trip took 3.70 s and a warm one 3.77 s in the middle: the time goes into pictures, not bricks. Another program filled the card
meanwhile, without it a trip took about 1 s. All bricks held 0.8 MB at most. The process ended with 132 MB of resident memory
against 131 MB at the start; what the driver holds for the graphics card is not in that number.
Every trip is in [gates/trips-rows.json](gates/trips-rows.json).

## Registration (R03)

The package is a STEP assembly of 188 named parts, the die a GDSII and an OASIS file. The STEP file holds where the die
sits: half a turn about x and 0.6168 mm up. [register.py](r03/register.py) reads all files anew and compares them with
the scene of the program, in the board's frame.

| Check | Limit | Found |
|---|---|---|
| Centres and corners of 184 package parts | 1 nm | below 1e-6 nm |
| Volumes of the same parts | 1e-6 | 3e-12 |
| Alignment marks, bump lands and outline of the die | 1 nm | below 1e-6 nm |
| 66 parts of 6 landmark cells, four of them the corners of the array | 1 nm | below 1e-6 nm |
| Control: the half turn left out | must fail | 1.4 mm off |
| Control: one column off | must fail | 140 nm off |

Residuals of 628 landmarks are in [residuals.csv](r03/residuals.csv), the object numbers in registration.json.

The agreement is this good because all files come from the same drawings. It shows that every transform, name and unit
is right on the way through three formats. It says nothing about how well a real die sits on a real package.
The STEP file is written and read by the same library, Open CASCADE. As a second look, the die's placement is also taken
from the bare text of the file. Pads and vias overlap the substrate, as they do in the program.

## What the tests found

1. **Light came through the walls of drilled holes** in both of our tracers. See the [E05 report](../E05/REPORT.md).
2. **A change of detail was visible** when voltages were painted on: the worst block jumped by 16 %, though the whole
   picture kept its brightness. Levels now blend into each other and are the same where one takes over. A control
   without the blend still finds the 16 %.
3. **The open row looked like all zeros from afar.** It now shows the mean of its cells.
4. Three gates were wrong before the program was: one aimed at the middle of the view instead of the rod, one asked
   for a hole narrower than the real one, one compared levels that never follow each other.

**Deviation.** The docket wants coarser detail below 0.65 pixel. Here it is 0.55, because levels are a factor of two
apart and finer detail starts at 1.25: at 0.65 the choice would flip back at once.

**Not covered.** The presses and turns of the wheel are fed into the program and do not come from a real mouse. The
whole pyramid of cell states is only 43 MB, so with the usual budget of 512 MB nothing is ever evicted.

**Evidence.** L1 for the geometry. The state shown in the cells has the level of its run, see [E08](../E08/REPORT.md).

## Repeat

```
cargo run --release -p gnostic -- trips runs/base --out bench/E06/gates       # about 3 minutes
bench/E06/r03/run.sh                                                          # about 5 seconds
```
Open CASCADE 8.0.1 through cadquery-ocp (LGPL-2.1 with exception) and KLayout 0.30.14 (GPL-3.0) are separate tools and
not shipped.
