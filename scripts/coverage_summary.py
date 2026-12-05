#!/usr/bin/env python3
"""Prints the line coverage of each crate from a report of `cargo llvm-cov`.

Usage:
    cargo llvm-cov --workspace --all-features --json --summary-only --output-path cov.json
    python3 scripts/coverage_summary.py cov.json

The output is a Markdown table: one row per crate, examples and tools, and a total. A line
counts as covered when a test ran it; that does not say that a test checks what it does.
"""

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def group_of(filename):
    """The crate of a source file, or its top folder outside `crates/`."""
    try:
        parts = Path(filename).resolve().relative_to(ROOT).parts
    except ValueError:
        return None
    return parts[1] if parts[0] == "crates" and len(parts) > 1 else parts[0]


def lines_by_group(report):
    """The lines and the covered lines of each group of files."""
    groups = {}
    for export in report["data"]:
        for file in export["files"]:
            group = group_of(file["filename"])
            if group is None:
                continue
            lines = file["summary"]["lines"]
            count, covered = groups.get(group, (0, 0))
            groups[group] = (count + lines["count"], covered + lines["covered"])
    return groups


def row(name, count, covered):
    percent = 100.0 * covered / count if count else 0.0
    return f"| {name} | {count} | {covered} | {percent:.1f}% |"


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    report = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
    groups = lines_by_group(report)
    print("| Crate | Lines | Covered | Coverage |")
    print("|---|---|---|---|")
    for name in sorted(groups):
        print(row(f"`{name}`", *groups[name]))
    totals = [sum(values) for values in zip(*groups.values())] or [0, 0]
    print(row("**Total**", *totals))


if __name__ == "__main__":
    main()
