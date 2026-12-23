from collections import defaultdict
from pathlib import Path
from random import Random
from statistics import median
import sys

samples = defaultdict(dict)
for line in Path(sys.argv[1]).read_text().splitlines():
    if line.startswith("paired "):
        _, name, trial, reuse, frames, ns = line.split()
        samples[name][int(trial), reuse == "true"] = int(ns) / int(frames) / 1000

rng = Random(0)
for name, values in sorted(samples.items()):
    assert len(values) == 128
    base = [values[trial, False] for trial in range(64)]
    candidate = [values[trial, True] for trial in range(64)]
    paired = [(c / b - 1) * 100 for b, c in zip(base, candidate)]
    bootstrapped = sorted(median(rng.choices(paired, k=64)) for _ in range(5000))
    print(f"{name}: median {median(base):.3f} -> {median(candidate):.3f} us/frame")
    print(f"  paired median {median(paired):+.2f}%, bootstrap 95% [{bootstrapped[125]:+.2f}%, {bootstrapped[4875]:+.2f}%]")
    print(f"  paired median in each 16-pair block: {[round(median(paired[i:i+16]), 2) for i in range(0,64,16)]}")
    print(f"  faster in {sum(delta < 0 for delta in paired)}/{len(paired)} pairs")
