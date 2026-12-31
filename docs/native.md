# Gnostic, the native instrument

One read of a memory, solved together with its supply, board, package and heat, and repeated for 15 minutes. You move
through it from the whole board down to one memory cell. The window is built on macOS with Apple Silicon and
tested there. It has also been run and measured on Windows 11, on a laptop with an NVIDIA card. The calculations also run
under Linux, see "On a second machine".

## Start it

You need Rust; the version is pinned in `rust-toolchain.toml`. From the root of the repository:

```
cargo run --release -p gnostic-cli -- run board-read-01 --out runs/base      # 900 s of reads, once, about 3 s
cargo run --release -p gnostic -- open runs/base --offline
```

To look at two coolings side by side, make a branch first:

```
cargo run --release -p gnostic-cli -- branch runs/base --set heat.h_W_m2K=25 --out runs/cooled
cargo run --release -p gnostic -- open runs/base runs/cooled --offline
```

Newton's rings, the calibration case, opens with `gnostic open rings`.

The window opens first. The graphics card is opened and the run is read beside it, so it can be moved, resized and closed
from its first moment. Until the card is open nothing can be drawn, and only the title says what it waits for. From then on
the window says it itself.

The first start takes longer than later ones, because the driver of the graphics card translates the programs that work out
the light; some drivers need more than a minute for it. The window says how many of them are ready. The picture comes as
soon as its own parts are ready, and the line below it says what is still missing. Drivers usually keep the result. To
watch a first start with times:

```
RUST_LOG=info cargo run --release -p gnostic --example first-start -- runs/base
```

With `--read-for 1.5` reading the run takes one and a half seconds longer. A machine that knows the programs already is fast.
`--features slow-start` makes it slow or breaks it on purpose. None of this is in the program without that feature:

| Variable | What it does |
|---|---|
| `GNOSTIC_SLOW=1` | Every program for the card takes one to five seconds longer, times this number. |
| `GNOSTIC_CARD=1` | Each of the two steps in which the card is opened takes so many seconds longer. |
| `GNOSTIC_BREAK=filter` | The shader of that name gets a mistake. With `card` the card cannot be opened. |

## Move about

| | |
|---|---|
| Drag | turn |
| Right drag, or drag with Shift | slide |
| Wheel | go in or out at the pointer |
| Click | select a part and read its values |
| F | go to the selected part |
| Space | play or pause |
| Left and right arrow | one accepted step of the solver |
| 1 to 9 | the nine stops |
| B | keep this view |
| Plus and minus | go in or out |
| Escape | close the panel, then deselect |

## What you see

- **As it looks.** Light from lamps, followed through the solids, as a camera or a light microscope would show it. Where
  the picture is narrower than 0.29 mm, light can show nothing finer, and a computed electron microscope takes over. The
  line at the bottom always says which of the two it is, and with what lens or beam.
- **Net, Heat, Volts** paint a value of the simulation over the picture.
- **Parts** adds a colour to each part of a memory cell, because the electron picture is grey. The legend calls it "Added
  colour".
- **The bit that was read** leaves the board at the stop "Edge connector". Its card says what it is, when it arrives, how
  long the way took, and what of that is assumed.
- Click a part and its card says what it is, why it looks that way, and which of its surfaces were measured, fitted to
  measurements, taken from a data sheet or chosen.

What is drawn for the eye is a separate set of solids. No solver reads it.

## Check it

| Command | What it does |
|---|---|
| `tools/pass.sh` | every gate, recorded with the digest of the source; no frame times |
| `gnostic-cli verify <case> --refine 2 --report DIR` | one case: line, dram, r01, board, board-read-01, optics, look, outline |
| `gnostic trips runs/base --out DIR` | a hundred trips from a pad to one cell and back |
| `gnostic journey runs/base --out DIR [--window]` | the whole journey with presses, drags and the wheel |
| `gnostic motion runs/base --size 1920x1080 --out DIR` | what the window shows while the view turns, against the picture at rest; `--stop K` for one stop. The limits hold for this window and for 1440 x 900, which is the size without `--size` |
| `gnostic measure runs/base` | frame times in a real window |
| `cargo run --release -p gnostic --example input-lag -- runs/base` | how long it takes from an input to the picture, see below |
| `gnostic beside runs/base OTHER ITS_RUN` | whole frames against another build of the program, one from each in turn, without a window |
| `gnostic-cli speed --save DIR`, then `--against`, `--same`, `--count` with it | the samples alone against a kept version: time, whether the picture is the same, and what a ray looks at |
| `bench/E06/r03/run.sh` | the package's STEP file against the layout and the program's own scene |
| `python3 tools/same-run.py RUN OTHER` | two runs number by number, for example from two machines |

`gnostic-cli picture chip --size 1600x1000 --samples 8192 --out FILE` draws one stop without a window; `--plain` draws the
solids that the solvers use instead of the ones made for the eye, and `--across 6e-6` goes in until the picture is that many
metres wide. `gnostic-cli surfaces` prints where the look of every
surface comes from: measured, fitted to measurements, from a data sheet, calculated, or chosen. The app shows the same list under "About".

GitHub runs a part of this for every push: the unit tests and the gates of everything that calculates on macOS, Windows and
Linux, and the gates of the pictures on macOS and, drawn by the processor, on Linux. Its machines have no graphics card of
their own, so frame times, the picture in motion and the journey in the window are not checked there.

Reports with numbers lie in `bench/`. The outside programs they compare with are separate and not part of Gnostic; a
check whose program is missing is reported as not run.

## From an input to the picture

`input-lag` opens the program's own window at the board, the package contact and the memory cell. It turns the view with the
button held down: with 240 single inputs from rest, at any moment between two refreshes, and with 1200 inputs in the middle
of a movement. Then it says how long it took until the screen showed what each input did, and where the time went. It takes
about five minutes. Leave the mouse alone meanwhile, and keep the screen on and unlocked.

| | macOS | Windows |
|---|---|---|
| An input begins | when the system stamps the event | just before the event is given to the system |
| It ends | when the system says it showed the picture (`presentedTime`) | when the desktop has the picture with that frame's mark in it (Desktop Duplication) |
| Included | the system's way to the window, everything the program and the card do, the wait for the screen | the same |
| Not included | the mouse and its cable, the time the panel takes to change, and the time from the top of the screen down to the spot | the same, and up to one refresh between the finished desktop and the screen |
| `--by system`, usual | acts as a mouse; needs Accessibility under Privacy & Security | acts as a mouse; no permission needed |
| `--by hand` | you turn the view yourself; no permission needed | |
| `--by inside` | events from the program itself; without the system's way to the window, so not the whole time | |

Without a permission it says so and sends nothing. macOS tells when it showed a picture only on a real screen. On a virtual
one, as when a Mac without a screen is used from afar, the times end when the card was done, and the table says so. On
Windows run it at the machine itself and not over a remote desktop. `--report FILE` keeps every input.

With `--by system` it holds down the button of the real mouse. It lets go at once and sends nothing more if the window ends,
if anything else lies over the window at the pointer, or if the screen can no longer be watched. It also lets go on Ctrl+C and
if it breaks down itself. To stop it, press any key: the window has the keyboard then. On Windows it also counts, while the
inputs come, the pictures of the desktop, the marks in them that could not be read, and how often it got more than one
picture at once, whose time is then that of the last. If more than 1 % of the marks could not be read, the run is not valid.
It says so, writes `"valid": false` into the file and ends with an error.

## On a second machine

The checks that only calculate need no graphics card: `audit`, `r01`, `line`, `dram`, `board`, `board-read-01`, the unit
tests and `gnostic-cli run`. They pass on a 16-core x86 machine under Linux too, from the same source. `optics`, `look` and `outline`
passed there too, drawn by the processor. A run made there and one made on the Mac hold the same numbers to better than 1 part in 10^9 for every
physical quantity; the furthest apart is a measure of error, by 6 parts in 10^7. The last digits differ, probably because the two machines
round sine, exponential and the like differently, so digests of runs are compared on one machine only.
[Report](../bench/machines/REPORT.md).

## Browser

`tools/build-web.sh` makes `web/dist`; serve it with `python3 -m http.server 8787 -d web/dist`. It shows Newton's rings
only.

## Licence

MIT, see `LICENSE`. Every linked crate and outside file is listed in `fixtures/sources/licences.json`.
