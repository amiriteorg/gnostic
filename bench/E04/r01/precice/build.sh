#!/bin/sh
# Run from the workspace root. Everything lands in .tools, which git ignores.
ROOT=$PWD
set -e
cd $ROOT/.tools/src
rm -rf precice-build eigen-build
cmake -S eigen -B eigen-build -DCMAKE_INSTALL_PREFIX=$ROOT/.tools/prefix -DBUILD_TESTING=OFF -DEIGEN_BUILD_DOC=OFF -DCMAKE_POLICY_VERSION_MINIMUM=3.5
cmake --install eigen-build; rm -rf eigen-build
cmake -S precice -B precice-build -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=$ROOT/.tools/prefix  -DPRECICE_FEATURE_MPI_COMMUNICATION=OFF -DPRECICE_FEATURE_PETSC_MAPPING=OFF -DPRECICE_FEATURE_PYTHON_ACTIONS=OFF -DPRECICE_FEATURE_GINKGO_MAPPING=OFF  -DBUILD_TESTING=OFF -DPRECICE_BUILD_TOOLS=ON "-DCMAKE_PREFIX_PATH=$ROOT/.tools/prefix;/opt/homebrew"
cmake --build precice-build -j 6
cmake --install precice-build
rm -rf precice-build
