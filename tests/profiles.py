# SPDX-License-Identifier: GPL-3.0-or-later
"""Run from the workspace root with a local target triple and CPython oracle."""
import os
from pathlib import Path
import shutil
from statistics import median
import subprocess
import sys
import tempfile
from time import perf_counter

target, oracle = sys.argv[1:]
profiles = ["debug", "fast", "release", "max", "max-native"]
workloads = {
    "fib": ("def fib(n):\n if n < 2: return n\n return fib(n-1)+fib(n-2)\nprint(fib(24))", b"46368\n"),
    "sum": ("s=0\nfor i in range(200000): s=s+i\nprint(s)", b"19999900000\n"),
    "parse": ("x=1+2*3\n" * 10000 + "print(x)", b"7\n"),
}
os.environ["RUSTC_WRAPPER"] = ""
for key in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_TARGET_DIR", "CARGO_BUILD_BUILD_DIR"):
    os.environ.pop(key, None)


def measure(command, cwd, expected=None):
    start = perf_counter()
    result = subprocess.run(command, cwd=cwd, check=True, stdout=subprocess.PIPE)
    elapsed = perf_counter() - start
    if expected is not None and result.stdout != expected:
        raise ValueError(result.stdout)
    return elapsed


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    for name in ("Cargo.toml", "Cargo.lock"):
        shutil.copy(name, root)
    for name in ("crates", ".cargo"):
        shutil.copytree(name, root / name)
    binaries = {}
    for profile in profiles:
        args = ["build-native"] if profile == "max-native" else [
            "build", "--profile", "dev" if profile == "debug" else profile
        ]
        cmd = ["cargo", *args, "--locked", "--offline", "--target", target]
        clean = measure(cmd, root)
        binary = root / "target" / target / profile / "pyrs"
        binaries[profile] = binary
        size = binary.stat().st_size
        main = root / "crates/pyrs-cli/src/main.rs"
        original = main.read_text()
        main.write_text(original.replace("Execution engine:", "Interpreter engine:"))
        rebuild = measure(cmd, root)
        print(profile, "clean", round(clean, 3), "edit", round(rebuild, 3), "bytes", size, flush=True)
        main.write_text(original)
        measure(cmd, root)
        subprocess.run([oracle, "tests/differential.py", binary], check=True)

    for name, (source, expected) in workloads.items():
        script = root / f"{name}.py"
        script.write_text(source)
        samples = {p: [] for p in profiles}
        for i in range(10):
            for p in profiles[i % len(profiles):] + profiles[:i % len(profiles)]:
                ms = measure([binaries[p], script], root, expected) * 1000
                if i:
                    samples[p].append(ms)
        for p, values in samples.items():
            print(name, p, "median ms", round(median(values), 3), "samples", [round(v, 3) for v in values], flush=True)
