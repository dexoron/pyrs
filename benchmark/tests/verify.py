"""Cross-check a completed report using only the Python standard library."""

import csv
import json
import sys
import zipfile
from pathlib import Path
from statistics import median


def require(condition, message):
    if not condition:
        raise ValueError(message)


def verify(folder):
    env = json.loads((folder / "environment.json").read_text())
    rows = json.loads((folder / "samples.json").read_text())
    params = env["parameters"]
    warm = params["warmups"]
    runs = params["runs"]
    require("finished" in env and rows, "unfinished run")
    with (folder / "table.csv").open(encoding="utf-8-sig") as file:
        table = list(csv.DictReader(file))
    require(len(rows) == len(table), "CSV row count differs from JSON")
    pairs = set()
    report = (folder / "report.md").read_text()
    groups = set()
    passed = 0
    if "reference" in env:
        require(
            env["reference"]["outputs"] == {k: v["expected"] for k, v in env["cases"].items()},
            "reference mismatch",
        )
    for data, csvrow in zip(rows, table, strict=True):
        pair = data["key"], data["test"]
        require(pair not in pairs and pair[1] in env["cases"], pair)
        pairs.add(pair)
        if "reference" in env and data["key"].startswith("pyrs") and data["key"] != "pyrs-aot":
            require(isinstance(data.get("compatible"), bool), pair)
            if data["status"] in ("ok", "fallback"):
                require(data["compatible"], pair)
        groups.update(data["groups"])
        for key, text in csvrow.items():
            value = data.get(key)
            require(text == ("" if value is None else str(value)), (pair, key))
        if data["status"] != "ok":
            require("median_ms" not in data and data.get("reason"), pair)
            require(not data["reason"].startswith("wrong output"), pair)
            if data["status"] == "fallback":
                require(
                    data["native_entries"] == 0
                    and data["fallback_ms"]
                    == median(data["samples_ns"][1 + warm :]) / 1e6,
                    pair,
                )
            continue
        ns = data["samples_ns"]
        require(len(ns) == 1 + warm + runs and all(t > 0 for t in ns), pair)
        require(data["cold_ms"] == ns[0] / 1e6, pair)
        require(data["warmup_ms"] == sum(ns[1 : 1 + warm]) / 1e6, pair)
        require(data["median_ms"] == median(ns[1 + warm :]) / 1e6, pair)
        require(data["peak_kib"] > 0 and data["startup_ms"] > 0, pair)
        if data["mode"] == "JIT":
            if data["key"].startswith("pyrs-jit"):
                require(data["native_entries"] > 0, pair)
            require(f"{data['runtime']} | JIT cold" in report, pair)
            require(f"{data['runtime']} | JIT warm" in report, pair)
        passed += 1
    require(
        len(pairs) == len({key for key, _ in pairs}) * len(env["cases"]),
        "incomplete grid",
    )
    with zipfile.ZipFile(folder / "report.zip") as archive:
        require(archive.testzip() is None, "corrupt report archive")
        for name in (
            "samples.json",
            "environment.json",
            "report.md",
            "table.csv",
            "combined.png",
            "ranking.png",
            "ranking_overall.png",
        ):
            require(archive.read(name) == (folder / name).read_bytes(), name)
    for group in [*groups, "combined", "ranking", "ranking_overall"]:
        image = folder / (group + ".png")
        require(image.read_bytes().startswith(b"\x89PNG\r\n\x1a\n"), image)
    print(
        f"{passed} verified results, {len(rows) - passed} explicitly missing, {len(rows)} rows"
    )


if __name__ == "__main__":
    verify(Path(sys.argv[1]))
