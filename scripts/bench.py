#!/usr/bin/env python3
"""Run deterministic Cortex microbenchmarks and compare with a baseline."""

from __future__ import annotations

import argparse
import json
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BIN = ROOT / "target" / "release" / "cortex"
BASELINE = ROOT / "benchmarks" / "baseline.json"
THRESHOLD = 1.5
# Process-level timings below this floor are dominated by scheduler noise.
NOISE_FLOOR = 0.010
REPEATS = 5
WARMUPS = 1

MODULE_BENCHMARK = """
use lib

set total to 0
for i from 1 to 5000 {
  set total to total + square(i)
}
assert_eq(total, 41679167500)
"""

BENCHMARKS = {
    "arithmetic": """
set total to 0
for i from 1 to 20000 {
  set total to total + i * 2
}
assert_eq(total, 400020000)
""",
    "recursion": """
func fib n {
  if n is less than 2 {
    return n
  }
  return fib(n - 1) + fib(n - 2)
}
assert_eq(fib(22), 17711)
""",
    "strings": """
set text to ""
for i from 1 to 5000 {
  set text to text + "x"
}
assert_eq(len(text), 5000)
""",
    "collections": """
set items to []
for i from 1 to 10000 {
  set items to push(items, i)
}
assert_eq(len(items), 10000)
""",
    "dictionaries": """
set values to {}
for i from 1 to 10000 {
  values[i] = i
}
assert_eq(len(values), 10000)
""",
    "classes": """
class Point:
  func init x:
    me.x = x
  func value:
    return me.x

set total to 0
for i from 1 to 10000 {
  set point to Point(i)
  set total to total + point.value()
}
assert_eq(total, 50005000)
""",
}


def build() -> None:
    subprocess.run(
        ["cargo", "build", "--release", "-p", "cortex-cli", "--bin", "cortex"],
        cwd=ROOT,
        check=True,
    )


def measure_startup() -> float:
    samples = []
    for _ in range(REPEATS):
        started = time.perf_counter()
        subprocess.run(
            [str(BIN), "--version"],
            cwd=ROOT,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
            check=True,
        )
        samples.append(time.perf_counter() - started)
    return statistics.median(samples)


def measure(path: Path, startup: float) -> float:
    for _ in range(WARMUPS):
        subprocess.run(
            [str(BIN), "run", str(path)],
            cwd=ROOT,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
            check=True,
        )
    samples = []
    for _ in range(REPEATS):
        started = time.perf_counter()
        subprocess.run(
            [str(BIN), "run", str(path)],
            cwd=ROOT,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
            check=True,
        )
        samples.append(time.perf_counter() - started)
    return max(0.0, statistics.median(samples) - startup)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--update", action="store_true", help="write the baseline")
    parser.add_argument("--check", action="store_true", help="fail on >1.5x regression")
    args = parser.parse_args()

    build()
    startup = measure_startup()
    print(f"{'startup':14} {startup:.3f}s (excluded from benchmark times)")
    with tempfile.TemporaryDirectory(prefix="cortex-bench-") as directory:
        temp = Path(directory)
        results = {}
        for name, source in BENCHMARKS.items():
            path = temp / f"{name}.cortex"
            path.write_text(source)
            results[name] = round(measure(path, startup), 6)
            print(f"{name:14} {results[name]:.3f}s")

        module_dir = temp / "modules"
        module_dir.mkdir()
        (module_dir / "cortex.toml").write_text('name = "bench"\nentry = "main.cortex"\n')
        (module_dir / "lib.cortex").write_text(
            "func square n {\n  return n * n\n}\n"
        )
        (module_dir / "main.cortex").write_text(MODULE_BENCHMARK)
        results["modules"] = round(measure(module_dir / "main.cortex", startup), 6)
        print(f"{'modules':14} {results['modules']:.3f}s")

    if args.update:
        BASELINE.write_text(json.dumps(results, indent=2, sort_keys=True) + "\n")
        print(f"baseline written to {BASELINE.relative_to(ROOT)}")
        return 0

    if not BASELINE.is_file():
        print("no baseline; run with --update", file=sys.stderr)
        return 1
    baseline = json.loads(BASELINE.read_text())
    failed = False
    for name, seconds in results.items():
        if name not in baseline:
            continue
        limit = baseline[name] * THRESHOLD
        ratio = seconds / baseline[name] if baseline[name] else float("inf")
        slow = seconds > limit and seconds > NOISE_FLOOR
        status = "SLOW" if slow else "ok"
        if seconds <= limit:
            status = "ok"
        elif seconds <= NOISE_FLOOR:
            status = "ok (noise)"
        print(f"{name:14} {seconds:.3f}s  {ratio:.2f}x  {status}")
        failed |= slow
    if args.check and failed:
        print("benchmark regression detected", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
