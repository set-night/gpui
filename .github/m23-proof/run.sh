#!/usr/bin/env bash
set -euo pipefail

harness=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
repo=$(realpath "$1")
evidence=$(realpath -m "$2")
base=7f73dec971bfbb0be7742f8819d113a6368c4b44
mkdir -p "$evidence"
scratch=$(mktemp -d "${RUNNER_TEMP:-/tmp}/m23.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
export CARGO_TARGET_DIR="$scratch/target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_TERM_COLOR=never
export LP_NUM_THREADS=2 RAYON_NUM_THREADS=1

{
    uname -a
    git -C "$repo" log -2 --format='%H %T %s'
    (cd "$harness" && sha256sum -c SHA256SUMS && sha256sum fix.patch check.py)
    rustc +1.100.0 -Vv
    cargo +1.100.0 -V
    df -h "$scratch"
    free -m
    dpkg-query -W tigervnc-standalone-server xdotool x11-utils imagemagick mesa-vulkan-drivers python3-pil
} | tee "$evidence/environment.log"

mkdir "$scratch/source"
git -C "$repo" archive "$base" | tar -xm -C "$scratch/source"
cd "$scratch/source"
git apply --check --whitespace=error "$harness/fix.patch"
test "$(git apply --numstat "$harness/fix.patch" | cut -f3)" = crates/gpui/examples/list_example.rs
sha256sum Cargo.lock Cargo.toml crates/gpui/examples/{list_example.rs,example_support/fonts.rs} | tee "$evidence/red.sources"
cp "$harness/check.py" "$evidence/"

compile() {
    variant=$1
    log="$evidence/$variant.cargo.log"
    printf '%s\n' 'cargo +1.100.0 build --locked -j 2 -vv -p gpui --example list_example --message-format=json-render-diagnostics' | tee -a "$evidence/commands.log"
    if ! cargo +1.100.0 build --locked -j 2 -vv -p gpui --example list_example \
        --message-format=json-render-diagnostics >"$evidence/$variant.cargo.jsonl" 2>"$log"; then
        tail -100 "$log"
        exit 1
    fi
    awk '/Running .* --crate-name list_example / { print; found = 1 }
         END { exit !found }' "$log" | tee "$evidence/$variant.rustc.log"
    find "$CARGO_TARGET_DIR" -type f \( -name '*.rlib' -o -name '*.so' -o -name '*.a' \) -print0 |
        sort -z | xargs -0 -r sha256sum >"$evidence/$variant.deps"
    test -s "$evidence/$variant.deps"
    executable=$(/usr/bin/python3 -B - "$evidence/$variant.cargo.jsonl" <<'PYTHON'
import json
import sys
from pathlib import Path

with Path(sys.argv[1]).open() as log:
    records = [json.loads(line) for line in log if line.startswith('{"reason":')]
(binary,) = [
    row["executable"]
    for row in records
    if row["reason"] == "compiler-artifact"
    and row["target"]["name"] == "list_example"
    and row["target"]["kind"] == ["example"]
]
print(binary)
PYTHON
    )
    test -x "$executable"
    printf '%s\n' "$executable" | tee "$evidence/$variant.executable"
    cp "$executable" "$scratch/$variant-list_example"
    sha256sum "$scratch/$variant-list_example" | tee "$evidence/$variant.binary"
}

compile red
grep -m1 'Running .* --crate-name gpui ' "$evidence/red.cargo.log" >"$evidence/red.gpui-rustc.log"
sleep 1
git apply --whitespace=error "$harness/fix.patch"
git apply --reverse --check --whitespace=error "$harness/fix.patch"
sha256sum Cargo.lock Cargo.toml crates/gpui/examples/{list_example.rs,example_support/fonts.rs} | tee "$evidence/green.sources"
compile green
cmp "$evidence/red.deps" "$evidence/green.deps"
if cmp -s "$scratch/red-list_example" "$scratch/green-list_example"; then
    printf '%s\n' 'Identical example binaries' >&2
    exit 1
fi

failed=0
for variant in red green; do
    if ! bash "$harness/run-x11.sh" "$scratch/$variant-list_example" "$evidence" "$variant"; then
        printf '%s X11 harness failed\n' "$variant" | tee -a "$evidence/results.log"
        failed=1
        continue
    fi
    result=0
    /usr/bin/python3 -B "$evidence/check.py" "$variant" >"$evidence/$variant.pixels.log" 2>&1 || result=$?
    cat "$evidence/$variant.pixels.log"
    printf '%s pixel check exit %s\n' "$variant" "$result" | tee -a "$evidence/results.log"
    /usr/bin/python3 -B "$harness/verify-controls.py" "$evidence" "$variant" "$result" | tee -a "$evidence/results.log" || failed=1
done

(cd "$evidence" && find . -maxdepth 1 -name '*.png' -printf '%f\0' | sort -z | xargs -0 -r sha256sum > PNG-SHA256SUMS)
exit "$failed"
