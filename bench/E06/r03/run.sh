#!/bin/sh
# R03 from the workspace root: the STEP file made again must equal the one kept, then the registration in a new process.
set -eu
OUT=${1:-bench/E06/r03}; PY=.tools/venv/bin/python
mkdir -p "$OUT" target
$PY tools/make-step.py target/memory-16.step > /dev/null
cmp target/memory-16.step fixtures/board-read-01/memory-16.step
rm target/memory-16.step
./target/release/gnostic-cli landmarks --out "$OUT/landmarks.json"
$PY bench/E06/r03/register.py "$OUT"
