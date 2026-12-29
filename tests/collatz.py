# SPDX-License-Identifier: GPL-3.0-or-later
"""Compare the two unmodified Python modules from an external Collatz checkout."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

worker = """
import sys, time
from func import longest_collatz_sequence
limit, runs = map(int, sys.argv[1:])
for _ in range(runs):
    start = time.perf_counter_ns()
    result = longest_collatz_sequence(limit)
    print(time.perf_counter_ns() - start, result)
"""
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("checkout", type=Path)
parser.add_argument("runner", type=Path)
parser.add_argument("--python", action="append", required=True, help="path to Python, repeatable")
parser.add_argument("--cpu", type=int, default=5)
parser.add_argument("--limit", type=int, choices=[10000, 1000000], default=10000)
parser.add_argument("--warmups", type=int, default=5)
parser.add_argument("--runs", type=int, default=9)
args = parser.parse_args()
if args.runs < 1 or args.warmups < 0:
    parser.error("invalid sample count")
tools = args.checkout.absolute() / "build/extensions/bin"
expected = "(6171, 261)" if args.limit == 10000 else "(837799, 524)"
counts = [str(args.limit), str(args.warmups + args.runs)]


def run(label, cmd, cwd):
    output = subprocess.check_output(["taskset", "-c", str(args.cpu), *cmd], cwd=cwd, text=True)
    samples = []
    for line in output.splitlines():
        elapsed, result = line.split(" ", 1)
        if result != expected:
            raise ValueError((label, result))
        samples.append(int(elapsed))
    if len(samples) != args.runs + args.warmups:
        raise ValueError((label, len(samples)))
    print(json.dumps(dict(source=source.name, sha256=digest, runtime=label,
                          median_ms=statistics.median(samples[args.warmups:]) / 1e6,
                          limit=args.limit, cpu=args.cpu, warmups=args.warmups, ns=samples)), flush=True)


for filename in ("func.py", "func_opt.py"):
    source = args.checkout.absolute() / "python" / filename
    digest = hashlib.sha256(source.read_bytes()).hexdigest()
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        shutil.copyfile(source, root / "func.py")
        (root / "worker.py").write_text(worker)
        run("py.rs", [args.runner.absolute(), source, *counts], root)
        for python in args.python:
            version = subprocess.check_output([python, "-c", "import sys; print(sys.implementation.name, sys.version.split()[0])"], text=True).strip()
            run(version, [python, "-B", "worker.py", *counts], root)
        for tool in ("cythonize", "mypyc"):
            build = root / tool
            build.mkdir()
            shutil.copyfile(source, build / "func.py")
            shutil.copyfile(root / "worker.py", build / "worker.py")
            cmd = [tools / tool] + (["-i"] if tool == "cythonize" else []) + ["func.py"]
            subprocess.run(cmd, cwd=build, check=True, stdout=subprocess.DEVNULL)
            # Require the compiled extension. A source fallback must fail.
            (build / "func.py").unlink()
            run(tool, [tools / "python", "-B", "worker.py", *counts], build)
