#!/bin/sh
# Draws the curves of R04 with Xyce again: XYCE=/path/to/Xyce bench/E07/r04/xyce/run.sh [OUTDIR]
# With an OUTDIR and CCELL=30f it draws them for a cell of the wrong size, which compare.py has to notice.
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=${1:-$HERE}
mkdir -p "$OUT" && cd "$OUT"
[ "$OUT" -ef "$HERE" ] || cp "$HERE"/*.cir "$HERE"/*.inc .
[ -z "$CCELL" ] || sed -i "s/CCELL=25f/CCELL=$CCELL/" column.inc
for n in lines bit-one bit-zero; do "${XYCE:-Xyce}" -l $n.log $n.cir & done
wait
rm -f *.log
SUM=$(command -v sha256sum || echo "shasum -a 256")
$SUM *.csv *.cir *.inc > SHA256SUMS
