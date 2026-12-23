#!/usr/bin/env bash
set -euxo pipefail
evidence=$(realpath -m "$1")
mkdir -p "$evidence"
exec > >(tee "$evidence/commands.log") 2>&1
git status --short
git diff --stat HEAD^ HEAD
git rev-parse HEAD^ HEAD
rustc +1.100.0 -vV
uname -a
df -h .
python3 -B .github/k50-proof/instrument.py
git diff --check
git diff -- crates/gpui_renderer_wgpu > "$evidence/measurement.diff"
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=4
cargo +1.100.0 build --locked --release -p gpui_platform --no-default-features --features x11 --bin k50-proof
sha256sum target/release/k50-proof
runtime=$(mktemp -d)
trap 'rm -rf -- "$runtime"' EXIT
export XDG_RUNTIME_DIR="$runtime" XDG_CACHE_HOME="$runtime/cache" XDG_CONFIG_HOME="$runtime/config"
unset WAYLAND_DISPLAY GPUI_HEADLESS GPUI_DEVICE_ID
export VK_DRIVER_FILES
VK_DRIVER_FILES=$(find /usr/share/vulkan/icd.d -name 'lvp_icd*.json' -print -quit)
test -r "$VK_DRIVER_FILES"
export WGPU_BACKEND=vulkan LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=4 GPUI_X11_SCALE_FACTOR=1
xvfb-run -a -e "$evidence/xvfb.log" -s '-screen 0 1024x768x24 -dpi 96 -nolisten tcp' \
    /usr/bin/python3 -B .github/k50-proof/drive.py "$evidence" target/release/k50-proof
