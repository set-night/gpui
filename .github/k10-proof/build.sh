#!/bin/bash
set -euo pipefail
cd "$1/src"
df -B1 --output=avail "$1" | awk 'NR == 2 {exit !($1 >= 6442450944)}'
awk '/MemAvailable/ {exit !($2 >= 6291456)}' /proc/meminfo
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="$1/target" TMPDIR="$1/tmp"
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=0
export CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
export CARGO_PROFILE_RELEASE_OPT_LEVEL=2
cargo tree --offline -p k10_probe -e normal,build,dev,features > "$2/features.log"
if rg 'feature "test-support"' "$2/features.log"; then exit 1; fi
cargo build --offline --release -p k10_probe
