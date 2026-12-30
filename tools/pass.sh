#!/bin/sh
# Every gate of E01 to E09 on the source as it stands, in one recorded pass of about twenty minutes.
# Run from the workspace root: tools/pass.sh. Needs the outside tools in .tools; what is missing is recorded as not run.
# BEFORE, if set, is a command run before each step, for example to wait for disk space.
set -u
export PATH="$HOME/.cargo/bin:$PATH" CARGO_INCREMENTAL=0
JOBS=${JOBS:-6}; PY=.tools/venv/bin/python; CLI=./target/release/gnostic-cli
cargo build --release --locked -j "$JOBS" -p gnostic-cli -p gnostic || exit 1
SOURCE=$($CLI source) || exit 1
OUT=${1:-bench/pass/$(date -u +%Y%m%dT%H%MZ)-$(echo "$SOURCE" | cut -c1-12)}
mkdir -p "$OUT/log" "$OUT/gates"
echo "$SOURCE" > "$OUT/source.txt"; date -u +%Y-%m-%dT%H:%M:%SZ > "$OUT/started.txt"
: > "$OUT/steps.tsv"
step() { # ticket name command...
  t=$1; n=$2; shift 2
  [ -z "${BEFORE:-}" ] || $BEFORE || exit 1
  from=$(date +%s)
  "$@" > "$OUT/log/$n.txt" 2>&1; code=$?
  printf '%s\t%s\t%s\t%s\t%s\n' "$t" "$n" "$code" "$(($(date +%s)-from))" "$*" >> "$OUT/steps.tsv"
  echo "$t $n: exit $code, $(($(date +%s)-from)) s"
}
gates() { step "$1" "$2" $CLI verify "$2" --refine "$3" --report "$OUT/gates" ${4:-}; }

step E01 audit $CLI audit fixtures/browser --expect-stops 52
step E02 format cargo fmt --all --check
step E02 lint cargo clippy --workspace --all-targets --locked -j "$JOBS" -- -D warnings
step E02 lint-slow-start cargo clippy -p gnostic --all-targets --features slow-start --locked -j "$JOBS" -- -D warnings
step E02 lint-web cargo clippy -p gnostic --lib --target wasm32-unknown-unknown --locked -j "$JOBS" -- -D warnings

# From here on whatever does not depend on something else runs at the same time, one group beside the next. Nothing
# here measures time: frame times are taken apart from this, on a quiet machine, with `gnostic measure`.
RUNS=target/pass-runs; rm -rf $RUNS
( step E02 tests cargo test --workspace --locked --offline --no-fail-fast -j "$JOBS" ) &
(
  gates E04 r01 1 --require-ledgers
  if [ -x .tools/prefix/bin/ngspice ]; then step E07 r04 bench/E07/r04/run.sh; fi
  if [ -d .tools/prefix/include/precice ]; then
    step E04 precice bench/E04/r01/precice/run.sh
    cp "$OUT/gates/r01.json" "$OUT/gates/r01-rows.json" bench/E04/r01/gates/
    step E04 r01-table sh -c "cd bench/E04/r01 && python3 table.py"
  fi
  gates E07 line 2
  gates E07 dram 2
  step E03 copper $PY tools/same.py bench/E03/copper/found.json -- $PY bench/E03/copper/check.py fixtures/board-read-01/board.kicad_pcb
  step E03 section $PY tools/same.py bench/E03/line/found.txt -- $PY bench/E03/line/section.py
  for b in board board-slot; do
    step E03 "signals-$b" $PY tools/same.py bench/E03/signals/found.json -- $PY bench/E03/signals/check.py fixtures/board-read-01/$b.kicad_pcb
  done
  step E03 bit $PY tools/same.py bench/E03/bit/found.txt -- $PY bench/E03/bit/send.py fixtures/board-read-01/board.kicad_pcb
  if [ -x .tools/prefix/bin/ngspice ]; then step E08 pad $PY bench/E08/pad/check.py $RUNS/pad; fi
  # These two need much memory, so one waits for the other.
  gates E03 board 2
  gates E08 board-read-01 2 --require-ledgers
) &
(
  step E08 run $CLI run board-read-01 --out $RUNS/base
  step E08 branch $CLI branch $RUNS/base --set heat.h_W_m2K=25 --out $RUNS/cooled
  step E08 compare $CLI compare $RUNS/base $RUNS/cooled --align physical-time
  step E08 field $PY bench/E08/heat/field.py $RUNS/base "$OUT/field.json" &
  step E05 motion ./target/release/gnostic motion $RUNS/base --out $RUNS/motion --size 1920x1080 &
  step E05 motion-1440x900 ./target/release/gnostic motion $RUNS/base --out $RUNS/motion-1440x900 --size 1440x900 &
  step E06 trips ./target/release/gnostic trips $RUNS/base --out "$OUT/gates" &
  step E09 journey ./target/release/gnostic journey $RUNS/base --out $RUNS/journey &
  wait
  cp $RUNS/motion/motion.json $RUNS/motion/motion-rows.json "$OUT/gates/"
  cp $RUNS/motion-1440x900/motion.json "$OUT/gates/motion-1440x900.json"
  cp $RUNS/motion-1440x900/motion-rows.json "$OUT/gates/motion-1440x900-rows.json"
  cp $RUNS/journey/journey.json $RUNS/journey/journey-rows.json "$OUT/gates/"
) &
(
  gates E05 optics 1
  step E05 die $PY bench/E05/look/die.py check
  step E06 registration bench/E06/r03/run.sh "$OUT/r03"
) &
( gates E05 look 1 ) &
( gates E05 outline 1 ) &
( step E03 supply $PY tools/same.py bench/E03/supply/found.txt -- $PY bench/E03/supply/run.py fixtures/board-read-01/board.kicad_pcb ) &
wait
rm -rf $RUNS
[ "$($CLI source)" = "$SOURCE" ] || { echo "the source changed during the pass" | tee "$OUT/INVALID.txt"; exit 1; }
date -u +%Y-%m-%dT%H:%M:%SZ > "$OUT/ended.txt"
$PY tools/pass-table.py "$OUT"
