#!/bin/sh
# Builds and runs the preCICE arm. Needs .tools/prefix, which build.sh fills. Raw output goes to raw/.
set -eu
cd "$(dirname "$0")"
ROOT=$(cd ../../../.. && pwd); P=$ROOT/.tools/prefix; W=$ROOT/.tools/r01; mkdir -p "$W" raw
c++ -std=c++17 -O2 -I"$P/include" participant.cpp -L"$P/lib" -lprecice -Wl,-rpath,"$P/lib" -o "$W/participant"
one() { # name window least mode feedback
  d="$W/$1"; rm -rf "$d"; mkdir -p "$d"; sed "s/@WINDOW@/$2/; s/@LEAST@/$3/" precice-config.xml.in > "$d/precice-config.xml"
  ( cd "$d"; /usr/bin/time -l "$W/participant" Drive "$4" "$5" 4 > drive.txt 2> drive.err & /usr/bin/time -l "$W/participant" Mass "$4" "$5" 4 > mass.txt 2> mass.err; wait )
  cp "$d/mass.txt" "raw/$1.mass.txt"; cp "$d/drive.txt" "raw/$1.drive.txt"
  { echo "drive:"; grep -E "real|maximum resident" "$d/drive.err"; echo "mass:"; grep -E "real|maximum resident" "$d/mass.err"; } > "raw/$1.cost.txt"
}
for m in current voltage; do
  for w in 0.1 0.05 0.025; do one "$m-$w" $w 1 $m active; done
  one "$m-0.05-extra" 0.05 6 $m active
  one "$m-0.05-frozen" 0.05 1 $m frozen
done
