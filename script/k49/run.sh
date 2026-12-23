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

for variant in base candidate; do
  git archive "$base" | tar -xm -C "$result/$variant"
  cp "$root/crates/gpui_renderer_wgpu/Cargo.toml" "$result/$variant/crates/gpui_renderer_wgpu/"
  mkdir -p "$result/$variant/crates/gpui_renderer_wgpu/examples"
  cp "$root/crates/gpui_renderer_wgpu/examples/k49.rs" "$result/$variant/crates/gpui_renderer_wgpu/examples/"
  cd "$result/$variant"
  if [[ "$variant" == candidate ]]; then
    git apply --check "$result/candidate.patch"
    git apply "$result/candidate.patch"
  fi
  python3 "$root/script/k49/prepare.py"
  cargo tree --locked -p gpui_renderer_wgpu -e normal,build,dev,features --features bench-support > "$result/features"
  if grep -F 'feature "test-support"' "$result/features"; then
    exit 1
  fi
  cargo build --locked --release --jobs 2 -p gpui_renderer_wgpu --features bench-support --example k49
  cp "$CARGO_TARGET_DIR/release/examples/k49" "$result/$variant-timing"
  cargo build --locked --release --jobs 2 -p gpui_renderer_wgpu --features k49-count --example k49
  cp "$CARGO_TARGET_DIR/release/examples/k49" "$result/$variant-counts"
  cd "$root"
done

mkdir -p "$root/k49-results"
candidates=$(sha256sum "$result/"{base,candidate}-{timing,counts})
printf '%s\n' "$candidates"
for variant in base candidate; do
  timeout -k 5s 75s "$result/$variant-counts" "$root/k49-results/$variant" | tee "$root/k49-results/$variant-counts.txt"
done
diff -qr "$root/k49-results/base" "$root/k49-results/candidate"
(cd "$root/k49-results/base" && sha256sum -- *.bgra) | tee "$root/k49-results/bgra.sha256"
grep -qx 'warm_writes 256 256' "$root/k49-results/base-counts.txt"
grep -qx 'warm_writes 256 0' "$root/k49-results/candidate-counts.txt"
grep -qx 'first_write_fresh_renderer 1' "$root/k49-results/candidate-counts.txt"

for variant in base candidate candidate base base candidate candidate base base candidate candidate base; do
  echo "$variant"
  timeout -k 5s 75s "$result/$variant-timing"
done | tee "$root/k49-results/cpu.txt"
python3 "$root/script/k49/summarize.py" "$root/k49-results/cpu.txt" | tee "$root/k49-results/summary.txt"
