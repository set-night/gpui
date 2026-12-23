#!/usr/bin/env bash
set -Eeuo pipefail
root=$1
evidence=$2
base=7f73dec971bfbb0be7742f8819d113a6368c4b44
proof="$root/.github/e7-proof"
stage="$RUNNER_TEMP/e7-stage"
export CARGO_TARGET_DIR="$RUNNER_TEMP/e7-target"
mkdir -p "$evidence" "$CARGO_TARGET_DIR"
exec > >(tee "$evidence/run.log") 2>&1
test "$(git -C "$root" rev-parse HEAD^)" = "$base"
test "$(git ls-remote https://github.com/TelegramMessenger/gpui.git refs/heads/telegram | cut -f1)" = "$base"
printf '%s  %s\n' 79ebf54e43e5bf6622d9bb6a9939a2a53f862b94b6ae90389fe497a52570a6a0 "$proof/e7.patch" | sha256sum -c -
git -C "$root" log -2 --format='%H %T %s'
rustc --version
cargo --version
uname -a
df -h "$RUNNER_TEMP"

export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$RUNNER_TEMP/e7-no-system-bus"
unset DBUS_SESSION_BUS_ADDRESS DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET XAUTHORITY GPUI_HEADLESS
export XDG_RUNTIME_DIR="$RUNNER_TEMP/e7-runtime"
install -d -m 700 "$XDG_RUNTIME_DIR"
export E7_FIXTURE="$RUNNER_TEMP/e7-nonexistent/fictional.txt"

stage_base() {
    mkdir "$stage"
    git -C "$root" archive "$base" | tar -xm -C "$stage"
}

install_probe() {
    mkdir -p crates/gpui_platform_linux/examples
    cp "$proof/requester.rs" crates/gpui_platform_linux/examples/e7_requester.rs
}

run_probe() {
    local expected=$1
    cargo build --locked -j 2 -p gpui_platform_linux --example e7_requester || return
    local args=(dbus-run-session --config-file="$proof/session.conf" -- /usr/bin/python3
        "$proof/portal.py" "$expected" "$CARGO_TARGET_DIR/debug/examples/e7_requester")
    local headless_status=0 x11_status=0
    E7_MODE=headless "${args[@]}" | tee "$evidence/$expected-headless.log" || headless_status=$?
    E7_MODE=x11 xvfb-run -a --server-args='-screen 0 1024x768x24 -nolisten tcp' "${args[@]}" \
        | tee "$evidence/$expected-x11.log" || x11_status=$?
    test "$headless_status" -eq 0 && test "$x11_status" -eq 0
}

stage_base
cd "$stage"
git hash-object crates/gpui_platform_linux/src/linux/platform.rs
install_probe
red_status=0
run_probe red || red_status=$?
cd "$root"
rm -r -- "$stage"
stage_base
cd "$stage"
git apply --check "$proof/e7.patch"
git apply --whitespace=error "$proof/e7.patch"
git hash-object crates/gpui_platform_linux/src/linux/platform.rs
git hash-object release_notes/fixed/linux-cancel-pending-file-picker.md
linux_status=0
dbus-run-session --config-file="$proof/session.conf" -- \
    cargo test --locked -j 2 -p gpui_platform_linux | tee "$evidence/linux-tests.log" || linux_status=$?
install_probe
green_status=0
run_probe green || green_status=$?
printf "proof status red=%s linux=%s green=%s\n" "$red_status" "$linux_status" "$green_status"
test "$red_status" -eq 0 && test "$linux_status" -eq 0 && test "$green_status" -eq 0
