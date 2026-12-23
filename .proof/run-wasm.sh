#!/usr/bin/env bash
set -euo pipefail
set -x
proof=$(cd "$(dirname "$0")" && pwd)
repo=$(git -C "$proof" rev-parse --show-toplevel)
base=7f73dec971bfbb0be7742f8819d113a6368c4b44
test "$(git -C "$repo" rev-parse HEAD^)" = "$base"
(cd "$proof" && sha256sum --check SHA256SUMS)

scratch=$(mktemp -d "${RUNNER_TEMP:-/tmp}/gpui-web.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
export CARGO_TARGET_DIR="$scratch/target"
export TMPDIR="$scratch/tmp"
export CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_TERM_COLOR=never
mkdir "$TMPDIR" "$CARGO_TARGET_DIR"
exec 9>/tmp/telegram-new-wave-build.lock
flock -w 20 -E 75 9

check_budget() {
    local disk ram
    disk=$(df -PB1 "$CARGO_TARGET_DIR" | awk 'NR == 2 {print $4}')
    ram=$(awk '/^MemAvailable:/{print $2}' /proc/meminfo)
    printf 'BUILD_BUDGET disk_bytes=%s mem_kib=%s target=%s\n' "$disk" "$ram" "$CARGO_TARGET_DIR"
    if [[ "$disk" -lt 6442450944 || "$ram" -lt 6291456 ]]; then exit 76; fi
}

run_case() (
    kind=$1
    variant=$2
    target="$scratch/source"
    site="$scratch/site"
    rm -rf -- "$target" "$site"
    mkdir "$target" "$site"
    git -C "$repo" archive "$base" | tar -x -C "$target"
    cd "$target"
    case "$kind:$variant" in
        B3:red)
            git apply --include='*/test_canvas_surface.js' "$proof/b3.patch" ;;
        B3:green)
            git apply --whitespace=error "$proof/b3.patch" ;;
        K30:red)
            git apply --whitespace=error "$proof/k30-red.patch" ;;
        K30:green)
            git apply --whitespace=error "$proof/k30.patch" ;;
    esac
    case "$kind" in
        B3) module=hello-world ;;
        K30) module=input ;;
    esac
    gallery=crates/gpui_platform_web/examples/hello_web
    if [[ "$variant" == green ]]; then
        ./script/release-notes check
    else
        for source in window.rs platform.rs; do
            git -C "$repo" show "$base:crates/gpui_platform_web/src/$source" |
                cmp - "crates/gpui_platform_web/src/$source"
        done
    fi
    check_budget
    ./script/sync-lockfile "$gallery"
    find crates/gpui_platform_web/src -type f -exec touch {} +
    if [[ -f crates/gpui_platform_web/build.rs ]]; then
        touch crates/gpui_platform_web/build.rs
    fi
    cd "$gallery"
    cargo build --locked -j2 --target wasm32-unknown-unknown --bin "$module" \
        --message-format=json-render-diagnostics > "$scratch/cargo-artifacts.json"
    jq -sc --arg bin "$module" '
        map(select(.reason == "compiler-artifact" and
            (.target.name == "gpui_platform_web" or .target.name == $bin)) |
            {name: .target.name, fresh, executable}) |
        if length == 2 and all(.fresh == false) then .
        else error("Required Web crate or example was not rebuilt: " + tostring) end
    ' "$scratch/cargo-artifacts.json"
    wasm-bindgen --target web --out-dir "$site" "$CARGO_TARGET_DIR/wasm32-unknown-unknown/debug/$module.wasm"
    sha256sum "$site/$module.js" "$site/${module}_bg.wasm"
    cp index.html gallery.js "$site"
    local status=0
    timeout -k 5s 90s node "$proof/browser.cjs" "$kind" "$variant" "$site" > "$scratch/browser.log" 2>&1 || status=$?
    cat "$scratch/browser.log"
    case "$kind:$variant" in
        B3:red)
            [[ $status == 1 ]] &&
                grep -Fq 'AssertionError [ERR_ASSERTION]: B3_ZERO_SIZE_ACQUIRED_TEXTURE' "$scratch/browser.log" &&
                grep -Fq 'B3_SWAPCHAIN {"hidden":[{"canvas":[0,0]' "$scratch/browser.log" ;;
        K30:red)
            [[ $status == 1 ]] &&
                grep -Fq 'AssertionError [ERR_ASSERTION]: K30_HOST_CURSOR_CHANGED' "$scratch/browser.log" &&
                grep -Fq 'K30_CURSORS {"hovered":["crosshair","text"],"typing":["crosshair","none"],"moved":["crosshair","text"],"input":"Hello"}' "$scratch/browser.log" ;;
        *) [[ $status == 0 ]] ;;
    esac
)

check_budget
failed=0
read -ra cases <<< "${GPUI_PROOF_CASES:-B3 K30}"
for kind in "${cases[@]}"; do
    for variant in red green; do
        status=0
        (set -e; run_case "$kind" "$variant") &
        wait "$!" || status=$?
        printf 'CASE_RESULT %s %s exit=%s\n' "$kind" "$variant" "$status"
        if [[ $status != 0 ]]; then failed=1; fi
    done
done
exit "$failed"
