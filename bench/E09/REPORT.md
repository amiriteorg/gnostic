# E09: the first journey that can be played through

**Question.** Does section 1 of the docket work from end to end: light the board, go down to a cell, stop
and stretch time, change the cooling, compare, and take a picture along that explains itself?

**Answer.** Yes. All 41 gates pass, in a real window ([gates](gates/window/journey.json)) and without one
([gates](gates/journey.json)). Whether the pictures are photorealistic was not tested here. Since then they were
measured against real boards: [photographs.md](../E05/look/photographs.md).

| The docket asks for | What the test does | Result |
|---|---|---|
| A light that changes no measurement | moves the key lamp by its slider | 15 % of the picture changed, no value of the run |
| Pick a copper pad and enter the plated hole | click, then the wheel | supply on the card within 0.05 mV of the record |
| Follow the conductor to the package | button "Follow VDD" | pad, via, ball D1 |
| The return current under the board | drag until the eye is below | return plane picked, net GND |
| Read one cell, pause, step | Volts, play, pause, single steps | steps land on steps the solver accepted |
| Slow motion | speed at a hundredth, once and twice | time runs as the bar says, within 0.04 % |
| Seek and repeat | click and drag on the waveform | the recorded state again; 9 to 10 ns goes round |
| Fifteen minutes of warming | plays to the end | die at 311.068 K, as recorded |
| Change the cooling and compare | slider to 25 W/m2K, "Repeat the same reads" | solved in 4.4 s while 227 frames were drawn; only the cooling differs, same workload |
| What it does | table and the same view of both runs | die 1.24 K cooler, margin after 64 ms 0.075 mV larger |
| Follow the bit off the board | click its trace, "Follow DQ0", "Go to the middle of the bit" | the bit on the card is the one in the cell; arrival, level and voltage as recorded |
| Export | picture and a file beside it | run, observation, evidence, instant, playback ratio and scale agree with the screen |
| Cut open by hand | upright, deeper, close | no value of the run changes |
| All seven panels at three window sizes | open each | none leaves the window or covers the header |

## Pictures

| | |
|---|---|
| ![Board](pictures/1-board.png) | ![Supply pad cut open](pictures/15-section.png) |
| ![One cell in the open row, 9 ns into the read](pictures/8-access.png) | ![Two coolings compared](pictures/11-comparison.png) |
| ![The bit that was read, at the edge connector](pictures/17-bit.png) | ![The supply beside the charge](pictures/9-waveform.png) |

## Start-up and frame times

First picture 0.3 to 0.8 s after the start. Frame times in the real window are in the [E05 report](../E05/REPORT.md).

## What the journey found

1. Tall panels covered the header with the observation and the evidence level in small windows. They now end below it.
2. At 0 ns the supply reads 1028.6 mV at the chip and 1026.5 mV at the pad with 1.0 V set. That is no error: the
   recorded read ends at the same value, 1028.5 mV, still rising and falling every 15 ns. The solver looks for the state that
   repeats from read to read, so each read starts in the swing the last one left. The card now says so.

3. A click on a trace picked the solder mask above it and not the trace that one sees through it. A click now goes on to the
   copper right under the mask.
4. The card of the bit covered the scale bar, and its button lay out of sight. The card now ends above the bar and begins with
   the values. A gate checks this at three window sizes.

## Limits

- Presses, drags and the wheel are fed into the program's input, in the real window too. Nobody else has used it yet.
- The model behind it is synthetic. The coupled run is L2 and waits for an independent reviewer before it can be L3.
- The docket lets E09 claim a coupled prototype only when R01 to R04 and its earlier gates pass. R04 was done with
  ngspice and Xyce, R02 with Mitsuba and pbrt-v4.

## Repeat

```
cargo run --release -p gnostic-cli -- run board-read-01 --out runs/base
cargo run --release -p gnostic -- journey runs/base --out out/journey            # about 80 s, no window
cargo run --release -p gnostic -- journey runs/base --out out/journey --window   # about 130 s
```
