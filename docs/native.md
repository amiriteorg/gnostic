# Gnostic, the native instrument

One read of a memory, solved together with its supply, board, package and heat, and repeated for 15 minutes. You move
through it from the whole board down to one memory cell. Built and tested on macOS with Apple Silicon only.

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
| 1 to 7 | the seven stops |
| B | keep this view |
| Plus and minus | go in or out |
| Escape | close the panel, then deselect |

## Check it

| Command | What it does |
|---|---|
| `tools/pass.sh` | every gate, recorded with the digest of the source |
| `gnostic-cli verify <case> --refine 2 --report DIR` | one case: line, dram, r01, board, board-read-01, optics, look |
| `gnostic trips runs/base --out DIR` | a hundred trips from a pad to one cell and back |
| `gnostic journey runs/base --out DIR [--window]` | the whole journey with presses, drags and the wheel |
| `gnostic measure runs/base` | frame times in a real window |
| `bench/E06/r03/run.sh` | the package's STEP file against the layout and the program's own scene |

Reports with numbers lie in `bench/`. The outside programs they compare with are separate and not part of Gnostic; a
check whose program is missing is reported as not run.

## Browser

`tools/build-web.sh` makes `web/dist`; serve it with `python3 -m http.server 8787 -d web/dist`. It shows Newton's rings
only.

## Licence

MIT, see `LICENSE`. Every linked crate and outside file is listed in `fixtures/sources/licences.json`.
