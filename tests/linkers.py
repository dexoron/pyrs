# SPDX-License-Identifier: GPL-3.0-or-later
"""Linux x86_64. Run from repo root with CPython 3.14.11 path and new output directory."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from time import perf_counter

oracle, directory = sys.argv[1:]
out = Path(directory).resolve()
out.mkdir(parents=True)
env = os.environ.copy()
for key in ("RUSTFLAGS", "CARGO_TARGET_DIR", "CARGO_BUILD_BUILD_DIR"):
    env.pop(key, None)
env["RUSTC_WRAPPER"] = ""
profiles = ["release", "max-native", "max", "fast", "dev"]
pairs = [("musl", "default"), ("gnu", "mold"), ("musl", "lld"),
         ("gnu", "default"), ("musl", "mold"), ("gnu", "lld"), ("gnu", "bfd")]


def timed(cmd, root):
    start = perf_counter()
    subprocess.run(cmd, check=True, cwd=root, env=env)
    return perf_counter() - start


for index, profile in enumerate(profiles):
    for libc, linker in pairs[index:] + pairs[:index]:
        name = f"{profile}-{libc}-{linker}"
        result = out / (name + ".json")
        if result.exists():
            continue
        target = "x86_64-unknown-linux-" + libc
        flags = [] if linker == "default" else [f"-Clink-arg=-fuse-ld={linker}"]
        if profile == "max-native":
            flags.append("-Ctarget-cpu=native")
        env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags)
        cmd = ["cargo", "build", "--locked", "--offline", "--target", target, "--profile", profile]
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for item in ("Cargo.toml", "Cargo.lock"):
                shutil.copy(item, root)
            for item in ("crates", ".cargo"):
                shutil.copytree(item, root / item)
            clean = timed(cmd, root)
            binary = root / "target" / target / ("debug" if profile == "dev" else profile) / "pyrs"
            shutil.copy(binary, out / name)
            comments = subprocess.check_output(["readelf", "-p", ".comment", binary], text=True)
            actual = "mold" if "mold " in comments else "lld" if "Linker: LLD" in comments else "other"
            expected = linker if linker != "default" else ("lld" if libc == "gnu" else "bfd")
            if actual != ("other" if expected == "bfd" else expected):
                raise RuntimeError((name, comments))
            main = root / "crates/pyrs-cli/src/main.rs"
            main.write_text(main.read_text().replace("Execution engine:", "Interpreter engine:"))
            edit = timed(cmd, root)
        subprocess.run([oracle, "tests/differential.py", out / name], check=True)
        row = dict(name=name, clean=clean, edit=edit, size=(out / name).stat().st_size)
        result.write_text(json.dumps(row))
        print(row, flush=True)
