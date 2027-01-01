# SPDX-License-Identifier: GPL-3.0-or-later
"""Shared CPython reference and CLI comparison for semantic tests."""
import subprocess
import sys
import tomllib
from pathlib import Path

target = tomllib.loads(Path("upstream.toml").read_text())["cpython"]["version"]
if sys.implementation.name != "cpython" or sys.version.split()[0] != target:
    sys.exit(f"Requires CPython {target}")


def run(binary, args):
    p = subprocess.run([binary, *args], capture_output=True, timeout=5)
    error = p.stderr.decode().strip().splitlines()
    return p.returncode, p.stdout, error[-1].split(':')[0] if error else ''


engines = ["vm", "adaptive"]
if "--engine=cranelift" in subprocess.check_output([sys.argv[1], "--help"], text=True):
    engines.append("cranelift")
