# SPDX-License-Identifier: GPL-3.0-or-later
"""Deterministic differential coverage of guarded arithmetic after warm-up."""
from itertools import product
from pathlib import Path
import random
import subprocess
import sys
import tomllib

version = tomllib.loads(Path("upstream.toml").read_text())["cpython"]["version"]
if sys.implementation.name != "cpython" or sys.version.split()[0] != version:
    sys.exit(f"Requires CPython {version}")

rng = random.Random(42)
ops = ["+", "-", "*", "//", "%", "&", ">>"]
program = []
for i, (op1, op2) in enumerate(product(ops, repeat=2)):
    a = rng.choice([-7, -1, 0, 5, 2**63 - 1, -(2**63), 2**80])
    b = rng.choice([1, 2, 3, 5])
    # Positive denominators keep the test running through all generated cases.
    left = f"(a {op1} b) {op2} 2"
    right = f"a {op1} (b {op2} 2)"
    if op1 in ("//", "%", ">>"):
        right = f"a {op1} (b + 2)"
    program.append(f"""def f{i}(a, b):
    n = 48
    while n:
        x = {left}
        y = {right}
        z = (x + b if n & 1 else y) >> 1
        n = n - 1
    return x, y, z
print(f{i}({a}, {b}))
""")
source = "".join(program)
expected = subprocess.check_output([sys.executable, "-"], text=True, input=source, timeout=15)
engines = ["vm", "adaptive"]
if "--engine=cranelift" in subprocess.check_output([sys.argv[1], "--help"], text=True):
    engines.append("cranelift")
for engine in engines:
    actual = subprocess.check_output([sys.argv[1], f"--engine={engine}", "-"],
                                     text=True, input=source, timeout=15)
    if actual != expected:
        for i, (want, got) in enumerate(zip(expected.splitlines(), actual.splitlines())):
            if want != got:
                sys.exit(f"{engine}: {program[i]} expected {want}, got {got}")
        sys.exit(f"{engine}: output length mismatch")
print(f"{len(program)} generated loops x {len(engines)} engines, 0 failures")
