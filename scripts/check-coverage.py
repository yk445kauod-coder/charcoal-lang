#!/usr/bin/env python3
"""Fail when line coverage drops below the production-readiness floor."""
from __future__ import annotations

import collections
import json
import sys

CORE = {
    "cortex-vm": 80.0,
    "cortex-bytecode": 80.0,
    "cortex-syntax": 80.0,
    "cortex-runtime": 80.0,
}
OVERALL = 70.0


def main(path: str) -> int:
    with open(path, encoding="utf-8") as handle:
        data = json.load(handle)["data"][0]["files"]

    totals: dict[str, list[int]] = collections.defaultdict(lambda: [0, 0])
    for entry in data:
        parts = entry["filename"].split("/crates/")
        crate = parts[1].split("/")[0] if len(parts) > 1 else "other"
        lines = entry["summary"]["lines"]
        totals[crate][0] += lines["covered"]
        totals[crate][1] += lines["count"]

    failures = []
    for crate in sorted(totals):
        covered, count = totals[crate]
        percent = covered / count * 100 if count else 100.0
        print(f"{crate:28} {percent:6.2f}% ({covered}/{count})")
        floor = CORE.get(crate)
        if floor is not None and percent < floor:
            failures.append(f"{crate}: {percent:.2f}% < {floor:.0f}%")

    covered = sum(value[0] for value in totals.values())
    count = sum(value[1] for value in totals.values())
    overall = covered / count * 100 if count else 0.0
    print(f"{'TOTAL':28} {overall:6.2f}% ({covered}/{count})")
    if overall < OVERALL:
        failures.append(f"workspace: {overall:.2f}% < {OVERALL:.0f}%")

    if failures:
        print("\ncoverage gate failed:", file=sys.stderr)
        for failure in failures:
            print(f"  - {failure}", file=sys.stderr)
        return 1
    print("coverage gate: clean")
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 2:
        print("usage: check-coverage.py <llvm-cov.json>", file=sys.stderr)
        raise SystemExit(2)
    raise SystemExit(main(sys.argv[1]))
