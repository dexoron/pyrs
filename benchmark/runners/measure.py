import os
import re
import select
import signal
import subprocess as sp
import time
from statistics import median, pstdev

clock = time.perf_counter_ns


def validate(cmd, env, case):
    result = sp.run(
        cmd, env=env, input=f"{case['n']}\n", capture_output=True,
        text=True, timeout=30, check=True,
    )
    if result.stdout.splitlines() != ["READY", case["expected"]]:
        raise ValueError(f"wrong output: {result.stdout!r} expected {case['expected']!r}")
    return case["expected"]


def metric(log, key):
    match = re.search(r"^" + key + r" (\d+)$", log, re.MULTILINE)
    return int(match[1]) if match else None


def measure(cmd, env, case, cpu, warm, runs, log):
    # One request at a time. Every response is consumed, including warm-ups.
    rss = log.with_suffix(".rss")
    with log.open("wb") as errors:
        start = clock()
        proc = sp.Popen(
            ["taskset", "-c", str(cpu), "/usr/bin/time", "-o", rss, "-f", "%M", *cmd],
            stdin=sp.PIPE,
            stdout=sp.PIPE,
            stderr=errors,
            env=env,
            start_new_session=True,
            bufsize=0,
        )

        def receive():
            if not select.select([proc.stdout], [], [], 25)[0]:
                raise TimeoutError("no response in 25 seconds")
            data = proc.stdout.readline()
            if not data:
                raise RuntimeError("worker exited early")
            return data.decode().rstrip("\r\n")

        try:
            ready = receive()
            startup = clock() - start
            if ready != "READY":
                raise ValueError(f"unexpected greeting {ready!r}")
            payload = f"{case['n']}\n".encode()
            samples = []
            for _ in range(1 + warm + runs):
                before = clock()
                proc.stdin.write(payload)
                value = receive()
                samples.append(clock() - before)
                if value != case["expected"]:
                    raise ValueError(
                        f"wrong output: {value!r} expected {case['expected']}"
                    )
            proc.stdin.close()
            deadline = time.monotonic() + 15
            while True:
                pid, status, usage = os.wait4(proc.pid, os.WNOHANG)
                if pid:
                    proc.returncode = os.waitstatus_to_exitcode(status)
                    break
                if time.monotonic() > deadline:
                    raise TimeoutError("worker did not exit")
                time.sleep(0.001)
            elapsed = clock() - start
            if proc.returncode:
                raise RuntimeError(f"exit {proc.returncode}")
        finally:
            if proc.returncode is None:
                try:
                    os.killpg(proc.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                proc.wait()
            proc.stdin.close()
            proc.stdout.close()
    raw = log.read_text(errors="replace")
    jit = metric(raw, "jit_ms")
    tracing = re.findall(r"^(?:Tracing|Backend):\s+\d+\s+([0-9.]+)", raw, re.MULTILINE)
    if tracing:
        jit = sum(map(float, tracing)) * 1000
    entries = metric(raw, "native_entries")
    native_ns = metric(raw, "jit_ns")
    if native_ns:
        jit = native_ns / 1e6
    series = samples[1 + warm :]
    cpu_ns = (usage.ru_utime + usage.ru_stime) * 1e9
    return {
        "status": "ok",
        "startup_ms": startup / 1e6,
        "cold_ms": samples[0] / 1e6,
        "warmup_ms": sum(samples[1 : 1 + warm]) / 1e6,
        "median_ms": median(series) / 1e6,
        "stdev_ms": pstdev(series) / 1e6,
        "min_ms": min(series) / 1e6,
        "max_ms": max(series) / 1e6,
        "cpu_pct": cpu_ns * 100 / elapsed,
        "cpu_ms": cpu_ns / 1e6,
        "peak_kib": int(rss.read_text().strip()),
        "jit_ms": jit,
        "native_entries": entries,
        "samples_ns": samples,
    }


def allocations(cmd, env, case, cpu, lib, key):
    # Deliberately separate from timing. Use one whole process, one invocation.
    if key != "go":
        cmd = ["env", f"LD_PRELOAD={lib}", *cmd]
    p = sp.run(
        ["taskset", "-c", str(cpu), *cmd],
        input=str(case["n"]) + "\n",
        env=env,
        capture_output=True,
        text=True,
        timeout=30,
        check=True,
    )
    if p.stdout.splitlines() != ["READY", case["expected"]]:
        raise ValueError("allocation probe output mismatch")
    kind = "go_mallocs" if key == "go" else "libc_calls"
    return {"allocations": metric(p.stderr, kind), "allocation_kind": kind}
