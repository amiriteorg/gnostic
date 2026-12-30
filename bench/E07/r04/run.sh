#!/bin/sh
# Repeat R04: three solvers at the same time, then the comparison, also with the stored curves of a fourth, Xyce.
# Run from the workspace root.
set -e
B=bench/E07/r04
TOOLS=${TOOLS:-$PWD/.tools}
CLI=${CLI:-./target/release/gnostic-cli}
rm -rf $B/raw && mkdir -p $B/raw/gnostic $B/raw/ngspice $B/raw/equations
for n in line-matched line-open line-short bit-one bit-zero lost-below; do
  $CLI curves $n --out $B/raw/gnostic/$n.csv &
done
$TOOLS/venv/bin/python -W ignore $B/equations.py $B/raw/equations &
for c in $B/netlists/*.cir; do
  n=$(basename $c .cir)
  sed "s#OUT#$PWD/$B/raw/ngspice/$n.txt#" $c | $TOOLS/prefix/bin/ngspice -b > $B/raw/ngspice/$n.log 2>&1 &
done
wait
$TOOLS/venv/bin/python $B/compare.py $B/raw | tee $B/raw/compare.txt
