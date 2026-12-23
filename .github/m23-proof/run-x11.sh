#!/usr/bin/env bash
set -euo pipefail

binary=$1
evidence=$2
variant=$3
trace="$evidence/$variant.x11"
mkdir "$trace"
exec > >(tee "$trace/commands.log") 2>&1
set -x
unset DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET GPUI_HEADLESS DBUS_SESSION_BUS_ADDRESS XAUTHORITY
export XDG_RUNTIME_DIR="$trace/runtime" XDG_CACHE_HOME="$trace/cache"
export XDG_CONFIG_HOME="$trace/config" XDG_DATA_HOME="$trace/data"
mkdir -m 700 "$XDG_RUNTIME_DIR"
export VK_DRIVER_FILES="$(find /usr/share/vulkan/icd.d -name 'lvp_icd*.json' -print -quit)"
export WGPU_BACKEND=vulkan GPUI_X11_SCALE_FACTOR=1 LIBGL_ALWAYS_SOFTWARE=1 MESA_SHADER_CACHE_DISABLE=true
test -r "$VK_DRIVER_FILES"

app=
Xtigervnc -displayfd 3 -geometry 1280x1000 -depth 24 -rfbport -1 -nolisten tcp -ac -noreset -extension GLX \
    3>"$trace/display" >"$trace/server.log" 2>&1 &
server=$!
cleanup() {
    if [[ -n $app ]]; then kill "$app" 2>/dev/null || true; wait "$app" || true; fi
    kill "$server" 2>/dev/null || true
    wait "$server" || true
    rm -rf -- "$trace/"{cache,config,data,runtime}
}
trap cleanup EXIT
for attempt in {1..80}; do
    [[ ! -s "$trace/display" ]] || break
    kill -0 "$server"
    sleep .1
done
test -s "$trace/display"
export DISPLAY=":$(cat "$trace/display")"
xdpyinfo >"$trace/display-info.log"
grep -Fw XTEST "$trace/display-info.log"
xsetroot -solid '#354052'
"$binary" >"$trace/app.log" 2>&1 &
app=$!
window=
for attempt in {1..200}; do
    kill -0 "$app"
    xwininfo -root -tree >"$trace/window-tree.log"
    window=$(awk '/400x500\+/ {print $1; exit}' "$trace/window-tree.log")
    if [[ -n $window ]]; then
        xwininfo -id "$window" >"$trace/window-ready.log"
        if grep -Fq 'Map State: IsViewable' "$trace/window-ready.log"; then
            break
        fi
    fi
    sleep .1
done
test -n "$window"
grep -Fq 'Map State: IsViewable' "$trace/window-ready.log"

capture() {
    local phase=$1 height=$2 left top
    sleep .5
    kill -0 "$app"
    xwininfo -id "$window" >"$trace/$phase.window"
    grep -Fq 'Map State: IsViewable' "$trace/$phase.window"
    awk -v height="$height" '/^  Width:/ { w = $2 }
        /^  Height:/ { h = $2 }
        END { exit !(w == 400 && h == height) }' "$trace/$phase.window"
    left=$(awk '/Absolute upper-left X:/ {print $NF}' "$trace/$phase.window")
    top=$(awk '/Absolute upper-left Y:/ {print $NF}' "$trace/$phase.window")
    timeout -k 2s 8s import -window root -crop "400x${height}+${left}+${top}" \
        +repage "$evidence/$variant-$phase.png"
}

capture initial 500
timeout -k 2s 8s xdotool windowsize --sync "$window" 400 220
capture short 220
timeout -k 2s 8s xdotool windowsize --sync "$window" 400 650
capture tall 650
timeout -k 2s 8s xdotool mousemove --window "$window" 150 200 click --repeat 8 4
capture scrolled 650
