#!/usr/bin/env python3
"""Checks the code limits of CONTRIBUTING.md against a baseline (a ratchet).

The limits are: a file has at most 500 lines, a function at most 50 lines, blocks are
nested at most 4 deep, and `.unwrap()` is not used outside tests. Code written before the
limits were checked breaks them, so the violations of each file are recorded in
`scripts/code_standards_baseline.json`. The check fails when

- a file has more violations of a rule than its baseline, or fewer (the baseline is then
  out of date and `--update` lowers it);
- a file over 500 lines is longer than its baseline, or a file in the baseline is no
  longer over 500 lines;
- with `--base-ref`, the baseline is larger anywhere than the baseline of that git ref.

It also holds the border of ADR-0012: the ECS library is named in one module of `vibe-core`
and in the manifest of that crate. The lines of any other file that name it are counted as
the rule `ecs_library`, with the same baseline.

Usage:
    python3 scripts/code_standards.py                  check
    python3 scripts/code_standards.py --update         write the baseline from the code
    python3 scripts/code_standards.py --base-ref REF   also compare with the baseline of REF

The thresholds of the clippy lints are in `scripts/code_standards/clippy.toml`. That file is
read by this script only: in the root of the repository it would turn the nesting lint on
for every clippy run.
"""

import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASELINE = "scripts/code_standards_baseline.json"
CLIPPY_CONFIG = "scripts/code_standards"
MAX_FILE_LINES = 500
FILE_LINES = "file_lines"
ECS_LIBRARY = "ecs_library"
ECS_LIBRARY_NAME = "bevy_ecs"
ECS_LIBRARY_HOMES = ("crates/vibe-core/src/ecs/", "crates/vibe-core/Cargo.toml")
LINTS = {
    "clippy::too_many_lines": "function_lines",
    "clippy::excessive_nesting": "nesting",
    "clippy::unwrap_used": "unwrap",
}


def run(command, env=None):
    """Runs a command in the repository and returns its standard output."""
    result = subprocess.run(
        command, cwd=ROOT, env=env, capture_output=True, text=True, check=False
    )
    return result.returncode, result.stdout


def lint_violations():
    """Counts the violations of each clippy lint in each file."""
    command = ["cargo", "clippy", "--workspace", "--all-targets", "--all-features"]
    command += ["--message-format=json", "--"]
    for lint in LINTS:
        command += ["-W", lint]
    env = dict(os.environ, CLIPPY_CONF_DIR=str(ROOT / CLIPPY_CONFIG))
    code, output = run(command, env)
    if code != 0:
        sys.exit("code_standards: cargo clippy failed; run it to see why")
    seen = set()
    for line in output.splitlines():
        if not line.startswith("{"):
            continue
        message = json.loads(line)
        if message.get("reason") != "compiler-message":
            continue
        diagnostic = message["message"]
        lint = (diagnostic.get("code") or {}).get("code")
        if lint in LINTS and diagnostic["spans"]:
            span = diagnostic["spans"][0]
            seen.add((LINTS[lint], span["file_name"], span["line_start"], span["column_start"]))
    counts = {rule: {} for rule in LINTS.values()}
    for rule, file, _, _ in seen:
        counts[rule][file] = counts[rule].get(file, 0) + 1
    return counts


def long_files():
    """The number of lines of each tracked Rust file over the limit."""
    _, output = run(["git", "ls-files", "*.rs"])
    lengths = {}
    for file in output.split():
        path = ROOT / file
        if not path.is_file():
            continue
        with open(path, encoding="utf-8") as source:
            lines = sum(1 for _ in source)
        if lines > MAX_FILE_LINES:
            lengths[file] = lines
    return lengths


def library_names():
    """The lines of each file, outside its home, that name the ECS library."""
    _, output = run(["git", "ls-files", "crates", "examples"])
    counts = {}
    for file in output.splitlines():
        if not file.endswith((".rs", ".toml")) or file.startswith(ECS_LIBRARY_HOMES):
            continue
        text = (ROOT / file).read_text(encoding="utf-8", errors="replace")
        lines = sum(ECS_LIBRARY_NAME in line for line in text.splitlines())
        if lines:
            counts[file] = lines
    return counts


def measure():
    """Every violation in the code as it is now, in the form of the baseline."""
    current = lint_violations()
    current[FILE_LINES] = long_files()
    current[ECS_LIBRARY] = library_names()
    return {rule: dict(sorted(files.items())) for rule, files in sorted(current.items())}


def compare(current, baseline):
    """The differences between the code and its baseline, as messages."""
    problems = []
    for rule, files in current.items():
        allowed = baseline.get(rule, {})
        for file in sorted(set(files) | set(allowed)):
            now, before = files.get(file, 0), allowed.get(file, 0)
            if now > before:
                problems.append(f"{file}: {rule} is {now}, the baseline allows {before}")
            elif now < before and (rule != FILE_LINES or now == 0):
                problems.append(f"{file}: {rule} fell from {before} to {now}; run --update")
    return problems


def growth(baseline, base):
    """Where `baseline` allows more than `base`, the baseline of the base branch."""
    problems = []
    for rule, files in baseline.items():
        if rule not in base:
            # The base branch does not know the rule, so it has nothing to compare with.
            continue
        for file, value in files.items():
            before = base.get(rule, {}).get(file, 0)
            if value > before:
                problems.append(f"{file}: the baseline of {rule} grew from {before} to {value}")
    return problems


def baseline_of(ref):
    """The baseline file of a git ref, or None when the ref has none."""
    code, output = run(["git", "show", f"{ref}:{BASELINE}"])
    return json.loads(output) if code == 0 else None


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--update", action="store_true", help="write the baseline")
    parser.add_argument("--base-ref", help="a git ref whose baseline must not be exceeded")
    args = parser.parse_args()

    current = measure()
    path = ROOT / BASELINE
    if args.update:
        path.write_text(json.dumps(current, indent=2) + "\n", encoding="utf-8")
    baseline = json.loads(path.read_text(encoding="utf-8")) if path.is_file() else {}
    problems = compare(current, baseline)
    base = baseline_of(args.base_ref) if args.base_ref else None
    if base is not None:
        problems += growth(baseline, base)

    for problem in problems:
        print(problem)
    totals = [f"{len(current[FILE_LINES])} files over {MAX_FILE_LINES} lines"]
    totals += [f"{rule} {sum(current[rule].values())}" for rule in LINTS.values()]
    totals += [f"{ECS_LIBRARY} {sum(current[ECS_LIBRARY].values())}"]
    print("code_standards: " + ", ".join(totals))
    if problems:
        sys.exit(f"code_standards: {len(problems)} problem(s); see CONTRIBUTING.md")


if __name__ == "__main__":
    main()
