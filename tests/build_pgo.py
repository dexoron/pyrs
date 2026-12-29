# SPDX-License-Identifier: GPL-3.0-or-later
"""Build a local GNU/mold PGO candidate without changing Cargo defaults."""
import os
from pathlib import Path
import subprocess
import tempfile

target = "x86_64-unknown-linux-gnu"
root = Path("target/pgo").resolve()
root.mkdir(parents=True, exist_ok=True)
sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
profdata = sysroot / "lib/rustlib" / target / "bin/llvm-profdata"
if not profdata.is_file():
    raise SystemExit("Install llvm-tools-preview for the active x86_64 Linux GNU Rust toolchain")


def build(stage, option):
    directory = root / stage
    env = dict(os.environ, RUSTC_WRAPPER="")
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(
        ["-Clink-arg=-fuse-ld=mold", "-Ctarget-cpu=native", option]
    )
    subprocess.run(["cargo", "build", "--locked", "--target", target,
                    "--profile", "max-native", "--target-dir", directory,
                    "--bin", "pyrs", "--example", "collatz", "--example", "bench_worker"], check=True, env=env)
    return directory / target / "max-native"


# Train on a separate mix. Never execute the measured Collatz files in this step.
training = [
    ("def f(n):\n if n<2: return 1\n return f(n-2)+f(n-1)\nprint(f(20))", "10946"),
    ("def f(n):\n x=0\n while n:\n  x=(x*5+n)%65537\n  n=n-1\n return x\nprint(f(50000))", None),
    ("x=0\nfor i in range(25000): x=x+i\nprint(x)", "312487500"),
    ("x=(2+4)*3\n" * 1500 + "print(x)", "18"),
]
with tempfile.TemporaryDirectory(dir=root) as tmp:
    raw = Path(tmp)
    instrumented = build("generate", f"-Cprofile-generate={raw}")
    for source, expected in training:
        if expected is None:
            x = 0
            for n in range(50000, 0, -1):
                x = (x * 5 + n) % 65537
            expected = str(x)
        actual = subprocess.check_output([instrumented / "pyrs", "-"], input=source, text=True)
        if actual.strip() != expected:
            raise ValueError(actual)
    merged = raw / "merged.profdata"
    subprocess.run([profdata, "merge", "-o", merged, *raw.glob("*.profraw")], check=True)
    print(build("use", f"-Cprofile-use={merged}"))
