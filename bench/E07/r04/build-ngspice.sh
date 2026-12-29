#!/bin/sh
# Run from the workspace root. Everything lands in .tools, which git ignores.
ROOT=$PWD
set -e
cd $ROOT/.tools/src
HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_ANALYTICS=1 HOMEBREW_CACHE=$ROOT/.tools/brew-cache brew fetch -s ngspice
f=$(ls $ROOT/.tools/brew-cache/downloads/*ngspice-47.tar.gz | head -1); shasum -a 256 "$f"
mkdir -p ngspice && tar xzf "$f" -C ngspice --strip-components 1
cd ngspice && ./configure --prefix=$ROOT/.tools/prefix --without-x --disable-debug --disable-openmp --with-readline=no CFLAGS=-O2
make -j6 && make install
cd .. && rm -rf ngspice
$ROOT/.tools/prefix/bin/ngspice --version
