"""Rebuild all summaries solely from a saved run."""

import csv
import json
import math
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.colors import LinearSegmentedColormap
from matplotlib.patches import Rectangle

LABELS = {
    "collatz": "Collatz",
    "collatz_opt": "Collatz\nfolded",
    "fibonacci": "Fibonacci",
    "mandelbrot": "Mandelbrot",
    "nbody": "N-body",
    "json_parse": "JSON",
    "binary_trees": "Binary\ntrees",
    "fannkuch": "Fannkuch\nRedux",
    "regex": "Regex",
    "spectral_norm": "Spectral\nnorm",
    "hashmap": "Hash map",
    "strings": "Strings",
}
COLORS = {"AOT": "#f4bd6b", "JIT": "#c5adff", "Interpreter": "#81cffd"}
FIELDS = [
    "key",
    "runtime",
    "groups",
    "mode",
    "test",
    "status",
    "cold_ms",
    "median_ms",
    "stdev_ms",
    "min_ms",
    "max_ms",
    "startup_ms",
    "warmup_ms",
    "peak_kib",
    "cpu_pct",
    "cpu_ms",
    "allocations",
    "allocation_kind",
    "binary_bytes",
    "build_ms",
    "build_scope",
    "jit_ms",
    "reason",
]


def number(x):
    return "—" if x is None else f"{x:.3f}"


def matrix(rows):
    names = list(dict.fromkeys(r["test"] for r in rows))
    groups = {}
    for row in rows:
        groups.setdefault(row["key"], {})[row["test"]] = row
    grid = []
    for tests in groups.values():
        first = next(iter(tests.values()))
        if first["mode"] == "JIT" and any(v["status"] == "ok" for v in tests.values()):
            grid.append(
                (first, "cold", [tests.get(n, {}).get("cold_ms") for n in names])
            )
        grid.append((first, "warm", [tests.get(n, {}).get("median_ms") for n in names]))
    return names, grid


def chart(rows, meta, path, title):
    names, grid = matrix(rows)
    best = [
        min(
            (xs[i] for _, phase, xs in grid if phase == "warm" and xs[i] is not None),
            default=None,
        )
        for i in range(len(names))
    ]
    width = max(10, 5.1 + len(names) * 1.25)
    height = 3.45 + len(grid) * 0.46
    fig = plt.figure(figsize=(width, height), facecolor="#0b1321")
    ax = fig.add_axes([0, 0, 1, 1])
    ax.set_xlim(0, width)
    ax.set_ylim(height, 0)
    ax.axis("off")

    def label(x, y, s, color="#f1f5fb", size=10, bold=False, align="left"):
        ax.text(
            x,
            y,
            s,
            ha=align,
            va="center",
            color=color,
            fontsize=size,
            fontweight="bold" if bold else "normal",
            fontfamily="DejaVu Sans",
        )

    label(0.36, 0.43, title, size=19, bold=True)
    label(
        0.38,
        0.9,
        f"{meta['started'][:19].replace('T', '  ')}   /   CPU {meta['parameters']['cpu']}   /   {meta['parameters']['warmups']} warm-ups   /   {meta['parameters']['runs']} measured calls",
        "#a9bed6",
        10,
    )
    x0 = 4.75
    dx = (width - x0 - 0.3) / len(names)
    label(0.38, 1.52, "RUNTIME", size=9, bold=True)
    label(2.84, 1.52, "MODE", size=9, bold=True)
    for i, name in enumerate(names):
        label(
            x0 + (i + 0.5) * dx,
            1.52,
            LABELS.get(name, name),
            size=9,
            bold=True,
            align="center",
        )
    palette = LinearSegmentedColormap.from_list(
        "times", ["#12705e", "#17526a", "#273d62", "#332d4b", "#42273e"]
    )
    for j, (row, phase, values) in enumerate(grid):
        y = 1.94 + (j + 0.5) * 0.46
        mode = row["mode"]
        if mode == "JIT" and any(v is not None for v in values):
            mode += " / " + phase
        if row["key"] == "pyrs":
            ax.add_patch(Rectangle((0.24, y - 0.21), x0 - 0.29, 0.42, color="#19344c"))
        label(0.38, y, row["runtime"], size=9, bold=phase != "cold")
        label(2.84, y, mode, COLORS[row["mode"]], 9)
        for i, v in enumerate(values):
            win = v is not None and v == best[i] and phase == "warm"
            color = (
                "#182335"
                if v is None or not best[i]
                else palette(min(1, max(0, math.log2(v / best[i]) / 10)))
            )
            ax.add_patch(
                Rectangle(
                    (x0 + i * dx, y - 0.21),
                    dx - 0.035,
                    0.42,
                    facecolor=color,
                    edgecolor="#70efd0" if win else "none",
                    lw=1.4,
                )
            )
            label(
                x0 + (i + 0.5) * dx,
                y,
                number(v),
                "#8194ac" if v is None else "#f5faff",
                9,
                win,
                "center",
            )
    label(
        0.38,
        height - 1.09,
        "Milliseconds per request    /    Lower is faster    /    Cold = first call after READY",
        size=10,
        bold=True,
    )
    label(
        0.38,
        height - 0.71,
        "Warm = median after warm-up. Teal outline = lowest warm median per column. Dash = no valid result.",
        "#b4c6de",
        9,
    )
    label(
        0.38,
        height - 0.35,
        "Color shows relative time within each test. Native kernels use reduced optimizations. JIT stays enabled.",
        "#b4c6de",
        9,
    )
    fig.savefig(path, dpi=155, facecolor=fig.get_facecolor())
    plt.close(fig)


def render(folder: Path):
    rows = json.loads((folder / "samples.json").read_text())
    meta = json.loads((folder / "environment.json").read_text())
    if not rows:
        raise ValueError("No recorded attempts")
    with (folder / "table.csv").open("w", newline="", encoding="utf-8-sig") as file:
        writer = csv.DictWriter(file, fieldnames=FIELDS, extrasaction="ignore")
        writer.writeheader()
        writer.writerows(rows)
    chart(rows, meta, folder / "combined.png", "py.rs    /    Runtime comparison")
    for group, title in zip(
        "ABC", ["Python runtimes", "Compiled languages", "JIT cold and warm"]
    ):
        selected = [r for r in rows if group in r["groups"]]
        if selected:
            chart(selected, meta, folder / f"{group}.png", title)
    names, grid = matrix(rows)
    ok = sum(r["status"] == "ok" for r in rows)
    params = meta["parameters"]
    lines = [
        "# py.rs · результаты тестов",
        "",
        f"{meta['started']} · {meta['cpu']} · CPU {params['cpu']}",
        "",
        f"Проверены результаты {ok} из {len(rows)} комбинаций. Прогревов {params['warmups']}, замеров {params['runs']}.",
        "",
        "![Общее сравнение](combined.png)",
        "",
        "[CSV](table.csv) · [Окружение](environment.json) · [Все замеры](samples.json)",
        "",
        "## Время запроса, мс",
        "",
        "Меньше лучше. Cold — первый вызов после готовности. Warm — медиана после прогрева. Прочерк означает отсутствие результата. Скорости разных алгоритмов не усредняются.",
        "",
        "| Реализация | Режим | " + " | ".join(names) + " |",
        "|---|---|" + "---:|" * len(names),
    ]
    for row, phase, values in grid:
        lines.append(
            f"| {row['runtime']} | {row['mode']} {phase} | "
            + " | ".join(map(number, values))
            + " |"
        )
    lines += [
        "",
        "## Ресурсы и подготовка",
        "",
        "Все времена в мс. CPU и RSS относятся к процессу за серию. Аллокации измерены отдельно для одного запуска с одним вызовом. Для общей сборки время и размер повторяются в каждой строке. JIT — время Tracing + Backend у PyPy и счётчик компилятора HotSpot за процесс. Пустые метрики не измерены.",
        "",
        "| Реализация | Тест | Старт | Первый | Прогрев | σ | RSS МиБ | CPU % | Аллокации | Файл КиБ | Сборка | JIT |",
        "|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for row in rows:
        if row["status"] != "ok":
            continue
        vals = [
            row["startup_ms"],
            row["cold_ms"],
            row["warmup_ms"],
            row["stdev_ms"],
            row["peak_kib"] / 1024,
            row["cpu_pct"],
        ]
        rest = [
            row["binary_bytes"] / 1024 if row.get("binary_bytes") else None,
            row.get("build_ms"),
            row.get("jit_ms"),
        ]
        cells = [
            *map(number, vals),
            str(row.get("allocations", "—")),
            *map(number, rest),
        ]
        lines.append(
            f"| {row['runtime']} | {row['test']} | " + " | ".join(cells) + " |"
        )
    lines += ["", "## Пропуски и ошибки", ""]
    for row in rows:
        if row["status"] != "ok":
            lines.append(
                f"- **{row['runtime']} / {row['test']}** — {row.get('reason', 'unknown')}"
            )
    lines += [
        "",
        "## Методика",
        "",
        "Время включает обмен одной строкой с отдельным процессом. В коротких тестах заметны накладные расходы ввода-вывода. Старт измерен до READY. Фиксированный прогрев не гарантирует стабилизацию JIT.",
        "Установленная версия PyPy проверяется отдельно от целевой версии py.rs. Версии инструментов, флаги, входы и контрольные суммы записаны в environment.json. Сборка py.rs относится к программе измерения VM, а не к AOT-компиляции Python.",
        "У Go указаны системные счётчики Go Mallocs. У C, C++, Rust и py.rs — вызовы malloc/calloc/realloc через glibc. Эти группы напрямую несопоставимы.",
    ]
    (folder / "report.md").write_text("\n".join(lines) + "\n")
    print(folder / "report.md")
