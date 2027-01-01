"""Local Linux benchmark suite. Run via benchmark/run.sh."""

import argparse
import hashlib
import importlib.metadata
import json
import os
import platform
import re
import subprocess as sp
import sys
import tempfile
import time
import tomllib
from datetime import datetime
from pathlib import Path

from runners.build import (
    BASE,
    BUILD,
    LANG,
    OPTIMIZED,
    PYRS,
    PYTHONS,
    ROOT,
    SHARED,
    TYPES,
    capture,
    interpreter,
    prepare,
    runtime_env,
    tool,
)
from runners.measure import allocations, measure, validate


def dump(path, value):
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n")
    tmp.replace(path)


def version(cmd, **kwargs):
    try:
        return capture(cmd, stderr=sp.STDOUT, **kwargs).splitlines()[0]
    except (OSError, sp.SubprocessError, IndexError):
        return None


def reference_outputs(cases, logs, built, scratch):
    """Run the pinned oracle once per workload, outside the timed series."""
    target = tomllib.loads((ROOT / "upstream.toml").read_text())["cpython"]["version"]
    env = runtime_env("cp314")
    binary = interpreter("cp314")
    actual = capture(
        [binary, "-c", "import sys; print(sys.implementation.name, sys.version.split()[0])"],
        env=env,
    )
    if actual != f"cpython {target}":
        raise ValueError(f"CP314 must point to CPython {target}, got {actual}")
    outputs = {}
    for name, case in cases.items():
        cmd, _, _ = prepare("cp314", name, case, 1, logs, built, scratch)
        outputs[name] = validate(cmd, env, case)
    return {"version": target, "outputs": outputs}


def load_snapshot(cpu):
    path = Path(f"/sys/devices/system/cpu/cpu{cpu}/cpufreq/scaling_cur_freq")
    return {
        "load_average": os.getloadavg(),
        "cpu_khz": int(path.read_text()) if path.exists() else None,
    }


def metadata(args, cases):
    cpu = next(
        (
            x.split(":")[-1].strip()
            for x in Path("/proc/cpuinfo").read_text().splitlines()
            if x.startswith("model name")
        ),
        platform.machine(),
    )
    governor = Path(f"/sys/devices/system/cpu/cpu{args.cpu}/cpufreq/scaling_governor")
    versions = {
        k: version([k, "version" if k == "go" else "--version"])
        for k in ("rustc", "cargo", "gcc", "g++", "go", "java", "javac", "mold")
    }
    for k in ("codon", "imre"):
        versions[k] = version([tool(k), "--version"])
    for k in ("cython", "mypy", "pydantic-monty", "matplotlib"):
        versions[k] = importlib.metadata.version(k)
    for k in [*PYTHONS, "rustpython"]:
        try:
            versions[k] = version(
                [
                    interpreter(k),
                    "-c",
                    "import sys; print(sys.implementation.name, sys.version.replace(chr(10),' '))",
                ],
                env=runtime_env(k),
            )
        except (OSError, sp.SubprocessError):
            versions[k] = None
    return {
        "load_start": load_snapshot(args.cpu),
        "started": datetime.now().astimezone().isoformat(),
        "os": platform.platform(),
        "cpu": cpu,
        "logical_cpus": os.cpu_count(),
        "ram_kib": int(Path("/proc/meminfo").read_text().split()[1]),
        "governor": governor.read_text().strip() if governor.exists() else None,
        "commit": version(["git", "rev-parse", "HEAD"], cwd=ROOT),
        "dirty": bool(capture(["git", "status", "--porcelain"], cwd=ROOT))
        if (ROOT / ".git").exists()
        else None,
        "versions": versions,
        "parameters": vars(args),
        "cases": cases,
        "sources": {
            str(p.relative_to(BASE)): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in LANG.rglob("*")
            if p.is_file() and "__pycache__" not in p.parts
        },
        "flags": {
            "c/cpp": "-O0 -fno-lto -ffp-contract=off",
            "rust": "opt-level=0",
            "go": "-gcflags=-N -l",
            "codon": "-debug",
            "imre": "--opt-level 0 --plain-native",
            "java": "-Xint",
            "hotspot": "default",
            "pyrs_profiles": {
                k: {"profile": p, "engine": e} for k, (p, e) in PYRS.items()
            },
            "c-opt/cpp-opt": "-O3 -march=native -flto -ffp-contract=off",
            "rust-opt": "--release",
            "rust-native": "release fat LTO, codegen-units=1, native",
            "go-opt": "go build",
            "imre-opt": "--opt-level 3",
            "codon-opt": "-release",
            "cython-opt/mypyc-opt": "-O3 -march=native",
            "cython/mypyc": "CFLAGS=-O0 -fno-lto",
        },
    }


def main():
    cases = json.loads((BASE / "tests/cases.json").read_text())
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--cpu", type=int, default=min(os.sched_getaffinity(0)))
    ap.add_argument("--warmups", type=int, default=5)
    ap.add_argument("--runs", type=int, default=9)
    ap.add_argument(
        "--quick", action="store_true", help="1 warm-up and 3 measured calls"
    )
    ap.add_argument("--only", nargs="+", choices=TYPES)
    ap.add_argument("--tests", nargs="+", choices=cases)
    ap.add_argument("--group", choices=list("ABC"))
    ap.add_argument(
        "--report",
        metavar="DIR",
        help="render an existing result without executing code",
    )
    ap.add_argument(
        "--suite",
        choices=["all", "pyrs", "native", "optimized", "base"],
        default="all",
        help="filter build variants (also respects --group, --only and --tests)",
    )
    args = ap.parse_args()
    if args.report:
        from report.render import render

        render(Path(args.report))
        return
    if args.quick:
        args.warmups, args.runs = 1, 3
    if args.cpu not in os.sched_getaffinity(0) or args.warmups < 0 or args.runs < 1:
        ap.error("invalid CPU or sample count")
    keys = [
        key
        for key, (groups, _, _) in TYPES.items()
        if (not args.only or key in args.only)
        and (not args.group or args.group in groups)
        and (
            args.suite == "all"
            or args.suite == "pyrs"
            and key in PYRS
            or args.suite == "native"
            and key in {"pyrs", "pyrs-vm", "pyrs-jit"}
            or args.suite == "optimized"
            and key in OPTIMIZED
            or args.suite == "base"
            and key not in OPTIMIZED
            and (key not in PYRS or key == "pyrs")
        )
    ]
    if not keys:
        ap.error("no matching runtimes")
    cases = {
        k: v
        for k, v in cases.items()
        if (k in args.tests if args.tests else not v.get("optional"))
    }
    while True:
        folder = BASE / "result" / datetime.now().strftime("%Y-%m-%d_%H:%M:%S")
        try:
            folder.mkdir(parents=True)
            break
        except FileExistsError:
            time.sleep(0.1)
    print(folder, flush=True)
    logs = folder / "logs"
    logs.mkdir()
    BUILD.mkdir(parents=True, exist_ok=True)
    env = metadata(args, cases)
    env["versions"]["pyrs"] = tomllib.loads((ROOT / "Cargo.toml").read_text())[
        "workspace"
    ]["package"]["version"]
    built = {}
    scratch = tempfile.TemporaryDirectory(dir=BUILD)
    try:
        env["reference"] = reference_outputs(cases, logs, built, scratch.name)
    except (OSError, sp.SubprocessError, ValueError) as err:
        ap.error(f"CPython reference failed: {err}")
    dump(folder / "environment.json", env)
    lib = BUILD / "allocation.so"
    sp.run(["gcc", "-shared", "-fPIC", BASE / "runners/alloc.c", "-o", lib], check=True)
    rows = []
    for key in keys:
        groups, mode, label = TYPES[key]
        for name, case in cases.items():
            row = {
                "key": key,
                "runtime": label,
                "groups": groups,
                "mode": mode,
                "test": name,
                "status": "unavailable",
            }
            log = logs / f"{key}-{name}.stderr"
            if (
                case.get("optional")
                and key not in PYRS
                and key.split("-")[0] in ("c", "cpp", "go", "rust", "java", "hotspot")
            ):
                row["reason"] = "Python-only workload"
                rows.append(row)
                continue
            try:
                if key == "pyrs-aot":
                    row["reason"] = "Backend not implemented"
                    continue
                cmd, build, size = prepare(
                    key,
                    name,
                    case,
                    1 + args.warmups + args.runs,
                    logs,
                    built,
                    scratch.name,
                )
                row.update(
                    build_ms=build,
                    binary_bytes=size,
                    build_scope="suite" if key in SHARED else "test" if build else None,
                )
                runenv = runtime_env(key)
                if key in PYRS:
                    validate(cmd, runenv, case)
                    row["compatible"] = True
                row.update(
                    measure(cmd, runenv, case, args.cpu, args.warmups, args.runs, log)
                )
                if (
                    key in PYRS
                    and PYRS[key][1] == "cranelift"
                    and not row.get("native_entries")
                ):
                    row.update(
                        status="fallback",
                        reason="No completed native loop. VM time excluded from JIT ranking.",
                        fallback_ms=row.pop("median_ms"),
                    )
                    row.pop("cold_ms")
                    continue
                if key.split("-")[0] in ("c", "cpp", "rust", "go", "pyrs"):
                    try:
                        row.update(
                            allocations(
                                cmd, runenv, case, args.cpu, lib, key.split("-")[0]
                            )
                        )
                    except (sp.SubprocessError, OSError, ValueError) as err:
                        row["allocation_error"] = str(err)
            except (OSError, sp.SubprocessError, RuntimeError, ValueError) as err:
                if key in PYRS and "compatible" not in row:
                    row["compatible"] = False
                reason = str(err)
                if log.exists() and log.stat().st_size:
                    reason = log.read_text(errors="replace").strip().splitlines()[-1]
                if isinstance(err, sp.CalledProcessError):
                    build_log = logs / f"{key}-{name}.log"
                    if build_log.exists():
                        plain = re.sub(
                            r"\x1b\[[0-9;]*m", "", build_log.read_text(errors="replace")
                        )
                        reason = next(
                            (
                                x
                                for x in plain.splitlines()
                                if "error:" in x or ": Imre:" in x
                            ),
                            reason,
                        )
                        reason = reason.replace(scratch.name + "/", "")
                if str(err).startswith("wrong output"):
                    if key in PYRS:
                        row["compatible"] = False
                    reason = str(err)
                row.update(status="error", reason=reason[:350])
            finally:
                rows.append(row)
                dump(folder / "samples.json", rows)
                print(
                    key,
                    name,
                    round(row["median_ms"], 3)
                    if row["status"] == "ok"
                    else row["status"],
                    flush=True,
                )
    scratch.cleanup()
    env["load_end"] = load_snapshot(args.cpu)
    env["finished"] = datetime.now().astimezone().isoformat()
    dump(folder / "environment.json", env)
    from report.render import render

    render(folder)
    if not any(row["status"] == "ok" for row in rows) or any(
        row.get("reason", "").startswith("wrong output") for row in rows
    ):
        sys.exit(1)


if __name__ == "__main__":
    main()
