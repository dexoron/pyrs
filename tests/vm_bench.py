# SPDX-License-Identifier: GPL-3.0-or-later
"""Linux comparison. Pass a Collatz checkout and the baseline binary directory."""
import argparse
import json
import os
from pathlib import Path
import random
from statistics import median
import subprocess
import tempfile
from time import perf_counter_ns

from workloads import workloads

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("checkout", type=Path)
parser.add_argument("baseline", type=Path)
parser.add_argument("--cpu", type=int, default=5)
args = parser.parse_args()
os.sched_setaffinity(0, {args.cpu})
native = Path("target/x86_64-unknown-linux-gnu/max-native")
pgo = Path("target/pgo/use/x86_64-unknown-linux-gnu/max-native")
variants = {
    "fb5b753": (args.baseline, None),
    "adaptive": (native, None),
    "PGO": (pgo, None),
    "jemalloc": (native, "/usr/lib/libjemalloc.so.2"),
    "tcmalloc": (native, "/usr/lib/libtcmalloc_minimal.so.4"),
}
rng = random.Random(42)
samples = {name: {} for name in variants}
order = list(variants)


def command(name, path, *params):
    directory, allocator = variants[name]
    env = os.environ.copy()
    env.pop("LD_PRELOAD", None)
    if allocator:
        if not Path(allocator).is_file():
            raise FileNotFoundError(allocator)
        env["LD_PRELOAD"] = allocator
    return [directory / path, *params], env


with tempfile.TemporaryDirectory() as tmp:
    for label, (source, expected) in workloads.items():
        script = Path(tmp) / (label + ".py")
        script.write_text(source)
        for i in range(10):
            rng.shuffle(order)
            for name in order:
                cmd, env = command(name, "pyrs", script)
                start = perf_counter_ns()
                result = subprocess.check_output(cmd, env=env, timeout=30)
                elapsed = perf_counter_ns() - start
                if result != expected:
                    raise ValueError((name, result))
                if i:
                    samples[name].setdefault(label, []).append(elapsed)

for label in ("func", "func_opt"):
    source = args.checkout / "python" / (label + ".py")
    rng.shuffle(order)
    for name in order:
        cmd, env = command(name, "examples/collatz", source, "10000", "14")
        lines = subprocess.check_output(cmd, env=env, text=True, timeout=60).splitlines()
        if len(lines) != 14 or any(line.partition(" ")[2] != "(6171, 261)" for line in lines):
            raise ValueError((name, lines))
        samples[name][label] = [int(line.partition(" ")[0]) for line in lines[5:]]

for name, data in samples.items():
    print(json.dumps({"name": name, "cpu": args.cpu, "ns": data,
                      "median_ms": {k: median(v) / 1e6 for k, v in data.items()}}))
