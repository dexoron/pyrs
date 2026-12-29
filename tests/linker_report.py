# SPDX-License-Identifier: GPL-3.0-or-later
"""Run after linkers.py, with the same output directory. Writes Markdown to stdout."""
import json
from pathlib import Path
from random import Random
from statistics import median
import subprocess
import sys
from time import perf_counter_ns

from workloads import workloads

root = Path(sys.argv[1]).resolve()
rows = [json.loads(p.read_text()) for p in root.glob("*.json")]
if len(rows) != 35:
    sys.exit("Expected 35 completed builds")
profiles = ["dev", "fast", "release", "max", "max-native"]


def key(row):
    profile, libc, linker = row["name"].rsplit("-", 2)
    return profiles.index(profile), libc, ["default", "bfd", "lld", "mold"].index(linker)


rows.sort(key=key)
order = rows.copy()
rng = Random(42)
for test, (source, expected) in workloads.items():
    script = root / (test + ".py")
    script.write_text(source)
    for row in rows:
        row[test] = []
    for trial in range(10):
        rng.shuffle(order)
        for row in order:
            cmd = [root / row["name"], script]
            start = perf_counter_ns()
            output = subprocess.check_output(cmd)
            elapsed = (perf_counter_ns() - start) / 1e6
            if output != expected:
                raise ValueError((cmd, output))
            if trial:
                row[test].append(elapsed)
    print(test, "done", file=sys.stderr, flush=True)

(root / "samples.txt").write_text(json.dumps(rows, indent=2))
print("| Профиль | libc | Линкер | С нуля, с | Правка, с | МиБ | fib, мс | sum, мс | parse, мс |")
print("| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |")
for row in rows:
    profile, libc, linker = row["name"].rsplit("-", 2)
    if linker == "default":
        linker = "штатный (LLD)" if libc == "gnu" else "штатный (BFD)"
    numbers = [row["clean"], row["edit"], row["size"] / 2**20]
    numbers.extend(median(row[test]) for test in workloads)
    fields = [profile, libc, linker] + [f"{n:.3f}".replace(".", ",") for n in numbers]
    print("| " + " | ".join(fields) + " |")
