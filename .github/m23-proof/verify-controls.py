import re
import sys
from pathlib import Path

from PIL import Image

evidence = Path(sys.argv[1])
variant = sys.argv[2]
result = int(sys.argv[3])
log = (evidence / f"{variant}.pixels.log").read_text()
gaps = {}
for phase, height in (("initial", 500), ("short", 220), ("tall", 650), ("scrolled", 650)):
    with Image.open(evidence / f"{variant}-{phase}.png") as image:
        assert image.size == (400, height), (phase, image.size)
    match = re.search(rf"^{phase}: track \d+\.\.(\d+), thumb (?:\d+\.\.(\d+)|absent)$", log, re.M)
    assert match, f"Missing pixel measurement for {phase}"
    track_end, thumb_end = match.groups()
    gaps[phase] = None if thumb_end is None else int(track_end) - int(thumb_end)

print(f"{variant}: track-to-thumb bottom gaps in pixels: {gaps}")
wheel_gap = gaps["scrolled"]
assert wheel_gap is not None and wheel_gap >= 5, "Wheel must move the thumb away from the bottom"
if variant == "red":
    assert result == 1 and "AssertionError: Thumb should stay at the bottom after opening and resize" in log
    assert any(gaps[phase] is None or gaps[phase] > 2 for phase in ("short", "tall"))
    assert gaps["tall"] != wheel_gap, "Wheel must move the thumb from its pre-wheel position"
else:
    assert result == 0
    assert all(gaps[phase] is not None and gaps[phase] <= 2 for phase in ("initial", "short", "tall"))
