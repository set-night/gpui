from collections import defaultdict
from pathlib import Path
from statistics import median
import sys

samples = defaultdict(list)
for line in Path(sys.argv[1]).read_text().splitlines():
    if line in {"base", "candidate"}:
        variant = line
    elif line.startswith("cpu "):
        _, name, frames, ns = line.split()
        samples[name, variant].append(int(ns) / int(frames) / 1000)

for name in sorted({name for name, _ in samples}):
    base, candidate = (samples[name, variant] for variant in ["base", "candidate"])
    assert len(base) == len(candidate) == 72
    medians = median(base), median(candidate)
    delta = (medians[1] / medians[0] - 1) * 100
    print(f"{name}: median {medians[0]:.3f} -> {medians[1]:.3f} us/frame ({delta:+.2f}%)")
    for variant, values in [("base", base), ("candidate", candidate)]:
        print(f"  {variant} per-process medians: {[round(median(values[i:i+12]), 3) for i in range(0, 72, 12)]}")

    run_base = [median(base[i:i+12]) for i in range(0, 72, 12)]
    run_candidate = [median(candidate[i:i+12]) for i in range(0, 72, 12)]
    paired = [(c / b - 1) * 100 for b, c in zip(run_base, run_candidate)]
    print(f"  paired run median changes (%): {[round(percent, 2) for percent in paired]}")
