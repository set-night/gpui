import os
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

from PIL import Image, ImageChops, ImageGrab


def capture(window, height, output):
    geometry = subprocess.check_output(["xwininfo", "-id", window], text=True)
    left, top = (int(re.search(rf"Absolute upper-left {axis}:\s*(-?\d+)", geometry)[1])
                 for axis in ("X", "Y"))
    area = left, top, left + 600, top + int(height)
    ImageGrab.grab(bbox=area, xdisplay=os.environ["DISPLAY"]).convert("RGB").save(output)


def compare(out):
    images = {(variant, height): Image.open(out / f"k71-{variant}-{height}.png")
              for variant in ("red", "green") for height in (600, 200)}
    delta_default = ImageChops.difference(images["red", 600], images["green", 600])
    delta_short = ImageChops.difference(images["red", 200], images["green", 200])
    print("Opening 600x600 difference bounding box:", delta_default.getbbox())
    print("Resized 600x200 difference bounding box:", delta_short.getbbox())
    center_gutter = (200, 190, 400, 200)
    inside = (20, 20, 580, 180)
    for label, region in (("lower resize strip", center_gutter), ("client interior", inside)):
        for variant in ("red", "green"):
            colors = Counter(images[variant, 200].crop(region).getdata())
            print(f"{label} {variant}: {colors.most_common(6)}")
    for point in ((300, 188), (300, 189), (300, 190), (300, 194), (300, 199), (60, 190),
                  (60, 194), (60, 199)):
        print(point, *(images[variant, 200].getpixel(point) for variant in ("red", "green")))
    assert delta_default.getbbox() is None, "Default window pixels differ"
    assert delta_short.crop(inside).getbbox() is None, "Client interior differs"
    green_content = (0, 128, 0)
    assert Counter(images["red", 200].crop(center_gutter).getdata()) == {green_content: 2000}, (
        "Baseline green content did not fill the center of the lower resize strip"
    )
    assert green_content not in images["green", 200].crop(center_gutter).getdata(), (
        "Patched content still enters the lower resize strip"
    )
    for y in range(190, 200):
        assert images["green", 200].getpixel((300, y)) == images["green", 200].getpixel((60, y)), (
            f"Patched center gutter still differs from the surrounding surface shadow at y={y}"
        )
    assert images["green", 200].getpixel((300, 190)) != images["green", 200].getpixel((300, 199)), (
        "No remaining shadow gradient in patched gutter"
    )


if sys.argv[1] == "capture":
    capture(*sys.argv[2:])
else:
    compare(Path(sys.argv[2]))
