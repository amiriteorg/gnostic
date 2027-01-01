<picture><source media="(prefers-color-scheme: dark)" srcset="assets/lockup-reverse.svg"><img src="assets/lockup-accent.svg" width="345" alt="Gnostic"></picture>

# Gnostic, the instrument

Part of [Apostate Research](https://apostate.sh), an independent lab sponsored by [amiriteorg](https://github.com/amiriteorg) · MIT licensed · [The Gnostic atlas](https://gnostic.sh) is the website that belongs to it

One read of a computer memory, from the whole circuit board down to a single memory cell, in one window and without a cut. You scroll into a drilled hole, follow the supply to the chip, stop time nine nanoseconds into the read and look at the charge leaving the cell. Everything on the screen reads the same simulation: supply, board, package, memory and heat are solved together, and repeated for 15 minutes so you can see the chip warm up.

![The board, the chip, the edge connector, a cut through drilled holes, the solder ball under the chip, and a row of memory cells](docs/journey.jpg)

These are not illustrations. Each picture is worked out from the parts' shapes and materials by following light through them, as a camera or a light microscope would see them. Below 0.29 mm light can show nothing finer, so a computed electron microscope takes over (last picture).

## What is real in this

- **The board and the memory are invented.** They were designed for this project, so that every connection is known. The chip says "Not a real part" on its lid.
- **The physics is calculated, not animated.** The solvers are compared with exact answers where there are any, and with ngspice, Xyce and preCICE. The light is compared with Mitsuba and pbrt.
- **Many surfaces are chosen by eye.** Of 60 entries in the surface table 14 are measured, 2 are fitted to measured spectra of real boards, 8 come from data sheets, 4 are calculated and 32 are chosen. The app lists them under "About".
- **The pictures were measured against real boards**, with spectra of 18 boards and photographs by 14 people and three published studies. The [first](bench/E05/look/photographs.md) and [second report](bench/E05/look/photographs-2.md) list what is still off, such as the gaps between edge contacts, which are too light. Nobody has compared the electron pictures with another program.

## Run it

You need Rust; the version is pinned in `rust-toolchain.toml`.

```sh
cargo run --release -p gnostic-cli -- run board-read-01 --out runs/base   # solves the read, once, a few seconds
cargo run --release -p gnostic -- open runs/base --offline                # opens the window
```

Drag to turn, scroll to go in at the pointer, click a part to read its values, space to play, 1 to 9 for the nine stops. The [guide](docs/native.md) has the rest.

It has been run on macOS with Apple Silicon and on Windows with an NVIDIA card. The very first start takes longer, because the graphics driver translates the programs once; the window says what it is waiting for. The calculations also run on Linux without a graphics card.

## How it is put together

- `apps/gnostic` is the window, `apps/gnostic-cli` the command line and all checks.
- `crates/circuit`, `coupler` and `workers` solve the circuits, the heat and their exchange. `crates/world` holds the shapes, `crates/render` follows the light on the graphics card, and `crates/reference` does the same slowly in double precision, to check it.
- `packs/` describes the subjects, `fixtures/` the inputs, with their sources and licences in `fixtures/sources/licences.json`.
- `bench/` holds a report for every claim, with the numbers, the pictures and what is still open.
- `docs/` holds the guide and the three work orders the instrument is built from.

`tools/pass.sh` runs every check and records the result. In the [last full run](bench/pass/20270101T0011Z-6c7202c567fc/TABLE.md) all 622 measured values kept their limits and all 191 unit tests passed.

## License

[MIT](LICENSE), copyright Apostate Research. Cormorant Garamond, Inter and DM Mono in `assets/fonts/` are under the SIL Open Font License, included beside each. The outside programs used for comparison are not part of this repository.

Created in [T3 Code](https://t3.codes).
