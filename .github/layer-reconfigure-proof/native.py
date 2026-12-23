import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time

from PIL import Image, ImageChops, ImageDraw

LOGS, PROBE = map(Path, sys.argv[1:])
MODES = [(1024, 768), (800, 640), (1280, 900), (1024, 768)]
FILL, BORDER, BACKGROUND = (54, 204, 128), (239, 76, 97), (16, 20, 24)


def command(*args):
    return subprocess.check_output(args, timeout=8, stderr=subprocess.PIPE)


def set_mode(width, height):
    changed = json.loads(command("swaymsg", "-r", "output", "HEADLESS-1", "mode", f"{width}x{height}"))
    assert all(result["success"] for result in changed), changed
    outputs = json.loads(command("swaymsg", "-r", "-t", "get_outputs"))
    output = next(out for out in outputs if out["name"] == "HEADLESS-1")
    assert (output["rect"]["width"], output["rect"]["height"], output["scale"]) == (width, height, 1), output
    return output


def expected_rect(case, width, height):
    return {
        "horizontal": (23, 19, width - 54, 58),
        "vertical": (width - 11 - 48, 61, 48, height - 98),
        "fixed": (width - 17 - 233, height - 13 - 72, 233, 72),
    }[case]


def check_frame(frame, mode, rect):
    x, y, width, height = rect
    expected = Image.new("RGB", mode, BACKGROUND)
    draw = ImageDraw.Draw(expected)
    draw.rectangle((x + 6, y + 6, x + width - 7, y + height - 7), fill=BORDER)
    draw.rectangle((x + 10, y + 10, x + width - 11, y + height - 11), fill=FILL)
    delta = ImageChops.difference(frame, expected)
    return all(high <= 2 for _, high in delta.getextrema())


def check_wire(log, trace, case, size, expect_resize):
    role = re.search(r'get_layer_surface\(new id (zwlr_layer_surface_v1@\d+), (wl_surface@\d+), [^\n]+', log)
    assert role, "no layer surface role"
    assert log.count(".get_layer_surface(") == 1, "layer surface recreated"
    assert not re.search(r"\.get_xdg_surface\(|\.get_toplevel_decoration\(|\.set_window_geometry\(", log), "xdg role or decoration requested"
    role, surface = map(re.escape, role.groups())
    anchor, margin, request = {
        "horizontal": (13, "19, 31, 47, 23", "0, 58"),
        "vertical": (11, "61, 11, 37, 29", "48, 0"),
        "fixed": (10, "27, 17, 13, 43", "233, 72"),
    }[case]
    assert re.search(rf"{role}\.set_anchor\({anchor}\)", log)
    assert re.search(rf"{role}\.set_margin\({margin}\)", log)
    assert re.findall(rf"{role}\.set_size\(([^)]+)\)", log) == [request]
    configures = re.findall(rf"{role}\.configure\((\d+), (\d+), (\d+)\)", trace)
    if not configures and not expect_resize:
        return []
    assert configures, "no configure while output was resized"
    verified = []
    for serial, width, height in configures:
        assert (int(width), int(height)) == size, (serial, width, height, size)
        configured = trace.index(f".configure({serial}, {width}, {height})")
        ack = re.search(rf"{role}\.ack_configure\({serial}\)", trace[configured:])
        if ack:
            verified.append((int(serial), configured + ack.end()))
    assert verified and verified[-1][0] == int(configures[-1][0]), "the latest configure was not acknowledged"
    if expect_resize:
        tail = trace[verified[0][1]:]
        attach = re.search(rf"{surface}\.attach\(wl_buffer@\d+, 0, 0\)", tail)
        assert attach and re.search(rf"{surface}\.commit\(\)", tail[attach.end():]), "no buffer committed after ack"
        if case != "fixed":
            assert re.search(rf"wp_viewport@\d+\.set_destination\({size[0]}, {size[1]}\)", trace), "viewport destination differs"
    return [serial for serial, _ in verified]


def probe_case(case):
    set_mode(*MODES[0])
    wire = LOGS / f"{case}-wayland.log"
    with wire.open("wb") as sink:
        process = subprocess.Popen([PROBE, case], env={**os.environ, "WAYLAND_DEBUG": "client"}, stdout=sink, stderr=sink)
        try:
            offset = 0
            for step, mode in enumerate(MODES):
                if step:
                    set_mode(*mode)
                rect = expected_rect(case, *mode)
                width, height = rect[2:]
                render = f"PANEL 0 0 {width} {height} 0 0 {width} {height} 6 6 {width - 12} {height - 12} {width} {height} 1 Client"
                failure = None
                deadline = time.monotonic() + 12
                while time.monotonic() < deadline:
                    assert process.poll() is None, f"{case} GPUI process exited {process.returncode}"
                    try:
                        shot = command("grim", "-o", "HEADLESS-1", "-")
                        frame = Image.open(io.BytesIO(shot)).convert("RGB")
                        log = wire.read_text(errors="replace")
                        if frame.size != mode or not check_frame(frame, mode, rect):
                            raise AssertionError(f"Sway frame differs from expected {rect} in output {mode}")
                        assert any(line.startswith(render + " {") for line in log.splitlines()), render
                        if step and case != "fixed":
                            assert any(line.startswith(render + " {") for line in log[offset:].splitlines()), "viewport did not re-render at the new size"
                        serials = check_wire(log, log[offset:], case, (width, height), case != "fixed" or step == 0)
                        break
                    except AssertionError as exc:
                        failure = exc
                    time.sleep(0.12)
                else:
                    if "shot" in locals():
                        (LOGS / f"{case}-{step}-failure.png").write_bytes(shot)
                    raise AssertionError(f"{case} step {step}: {failure}")
                offset = len(log)
                if step in (0, 1) or case == "vertical" and step == 2:
                    (LOGS / f"{case}-{step}.png").write_bytes(shot)
                print(f"{case} {mode[0]}x{mode[1]} surface={rect} viewport={width}x{height} inner={width - 12}x{height - 12} decoration=Client serials={serials} frame=match")
        finally:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


if __name__ == "__main__":
    for case in ("horizontal", "vertical", "fixed"):
        probe_case(case)
