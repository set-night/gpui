import sys
from pathlib import Path

from PIL import Image

directory = Path(__file__).parent
variant = sys.argv[1]

def measure(name):
    image = Image.open(directory / f"{variant}-{name}.png").convert("RGB")
    x = image.width - 23
    track = []
    thumb = []
    for y in range(image.height):
        pixel = image.getpixel((x, y))
        if pixel == (136, 136, 136):
            thumb.append(y)
        if pixel in ((224, 224, 224), (136, 136, 136)):
            track.append(y)
    assert track, f"{name}: no track detected"
    print(f"{name}: track {min(track)}..{max(track)}, thumb "
          f"{f'{min(thumb)}..{max(thumb)}' if thumb else 'absent'}")
    return max(track), max(thumb) if thumb else None

def at_bottom(bounds):
    track_end, thumb_end = bounds
    return thumb_end is not None and track_end - thumb_end <= 2

opening = measure("initial")
short = measure("short")
tall = measure("tall")
scrolled = measure("scrolled")
assert at_bottom(opening) and at_bottom(short) and at_bottom(tall), "Thumb should stay at the bottom after opening and resize"
assert scrolled[1] is not None and scrolled[0] - scrolled[1] >= 5, "Wheel scroll should move the thumb away from the bottom"
