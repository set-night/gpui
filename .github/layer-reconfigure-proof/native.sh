#!/usr/bin/env bash
set -euo pipefail
logs=$(realpath "$1")
probe=$(realpath "$2")
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$logs"
unset DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET SWAYSOCK GPUI_HEADLESS
export XDG_RUNTIME_DIR
XDG_RUNTIME_DIR=$(mktemp -d)
export WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=1 WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
export WGPU_BACKEND=vulkan LIBGL_ALWAYS_SOFTWARE=1
export VK_DRIVER_FILES
VK_DRIVER_FILES=$(find /usr/share/vulkan/icd.d -name 'lvp*.json' -print -quit)
test -f "$VK_DRIVER_FILES"
cat > "$XDG_RUNTIME_DIR/sway.conf" <<'SWAY'
xwayland disable
output HEADLESS-1 mode 1024x768 scale 1 bg #101418 solid_color
SWAY
sway --version | tee "$logs/sway-version.log"
sway -c "$XDG_RUNTIME_DIR/sway.conf" -d >"$logs/sway.log" 2>&1 &
sway_pid=$!
cleanup() {
    kill "$sway_pid" 2>/dev/null || true
    wait "$sway_pid" 2>/dev/null || true
    rm -rf "$XDG_RUNTIME_DIR"
}
trap cleanup EXIT
for attempt in {1..100}; do
    for socket in "$XDG_RUNTIME_DIR"/sway-ipc.*.sock; do
        if [[ -S "$socket" ]]; then
            export SWAYSOCK="$socket"
            break
        fi
    done
    for socket in "$XDG_RUNTIME_DIR"/wayland-*; do
        if [[ -S "$socket" ]]; then
            export WAYLAND_DISPLAY="${socket##*/}"
            break
        fi
    done
    if [[ -n "${SWAYSOCK:-}" && -n "${WAYLAND_DISPLAY:-}" ]] &&
        swaymsg -r -t get_outputs >"$logs/initial-outputs.json" 2>/dev/null; then
        python3 -u "$here/native.py" "$logs" "$probe" | tee "$logs/results.log"
        exit
    fi
    kill -0 "$sway_pid" || break
    sleep 0.1
done
tail -100 "$logs/sway.log"
exit 1
