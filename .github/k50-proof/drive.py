import csv
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

from PIL import Image, ImageChops, ImageGrab

ROOT = Path(sys.argv[1])
BINARY = Path(sys.argv[2]).resolve()
DISPLAY = os.environ["DISPLAY"]
BACKGROUND = (0x16, 0x28, 0x3A)


def number_fields(line):
    fields = dict(re.findall(r"(\w+)=(\w+)", line))
    return {key: int(value) if value.isdecimal() else value for key, value in fields.items()}


def read_frames(path):
    phase = 0
    frames = []
    for line in path.read_text().splitlines():
        if line.startswith("K50 phase="):
            phase = int(line.rsplit("=", 1)[1])
        elif line.startswith("K50 frame "):
            frames.append(dict(phase=phase, serial=len(frames) + 1, **number_fields(line)))
    return frames


def eventually(predicate, process, seconds=25):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        assert process.poll() is None, f"native process exited {process.returncode}"
        result = predicate()
        if result:
            return result
        time.sleep(0.025)
    raise AssertionError(f"timeout waiting for {predicate}")


def geometry():
    result = subprocess.run(["xwininfo", "-name", "K50 GPUI"], capture_output=True, text=True)
    if result.returncode:
        return None
    def value(name):
        return int(re.search(rf"{name}:\s+(-?\d+)", result.stdout)[1])
    x, y = value("Absolute upper-left X"), value("Absolute upper-left Y")
    width, height = value("Width"), value("Height")
    assert (width, height) == (600, 420), result.stdout
    if "IsViewable" not in result.stdout:
        return None
    return x, y, x + width, y + height


def max_error(image, box, color):
    crop = image.crop(box)
    difference = ImageChops.difference(crop, Image.new("RGB", crop.size, color))
    return max(bounds[1] for bounds in difference.getextrema())


def verify_pixels(image, width, height, generation):
    if generation == 0:
        return max_error(image, (0, 24, 600, 420), BACKGROUND), 600 * 396
    peak_error = 0
    tested = 0
    for index in range(262_144 // (width * height * 4)):
        x = 24 + index % 4 * (width + 8)
        y = 32 + index // 4 * (height + 8)
        for right in range(2):
            for bottom in range(2):
                left = x + right * (width // 2)
                top = y + bottom * (height // 2)
                box = (left + 2, top + 2, left + width // 2 - 2, top + height // 2 - 2)
                color = (108 + index * 3, 67 + bottom * 43, 31 + 19 * generation + right * 41)
                peak_error = max(peak_error, max_error(image, box, color))
                tested += (box[2] - box[0]) * (box[3] - box[1])
        peak_error = max(peak_error, max_error(image, (x + width + 1, y + 2, x + width + 6, y + height - 2), BACKGROUND))
        tested += 5 * (height - 4)
    return peak_error, tested


def resident(pid):
    status = Path(f"/proc/{pid}/status").read_text()
    return dict(re.findall(r"^(VmRSS|VmHWM|RssAnon|RssFile|RssShmem):\s+(\d+ kB)$", status, re.M))


def run(format_name, width, height):
    name = f"{format_name}-{width}x{height}"
    case = ROOT / name
    case.mkdir()
    events = case / "checkpoints.log"
    app_log = case / "app.log"
    def record(message):
        with events.open("a") as output:
            print(message, file=output, flush=True)
        print(name, message, flush=True)
    with tempfile.TemporaryDirectory(prefix="k50-control-") as temp, app_log.open("w") as app_output:
        control = Path(temp) / "phase"
        env = os.environ.copy()
        env.pop("K50_RGBA", None)
        if format_name == "RGBA":
            env["K50_RGBA"] = "1"
        process = subprocess.Popen([str(BINARY), str(control), str(width), str(height)], env=env, stdout=app_output, stderr=subprocess.STDOUT)
        try:
            bounds = eventually(geometry, process)

            def command(phase):
                temporary = control.with_suffix(".tmp")
                temporary.write_text(f"{phase}\n")
                temporary.replace(control)

            def snap(phase, generation):
                mark = 0x384950 + 8 * phase
                marker = tuple(mark >> shift & 255 for shift in (16, 8, 0))
                def matching_screen():
                    frame = ImageGrab.grab(bbox=bounds, xdisplay=DISPLAY).convert("RGB")
                    return frame if max_error(frame, (9, 9, 15, 15), marker) <= 1 else None
                frame = eventually(matching_screen, process)
                error, tested = verify_pixels(frame, width, height, generation)
                record(f"pixels phase={phase} generation={generation} checked={tested} max_channel_error={error} memory={resident(process.pid)}")
                if error > 1 or (name in {"BGRA-64x60", "RGBA-64x60"} and phase in {1, 5, 7}):
                    frame.save(case / f"phase-{phase}.png")
                assert error <= 1, (name, phase, error)

            def last(phase, condition):
                def matching_frame():
                    frames = read_frames(app_log)
                    return next((frame for frame in reversed(frames) if frame["phase"] == phase and condition(frame)), None)
                return eventually(matching_frame, process)

            snap(0, 0)
            command(1)
            snap(1, 1)
            first = last(1, lambda f: f["peak"] > 0)
            assert first["format"] == {"BGRA": "Bgra8Unorm", "RGBA": "Rgba8Unorm"}[format_name], first
            assert first["growths"] > 0 and first["image_bytes"] > 0 and first["strip_uploads"] > 0, first
            record(f"initial {first}")

            command(2)
            snap(2, 0)
            eviction = last(2, lambda f: f["image_bytes"] == 0)
            assert eviction["textures"] == 0 and eviction["dropped"] > first["dropped"], eviction
            assert eviction["peak"] == 0 and eviction["after"] == first["after"], eviction
            record(f"evicted {eviction}")

            start_frames = read_frames(app_log)
            start_ns = time.monotonic_ns()
            time.sleep(3.25)
            stop_ns = time.monotonic_ns()
            end_frames = read_frames(app_log)
            assert end_frames == start_frames, end_frames[len(start_frames):]
            snap(2, 0)
            record(f"quiet seconds={(stop_ns - start_ns) / 1e9:.3f} rendered_frames=0 last_serial={end_frames[-1]['serial']} capacity={end_frames[-1]['after']}")

            command(4)
            snap(4, 2)
            warm = last(4, lambda f: f["peak"] > 0)
            assert warm["growths"] == 0 and warm["after"] == first["after"] and warm["image_bytes"] > 0, warm
            record(f"warm_reload {warm}")

            command(5)
            snap(5, 0)
            blank = last(5, lambda f: f["image_bytes"] == 0)
            assert blank["dropped"] > eviction["dropped"] and blank["textures"] == 0, blank
            record(f"second_eviction {blank}")
            command(6)
            snap(6, 0)
            frames = read_frames(app_log)
            quiet_frames = [f for f in frames if warm["serial"] < f["serial"] and f["phase"] in {4, 5, 6}]
            assert len(quiet_frames) >= 64 and all(f["peak"] == 0 for f in quiet_frames), quiet_frames
            last_retained, released = quiet_frames[62:64]
            assert last_retained["low"] == 63 and last_retained["after"] == warm["after"], last_retained
            assert released["before"] == warm["after"] and released["after"] == 0, released
            record(f"empty_63 {last_retained}")
            record(f"empty_64 {released}")

            command(7)
            snap(7, 3)
            cold = last(7, lambda f: f["peak"] > 0)
            assert cold["growths"] == first["growths"] and cold["after"] == first["after"], cold
            assert cold["peak"] == warm["peak"] == first["peak"], (first, warm, cold)
            assert first["len"] == warm["len"] == cold["len"] == 0, (first, warm, cold)
            record(f"cold_reload {cold}")
            command(8)
            assert process.wait(timeout=8) == 0, process.returncode
        finally:
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=4)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()
            frames = read_frames(app_log)
            if frames:
                with (case / "frames.csv").open("w", newline="") as output:
                    writer = csv.DictWriter(output, fieldnames=frames[0])
                    writer.writeheader()
                    writer.writerows(frames)


failures = []
for fmt in ("BGRA", "RGBA"):
    for tile in ((128, 64), (128, 80), (64, 60)):
        try:
            run(fmt, *tile)
        except Exception as error:
            import traceback
            traceback.print_exc()
            failures.append((fmt, tile, repr(error)))
assert not failures, failures
