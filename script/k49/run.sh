set -euo pipefail
base=7f73dec971bfbb0be7742f8819d113a6368c4b44
test "$(git rev-parse HEAD^)" = "$base"
result="$(mktemp -d)"
trap 'rm -rf "$result"' EXIT
mkdir -p "$result/base" "$result/candidate"
root="$PWD"
export CARGO_TARGET_DIR="$root/target"
mkdir -p "$CARGO_TARGET_DIR"
export CARGO_INCREMENTAL=0
export CARGO_PROFILE_RELEASE_DEBUG=0
export CARGO_PROFILE_RELEASE_LTO=false
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
export LP_NUM_THREADS=2
export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json
if [[ ! -r "$VK_DRIVER_FILES" ]]; then
  export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
fi
test -r "$VK_DRIVER_FILES"
export XDG_RUNTIME_DIR="$result/xdg"
install -d -m 700 "$XDG_RUNTIME_DIR"
unset DISPLAY WAYLAND_DISPLAY
df -h "$CARGO_TARGET_DIR/.."
test "$(df --output=avail -B1 "$root" | tail -1)" -ge 6442450944
rustc -Vv
grep -m1 'model name' /proc/cpuinfo
lscpu -e=CPU,CORE,SOCKET,ONLINE
export K49_RENDER_CPU="$(python3 -c 'import os; print(min(os.sched_getaffinity(0)))')"
dpkg-query -W mesa-vulkan-drivers
git rev-parse HEAD HEAD^
base64 --decode script/k49/candidate.patch.b64 > "$result/candidate.patch"
sha256sum "$result/candidate.patch"

git archive "$base" | tar -xm -C "$result/candidate"
cp "crates/gpui_renderer_wgpu/Cargo.toml" "$result/candidate/crates/gpui_renderer_wgpu/"
mkdir -p "$result/candidate/crates/gpui_renderer_wgpu/examples"
cp "crates/gpui_renderer_wgpu/examples/k49.rs" "$result/candidate/crates/gpui_renderer_wgpu/examples/"
cd "$result/candidate"
git apply --check "$result/candidate.patch"
git apply "$result/candidate.patch"
python3 "$root/script/k49/prepare.py"
cargo tree --locked -p gpui_renderer_wgpu -e normal,build,dev,features --features bench-support > "$result/features"
if grep -F 'feature "test-support"' "$result/features"; then
  exit 1
fi
cargo build --locked --release --jobs 2 -p gpui_renderer_wgpu --features bench-support --example k49
cd "$root"
mkdir -p k49-results
timeout -k 5s 120s "$CARGO_TARGET_DIR/release/examples/k49" | tee k49-results/cpu.txt
python3 script/k49/summarize.py k49-results/cpu.txt | tee k49-results/summary.txt
