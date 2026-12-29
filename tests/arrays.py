# SPDX-License-Identifier: GPL-3.0-or-later
"""Run the same array operations against the portable package and py.rs."""
import os
from pathlib import Path
import subprocess
import sys

sources = [
    "a=pyrs.i64array(4); b=a; b[-1]=42; a[0]=-(2**63); print(len(a), a[0], a[1], a[3], b is a)",
    "a=pyrs.f64array(3); a[1]=7; a[2]=a[1]/2; print(a[0],a[1],a[-1])",
    "print(len(pyrs.i64array(0)))",
    "pyrs.i64array(-1)",
    "a=pyrs.i64array(1); a[0]=2**63",
    "a=pyrs.i64array(1); a[0]=1.25",
    "a=pyrs.f64array(1); print(a[1])",
    "a=pyrs.i64array(1); a[-2]=7",
]


def run(cmd, source):
    env = dict(os.environ, PYTHONPATH=str(Path("python").resolve()))
    result = subprocess.run([*cmd, "-c", "import pyrs\n" + source],
                            capture_output=True, text=True, env=env, timeout=5)
    lines = result.stderr.splitlines()
    return result.returncode, result.stdout, lines[-1].split(":")[0] if lines else ""


for source in sources:
    expected = run([sys.executable], source)
    for engine in ("vm", "adaptive"):
        actual = run([sys.argv[1], "--engine=" + engine], source)
        if actual != expected:
            sys.exit(f"{source} {engine} expected {expected} got {actual}")
print(f"{len(sources)} array cases x 2 engines, 0 failures")
