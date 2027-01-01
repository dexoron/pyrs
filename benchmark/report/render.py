"""Rebuild all summaries solely from a saved run."""

import csv
import json
import math
import zipfile
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.colors import LinearSegmentedColormap
from matplotlib.patches import Rectangle

LABELS = {
    "range_sum": "Sum of squares",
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
COLORS = {
    "AOT": "#f4bd6b",
    "JIT": "#c5adff",
    "JIT cold": "#7b68b8",
    "Interpreter": "#81cffd",
}
FIELDS = [
    "key",
    "runtime",
    "groups",
    "mode",
    "test",
    "status",
    "compatible",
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
    "native_entries",
    "fallback_ms",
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
    label(4.6, 1.52, "TESTS", size=8, align="right")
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
        if row["key"].startswith("pyrs"):
            ax.add_patch(Rectangle((0.24, y - 0.21), x0 - 0.29, 0.42, color="#19344c"))
        label(0.38, y, row["runtime"], size=9, bold=phase != "cold")
        count = sum(v is not None for v in values)
        label(2.84, y, mode, COLORS[row["mode"]], 9)
        label(4.6, y, f"{count}/{len(names)}", size=8, align="right")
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
        "Color shows relative time within each test. Optimization levels vary by row. JIT rows separate first and warm calls.",
        "#b4c6de",
        9,
    )
    fig.savefig(path, dpi=155, facecolor=fig.get_facecolor())
    plt.close(fig)


def format_ms(value):
    if value >= 100:
        return f"{value:.1f} ms"
    if value >= 10:
        return f"{value:.2f} ms"
    return f"{value:.3f} ms"


def runtime_tag(row, phase):
    name = row["runtime"]
    if row["mode"] == "JIT":
        return f"{name} ({phase})"
    return name


def bar_color(row, phase):
    if row["mode"] == "JIT" and phase == "cold":
        return COLORS["JIT cold"]
    return COLORS[row["mode"]]


def add_mode_legend(fig, y_pos):
    handles = [
        Rectangle((0, 0), 1, 1, facecolor=COLORS["AOT"], edgecolor="none", label="AOT"),
        Rectangle(
            (0, 0), 1, 1, facecolor=COLORS["JIT"], edgecolor="none", label="JIT (warm)"
        ),
        Rectangle(
            (0, 0),
            1,
            1,
            facecolor=COLORS["JIT cold"],
            edgecolor="none",
            label="JIT (cold)",
        ),
        Rectangle(
            (0, 0),
            1,
            1,
            facecolor=COLORS["Interpreter"],
            edgecolor="none",
            label="Interpreter",
        ),
        Rectangle(
            (0, 0),
            1,
            1,
            facecolor="#19344c",
            edgecolor="#70efd0",
            lw=1.5,
            label="py.rs",
        ),
    ]
    legend = fig.legend(
        handles=handles,
        loc="upper left",
        bbox_to_anchor=(0.02, y_pos),
        ncol=len(handles),
        frameon=False,
        fontsize=9.5,
        handlelength=1.4,
        columnspacing=1.5,
    )
    for text in legend.get_texts():
        text.set_color("#d9e5f5")
        text.set_fontfamily("DejaVu Sans")


def ranking_chart(rows, meta, path, title):
    names, grid = matrix(rows)
    if not names:
        return
    cols = 3 if len(names) >= 6 else (2 if len(names) >= 2 else 1)
    nrows = math.ceil(len(names) / cols)
    max_entries = max(
        sum(1 for _, _, values in grid if values[i] is not None)
        for i in range(len(names))
    )
    panel_h = max(3.8, 0.95 + max_entries * 0.27)
    width = cols * 6.8 + 1.4
    height = 2.15 + nrows * panel_h + 0.65
    fig, axes = plt.subplots(
        nrows,
        cols,
        figsize=(width, height),
        facecolor="#0b1321",
        squeeze=False,
    )
    fig.subplots_adjust(
        left=0.115,
        right=0.985,
        top=1.0 - 1.85 / height,
        bottom=0.55 / height,
        wspace=0.56,
        hspace=0.28,
    )
    fig.text(
        0.02,
        1.0 - 0.36 / height,
        title,
        color="#f1f5fb",
        fontsize=19,
        fontweight="bold",
        fontfamily="DejaVu Sans",
        va="center",
    )
    fig.text(
        0.02,
        1.0 - 0.74 / height,
        f"{meta['started'][:19].replace('T', '  ')}   /   CPU {meta['parameters']['cpu']}   /   Sorted slowest (top) to fastest (bottom)   /   Log scale, ms",
        color="#a9bed6",
        fontsize=10,
        fontfamily="DejaVu Sans",
        va="center",
    )
    add_mode_legend(fig, 1.0 - 1.02 / height)

    flat_axes = [ax for row_axes in axes for ax in row_axes]
    for idx, name in enumerate(names):
        ax = flat_axes[idx]
        ax.set_facecolor("#0f1a2d")
        entries = []
        for row, phase, values in grid:
            v = values[idx]
            if v is not None and v > 0:
                entries.append((row, phase, v))
        entries.sort(key=lambda item: item[2], reverse=True)
        panel_title = LABELS.get(name, name).replace("\n", " ")
        ax.set_title(
            panel_title,
            color="#f1f5fb",
            fontsize=11.5,
            fontweight="bold",
            fontfamily="DejaVu Sans",
            loc="left",
            pad=8,
        )
        if not entries:
            ax.text(
                0.5,
                0.5,
                "No valid results",
                transform=ax.transAxes,
                ha="center",
                va="center",
                color="#8194ac",
                fontsize=9.5,
                fontfamily="DejaVu Sans",
            )
            ax.set_xticks([])
            ax.set_yticks([])
            for spine in ax.spines.values():
                spine.set_color("#22324c")
            continue

        ys = list(range(len(entries)))
        vals = [v for _, _, v in entries]
        min_v = min(vals)
        max_v = max(vals)
        left_lim = min_v * 0.45
        right_lim = max_v * 5.2
        ax.set_xscale("log")
        ax.set_xlim(left_lim, right_lim)
        ax.set_ylim(len(entries) - 0.4, -0.6)
        ax.grid(axis="x", color="#22324c", linestyle="--", linewidth=0.6, alpha=0.8)
        ax.set_axisbelow(True)

        for y, (row, phase, v) in zip(ys, entries):
            is_pyrs = row["key"].startswith("pyrs")
            if is_pyrs:
                ax.axhspan(y - 0.44, y + 0.44, color="#19344c", zorder=0)
            ax.barh(
                y,
                v - left_lim,
                left=left_lim,
                height=0.68,
                color=bar_color(row, phase),
                edgecolor="#70efd0" if is_pyrs else "none",
                linewidth=1.5 if is_pyrs else 0,
                zorder=2,
            )
            ax.text(
                v * 1.12,
                y,
                format_ms(v),
                va="center",
                ha="left",
                color="#70efd0" if is_pyrs else "#e4eefb",
                fontsize=8.2,
                fontweight="bold" if is_pyrs or y == len(entries) - 1 else "normal",
                fontfamily="DejaVu Sans",
                zorder=3,
            )

        ax.set_yticks(ys)
        ax.set_yticklabels(
            [runtime_tag(row, phase) for row, phase, _ in entries],
            fontsize=8.2,
            fontfamily="DejaVu Sans",
        )
        for tick, (row, _, _) in zip(ax.get_yticklabels(), entries):
            if row["key"].startswith("pyrs"):
                tick.set_color("#70efd0")
                tick.set_fontweight("bold")
            else:
                tick.set_color("#d4e1f2")
        ax.tick_params(axis="x", colors="#93aac5", labelsize=8)
        ax.tick_params(axis="y", length=0, pad=5)
        for spine in ("top", "right"):
            ax.spines[spine].set_visible(False)
        for spine in ("left", "bottom"):
            ax.spines[spine].set_color("#2a3d5a")

    for ax in flat_axes[len(names) :]:
        ax.set_visible(False)

    fig.text(
        0.02,
        0.18 / height,
        "Each subplot ranks runtimes from slowest (worst, top) to fastest (best, bottom). JIT cold and warm phases are shown separately.",
        color="#a9bed6",
        fontsize=9,
        fontfamily="DejaVu Sans",
        va="center",
    )
    fig.savefig(path, dpi=150, facecolor=fig.get_facecolor())
    plt.close(fig)


def overall_ranking_chart(rows, meta, path, title):
    names, grid = matrix(rows)
    best = [
        min(
            (xs[i] for _, phase, xs in grid if phase == "warm" and xs[i] is not None),
            default=None,
        )
        for i in range(len(names))
    ]
    # Only compare overall scores when every runtime completed the same tests.
    entries = []
    total = len(names)
    for row, phase, values in grid:
        if phase != "warm" or any(v is None or v <= 0 for v in values):
            continue
        ratios = [v / best[i] for i, v in enumerate(values)]
        gmean = math.exp(sum(math.log(r) for r in ratios) / len(ratios))
        entries.append((row, phase, gmean, total))
    if not entries:
        # A JIT-only selection may have completed entirely in the VM.
        # Always replace the previous chart when regenerating an archive.
        fig = plt.figure(figsize=(10, 2.5), facecolor="#0b1321")
        fig.text(0.04, 0.68, title, fontsize=18, color="#f1f5fb")
        fig.text(
            0.04,
            0.32,
            "No complete warm series. See report.md for partial results and VM fallback.",
            fontsize=11,
            color="#a9bed6",
        )
        fig.savefig(path, dpi=155, facecolor=fig.get_facecolor())
        plt.close(fig)
        return
    entries.sort(key=lambda item: item[2], reverse=True)

    height = max(5.2, 2.3 + len(entries) * 0.42)
    width = 12.5
    fig, ax = plt.subplots(figsize=(width, height), facecolor="#0b1321")
    fig.subplots_adjust(
        left=0.23,
        right=0.95,
        top=1.0 - 1.38 / height,
        bottom=0.88 / height,
    )
    ax.set_facecolor("#0f1a2d")

    fig.text(
        0.025,
        1.0 - 0.36 / height,
        title,
        color="#f1f5fb",
        fontsize=18,
        fontweight="bold",
        fontfamily="DejaVu Sans",
        va="center",
    )
    fig.text(
        0.025,
        1.0 - 0.72 / height,
        f"{meta['started'][:19].replace('T', '  ')}   /   CPU {meta['parameters']['cpu']}   /   Geometric mean slowdown vs fastest warm per test (1.0× = fastest)",
        color="#a9bed6",
        fontsize=9.5,
        fontfamily="DejaVu Sans",
        va="center",
    )
    add_mode_legend(fig, 1.0 - 0.96 / height)

    ys = list(range(len(entries)))
    max_g = max(g for _, _, g, _ in entries)
    left_lim = 0.75
    right_lim = max_g * 2.4
    ax.set_xscale("log")
    ax.set_xlim(left_lim, right_lim)
    ax.set_ylim(len(entries) - 0.4, -0.6)
    ax.grid(axis="x", color="#22324c", linestyle="--", linewidth=0.7, alpha=0.85)
    ax.axvline(1.0, color="#70efd0", linestyle=":", linewidth=1.1, alpha=0.8, zorder=1)
    ax.set_axisbelow(True)

    for y, (row, phase, gmean, passed) in zip(ys, entries):
        is_pyrs = row["key"].startswith("pyrs")
        if is_pyrs:
            ax.axhspan(y - 0.44, y + 0.44, color="#19344c", zorder=0)
        ax.barh(
            y,
            gmean - left_lim,
            left=left_lim,
            height=0.68,
            color=bar_color(row, phase),
            edgecolor="#70efd0" if is_pyrs else "none",
            linewidth=1.6 if is_pyrs else 0,
            zorder=2,
        )
        suffix = (
            f" ({passed}/{total} tests)" if passed < total else f" ({passed}/{total})"
        )
        ax.text(
            gmean * 1.08,
            y,
            f"{gmean:.2f}×{suffix}",
            va="center",
            ha="left",
            color="#70efd0" if is_pyrs else "#f1f5fb",
            fontsize=9,
            fontweight="bold" if is_pyrs or y == len(entries) - 1 else "normal",
            fontfamily="DejaVu Sans",
            zorder=3,
        )

    ax.set_yticks(ys)
    ax.set_yticklabels(
        [runtime_tag(row, phase) for row, phase, _, _ in entries],
        fontsize=9.5,
        fontfamily="DejaVu Sans",
    )
    for tick, (row, _, _, _) in zip(ax.get_yticklabels(), entries):
        if row["key"].startswith("pyrs"):
            tick.set_color("#70efd0")
            tick.set_fontweight("bold")
        else:
            tick.set_color("#e2ecf8")
    ax.set_xlabel(
        "Relative time vs fastest warm runtime per benchmark (log scale, lower is faster)",
        color="#b4c6de",
        fontsize=9.5,
        fontfamily="DejaVu Sans",
        labelpad=8,
    )
    ax.tick_params(axis="x", colors="#93aac5", labelsize=9)
    ax.tick_params(axis="y", length=0, pad=7)
    for spine in ("top", "right"):
        ax.spines[spine].set_visible(False)
    for spine in ("left", "bottom"):
        ax.spines[spine].set_color("#2a3d5a")

    fig.text(
        0.025,
        0.16 / height,
        "Only complete warm series are ranked. Partial results are available in the per-test charts.",
        color="#a9bed6",
        fontsize=8.8,
        fontfamily="DejaVu Sans",
        va="center",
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
    python_rows = [r for r in rows if "A" in r["groups"]]
    native_rows = [r for r in rows if "B" in r["groups"] or r["key"] == "hotspot"]
    primary = python_rows or native_rows
    title = "Python runtimes" if python_rows else "Compiled languages"
    ranking_chart(
        primary, meta, folder / "ranking.png", title + "    /    Per-benchmark ranking"
    )
    overall_ranking_chart(
        primary,
        meta,
        folder / "ranking_overall.png",
        title + "    /    Overall ranking",
    )
    images = ["combined.png", "ranking_overall.png", "ranking.png"]
    group_images = []
    if python_rows and native_rows:
        ranking_chart(
            native_rows,
            meta,
            folder / "ranking_native.png",
            "Compiled languages    /    Per-benchmark ranking",
        )
        overall_ranking_chart(
            native_rows,
            meta,
            folder / "ranking_native_overall.png",
            "Compiled languages    /    Overall ranking",
        )
        images.extend(["ranking_native.png", "ranking_native_overall.png"])
    for group, title in zip(
        "ABC", ["Python runtimes", "Compiled languages", "JIT cold and warm"]
    ):
        selected = [r for r in rows if group in r["groups"]]
        if selected:
            chart(selected, meta, folder / f"{group}.png", title)
            images.append(f"{group}.png")
            group_images.append(f"{group}.png")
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
        "![Общий рейтинг от худшего к лучшему](ranking_overall.png)",
        "",
        "![Рейтинг по каждому тесту от худшего к лучшему](ranking.png)",
        "",
        "[CSV](table.csv) · [Окружение](environment.json) · [Все замеры](samples.json)",
        "",
        " · ".join(f"[Группа {image[0]}]({image})" for image in group_images),
        "",
        "## Время запроса, мс",
        "",
        "Меньше лучше. Cold — первый вызов после готовности. Warm — медиана после прогрева. Прочерк означает отсутствие результата. Общий рейтинг включает только прогретые серии с полным покрытием. Покрытие показывает число результатов из выбранных тестов.",
        "",
        "| Реализация | Режим | " + " | ".join(names) + " |",
        "|---|---|" + "---:|" * len(names),
    ]
    if "reference" in meta and any("compatible" in r for r in rows):
        reference = meta["reference"]
        section = [
            "## Совместимость с CPython " + reference["version"],
            "",
            "Проверка результата на выбранных входах до замеров. Успешный возврат из JIT в VM учитывается в совместимости.",
            "",
            "| Вариант py.rs | Совпало | Доля | В рейтингах по тестам |",
            "|---|---:|---:|---:|",
        ]
        for key in dict.fromkeys(r["key"] for r in rows if "compatible" in r):
            series = [r for r in rows if r["key"] == key]
            matched = sum(r["compatible"] for r in series)
            ranked = sum(r["status"] == "ok" for r in series)
            section.append(f"| {key} | {matched}/{len(series)} | {matched / len(series):.1%} | {ranked} |")
        position = lines.index("## Время запроса, мс")
        lines[position:position] = [*section, ""]
    if python_rows and native_rows:
        position = lines.index("## Время запроса, мс")
        lines[position:position] = [
            "[Рейтинг компилируемых языков](ranking_native_overall.png) · [По отдельным тестам](ranking_native.png)",
            "",
        ]
    for row, phase, values in grid:
        lines.append(
            f"| {row['runtime']} | {row['mode']} {phase if any(values) else '—'} ({sum(v is not None for v in values)}/{len(names)}) | "
            + " | ".join(map(number, values))
            + " |"
        )
    lines.extend(
        [
            "",
            "## Сборка",
            "",
            "| Реализация | Область | Время, мс | Размер, КиБ |",
            "|---|---|---:|---:|",
        ]
    )
    seen = set()
    for row in rows:
        if row.get("build_ms") is None:
            continue
        scope = "Весь набор" if row.get("build_scope") == "suite" else row["test"]
        key = (row["runtime"], scope)
        if key in seen:
            continue
        seen.add(key)
        size = number(row["binary_bytes"] / 1024) if row.get("binary_bytes") else "—"
        lines.append(
            f"| {row['runtime']} | {scope} | {number(row['build_ms'])} | {size} |"
        )
    lines += [
        "",
        "## Ресурсы и подготовка",
        "",
        "Все времена в мс. CPU и RSS относятся к процессу за серию. Аллокации измерены отдельно для одного запуска с одним вызовом. Для общей сборки время и размер повторяются в каждой строке. JIT — время компиляции Cranelift, Tracing + Backend у PyPy или счётчик HotSpot за процесс. Пустые метрики не измерены.",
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
    problems = {}
    for row in rows:
        if row["status"] != "ok":
            key = (row["runtime"], row.get("reason", "unknown"))
            problems.setdefault(key, []).append(row["test"])
    for (runtime, reason), tests in problems.items():
        lines.append(f"- **{runtime}** · {', '.join(tests)} — {reason}")
    if not problems:
        lines.append("Все проверки пройдены.")
    lines += [
        "",
        "## Методика",
        "",
        "Время включает обмен одной строкой с отдельным процессом. В коротких тестах заметны накладные расходы ввода-вывода. Старт измерен до READY. Фиксированный прогрев не гарантирует стабилизацию JIT.",
        "Установленная версия PyPy проверяется отдельно от целевой версии py.rs. Версии инструментов, флаги, входы и контрольные суммы записаны в environment.json. Сборка py.rs относится к измерителю VM. Рейтинг Cranelift требует выполненного нативного цикла. Число успешных входов в native_entries, время полного возврата в VM в fallback_ms.",
        "У Go указаны системные счётчики Go Mallocs. У C, C++, Rust и py.rs — вызовы malloc/calloc/realloc через glibc. Эти группы напрямую несопоставимы.",
    ]
    (folder / "report.md").write_text("\n".join(lines) + "\n")
    with zipfile.ZipFile(
        folder / "report.zip", "w", compression=zipfile.ZIP_DEFLATED
    ) as archive:
        for name in [
            *images,
            "table.csv",
            "report.md",
            "environment.json",
            "samples.json",
        ]:
            archive.write(folder / name, name)
    print(folder / "report.md")
