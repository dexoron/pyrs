"""Build and locate workers without changing the user's compiler settings."""

import os
import shutil
import subprocess as sp
import sys
import tempfile
import time
from pathlib import Path

BASE = Path(__file__).resolve().parents[1]
ROOT = BASE.parent
LANG = BASE / "languages"
TOOLS = ROOT / "target/bench-tools"
BUILD = ROOT / "target/benchmark"
WORKER = BASE / "runners/worker.py"
TARGET = "x86_64-unknown-linux-gnu"
TYPES = {
    "cp312": ("A", "Interpreter", "CPython 3.12"),
    "cp314": ("A", "Interpreter", "CPython 3.14"),
    "cp315": ("A", "Interpreter", "CPython 3.15"),
    "pypy": ("AC", "JIT", "PyPy · Python 3.12"),
    "rustpython": ("A", "Interpreter", "RustPython"),
    "graalpy": ("AC", "JIT", "GraalPy"),
    "monty": ("A", "Interpreter", "Monty"),
    "cython": ("B", "AOT", "Cython"),
    "mypyc": ("B", "AOT", "mypyc"),
    "codon": ("B", "AOT", "Codon"),
    "imre": ("B", "AOT", "Imre"),
    "c": ("B", "AOT", "C · GCC"),
    "cpp": ("B", "AOT", "C++ · G++"),
    "rust": ("B", "AOT", "Rust"),
    "go": ("B", "AOT", "Go"),
    "java": ("B", "Interpreter", "Java · -Xint"),
    "hotspot": ("C", "JIT", "Java HotSpot"),
    "pyrs-aot": ("B", "AOT", "py.rs AOT"),
}
# Execution engine and Rust build profile are independent axes.
PYRS = {}
for suffix, profile, label in (
    ("", "max-native", "native"),
    ("-release", "release", "release"),
    ("-max", "max", "max"),
):
    for prefix, engine, title in (
        ("pyrs-vm", "vm", "VM"),
        ("pyrs", "adaptive", "Adaptive"),
        ("pyrs-jit", "cranelift", "JIT"),
    ):
        key = prefix + suffix
        PYRS[key] = (profile, engine)
        TYPES[key] = (
            "AC" if engine == "cranelift" else "A",
            "JIT" if engine == "cranelift" else "Interpreter",
            f"py.rs {title} {label}",
        )
for key, profile in (("pyrs-fast", "fast"), ("pyrs-pgo", "pgo")):
    PYRS[key] = (profile, "adaptive")
    TYPES[key] = ("A", "Interpreter", "py.rs Adaptive " + profile)
OPTIMIZED = {
    "c-opt": "C · O3 native",
    "cpp-opt": "C++ · O3 native",
    "go-opt": "Go · optimized",
    "rust-opt": "Rust · release",
    "rust-native": "Rust · LTO native",
    "codon-opt": "Codon · release",
    "imre-opt": "Imre · O3",
    "cython-opt": "Cython · O3",
    "mypyc-opt": "mypyc · O3",
}
for key, label in OPTIMIZED.items():
    TYPES[key] = ("B", "AOT", label)
PYTHONS = {
    "cp312": "3.12",
    "cp314": "3.14",
    "cp315": "3.15",
    "pypy": "pypy@3.12",
    "graalpy": "graalpy",
}
SHARED = {
    "c",
    "cpp",
    "go",
    "rust",
    "java",
    "hotspot",
    "c-opt",
    "cpp-opt",
    "go-opt",
    "rust-opt",
    "rust-native",
    *PYRS,
}


def tool(name):
    path = TOOLS / "bin" / name
    return str(path.resolve()) if path.exists() else shutil.which(name) or name


def capture(cmd, **kw):
    return sp.check_output(cmd, text=True, timeout=30, **kw).strip()


def interpreter(key):
    if os.getenv(key.upper()):
        return os.environ[key.upper()]
    if key == "cp312":
        return sys.executable
    if key == "rustpython":
        return tool(key)
    return capture(["uv", "python", "find", "--offline", PYTHONS[key]])


def runtime_env(key):
    env = os.environ.copy()
    env.pop("PYTHONPATH", None)
    if key == "rustpython" and (TOOLS / "rustlib/Lib").is_dir():
        env["RUSTPYTHONPATH"] = str(TOOLS / "rustlib/Lib")
    if key == "pypy":
        env["PYPYLOG"] = "jit-summary:-"
    if key == "imre":
        env.pop("IMREFLAGS", None)
        env.pop("IMRE_ENCODED_FLAGS", None)
    return env


def compile_cmd(cmd, log, cwd=ROOT, env=None):
    cmd = list(map(str, cmd))
    with log.open("w") as file:
        print(cmd, file=file, flush=True)
        started = time.monotonic_ns()
        sp.run(
            cmd,
            check=True,
            stdout=file,
            stderr=sp.STDOUT,
            cwd=cwd,
            timeout=600,
            env=env,
        )
        return (time.monotonic_ns() - started) / 1e6


def shared(variant, logs):
    key = variant.split("-")[0]
    optimized = variant in OPTIMIZED
    src = LANG / key
    output = BUILD / variant
    if key in ("c", "cpp"):
        libs = capture(
            ["pkg-config", "--cflags", "--libs", "glib-2.0", "json-c"]
        ).split()
        cmd = [
            "gcc" if key == "c" else "g++",
            *(["-O3", "-march=native", "-flto"] if optimized else ["-O0", "-fno-lto"]),
            "-ffp-contract=off",
            src / ("main." + key),
            "-o",
            output,
            *libs,
            "-lm",
        ]
    elif key == "go":
        cmd = [
            "go",
            "build",
            *([] if optimized else ["-gcflags=-N -l"]),
            "-o",
            output,
            src / "main.go",
        ]
    elif key == "rust":
        cmd = [
            "cargo",
            "build",
            "--locked",
            "--manifest-path",
            src / "Cargo.toml",
            "--target",
            TARGET,
            "--target-dir",
            BUILD / "cargo",
        ]
        if optimized:
            cmd.append("--release")
        if variant == "rust-native":
            cmd.extend(
                [
                    "--config",
                    'profile.release.lto="fat"',
                    "--config",
                    "profile.release.codegen-units=1",
                    "--config",
                    "target.'cfg(all())'.rustflags=['-Ctarget-cpu=native']",
                ]
            )
        output = (
            BUILD
            / "cargo"
            / TARGET
            / ("release" if optimized else "debug")
            / "bench-rust"
        )
    elif key == "pyrs":
        profile, engine = PYRS[variant]
        if profile == "pgo":
            cmd = [sys.executable, ROOT / "tests/build_pgo.py"]
            output = (
                ROOT / "target/pgo/use" / TARGET / "max-native/examples/bench_worker"
            )
        else:
            cmd = [
                "cargo",
                *(
                    ["build-native"]
                    if profile == "max-native"
                    else ["build", "--profile", profile]
                ),
                "-p",
                "pyrs-cli",
                "--locked",
                "--example",
                "bench_worker",
                "--target",
                TARGET,
            ]
            if engine == "cranelift":
                cmd.extend(["--features", "cranelift"])
            output = ROOT / "target" / TARGET / profile / "examples/bench_worker"
    else:
        cmd = [
            "javac",
            "-cp",
            TOOLS / "gson.jar",
            "-d",
            BUILD,
            LANG / "java/Bench.java",
        ]
    elapsed = compile_cmd(cmd, logs / (variant + ".log"))
    if key == "java":
        return ["java", "-cp", f"{BUILD}:{TOOLS / 'gson.jar'}", "Bench"], elapsed, None
    # Feature builds share the same Cargo output path. Keep a stable binary
    # per build so a later compilation cannot silently switch engines.
    if key in ("pyrs", "rust"):
        output = Path(shutil.copy2(output, BUILD / (variant + ".bin")))
    return [output], elapsed, output.stat().st_size


def prepare(key, name, case, count, logs, built, scratch):
    source = LANG / "python" / (name + ".py")
    entry = case["entry"]
    if key in SHARED:
        base = "java" if key == "hotspot" else key
        if key in PYRS and PYRS[key][1] == "vm":
            base = key.replace("pyrs-vm", "pyrs")
        if base not in built:
            built[base] = shared(base, logs)
        cmd, elapsed, size = built[base]
        if key == "java":
            cmd = [cmd[0], "-Xint", *cmd[1:]]
        params = (
            [source, entry, str(case["n"]), PYRS[key][1]] if key in PYRS else [name]
        )
        return [*cmd, *params], elapsed, size
    if key in PYTHONS or key == "rustpython":
        return [interpreter(key), "-B", WORKER, "python", source, entry], None, None
    if key == "monty":
        return [sys.executable, WORKER, "monty", source, entry], None, None
    folder = Path(tempfile.mkdtemp(prefix=f"{key}-{name}-", dir=scratch))
    log = logs / f"{key}-{name}.log"
    optimized = key in OPTIMIZED
    key = key.removesuffix("-opt")
    if key in ("mypyc", "cython"):
        shutil.copyfile(source, folder / "kernel.py")
        exe = Path(sys.executable).parent / (
            "cythonize" if key == "cython" else "mypyc"
        )
        cmd = [exe, *(["-i"] if key == "cython" else []), "kernel.py"]
        flags = "-O3 -march=native" if optimized else "-O0 -fno-lto"
        env = dict(os.environ, CFLAGS=flags, CXXFLAGS=flags)
        if key == "mypyc":
            cmd = [
                sys.executable,
                "-c",
                "from setuptools import setup; from mypyc.build import mypycify; setup(name='kernel',ext_modules=mypycify(['kernel.py'],opt_level='0'))",
                "build_ext",
                "--inplace",
            ]
            if optimized:
                cmd[2] = cmd[2].replace("opt_level='0'", "opt_level='3'")
        elapsed = compile_cmd(cmd, log, folder, env)
        (folder / "kernel.py").unlink()
        size = sum(p.stat().st_size for p in folder.glob("*.so"))
        return [sys.executable, WORKER, "extension", folder, entry], elapsed, size
    file = folder / "main.py"
    # Preserve the source byte for byte. Only the line protocol is appended.
    file.write_bytes(
        source.read_bytes()
        + f'\nprint("READY")\nfor sample in range({count}):\n    print({entry}(int(input())))\n'.encode()
    )
    exe = folder / "run"
    flags = (
        ["--opt-level", "0", "--plain-native", "--no-cache"]
        if key == "imre"
        else ["-debug"]
    )
    if optimized:
        flags = ["--opt-level", "3", "--no-cache"] if key == "imre" else ["-release"]
    elapsed = compile_cmd(
        [tool(key), "build", file, *flags, "-o", exe], log, folder, runtime_env(key)
    )
    return ["stdbuf", "-oL", exe], elapsed, exe.stat().st_size
