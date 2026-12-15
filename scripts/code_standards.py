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

It also holds the border of ADR-0012, with the same baseline:

- `ecs_library`: the ECS library is named only in the crate `vibe-ecs`. The manifest of that
  crate lists the names that are private to it; a line of any other `.rs` or `.toml` file
  that has one of them is counted.
- `ecs_crate`: only `vibe-core` uses `vibe-ecs`. A line of a file outside the two crates
  and the root manifest that names the crate is counted.
- `ecs_library_shown`: the items of the library that `vibe-ecs` shows as they are
  (`pub use` of the library) are counted, so that their number does not grow unseen.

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
import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASELINE = "scripts/code_standards_baseline.json"
CLIPPY_CONFIG = "scripts/code_standards"
MAX_FILE_LINES = 500
FILE_LINES = "file_lines"
ECS_LIBRARY = "ecs_library"
ECS_CRATE = "ecs_crate"
ECS_LIBRARY_SHOWN = "ecs_library_shown"
ECS_CRATE_HOME = "crates/vibe-ecs/"
ECS_CRATE_NAMES = ("vibe-ecs", "vibe_ecs")
ECS_CRATE_USERS = (ECS_CRATE_HOME, "crates/vibe-core/", "Cargo.toml")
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
            # `vibe-physics-2d` is built from the source of `vibe-physics` and names its files
            # as `crates/vibe-physics-2d/../vibe-physics/src/...`: one file, one name.
            file = os.path.normpath(span["file_name"])
            seen.add((LINTS[lint], file, span["line_start"], span["column_start"]))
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


def private_names():
    """The names that only `vibe-ecs` may use, from the metadata of its manifest."""
    with open(ROOT / ECS_CRATE_HOME / "Cargo.toml", "rb") as manifest:
        package = tomllib.load(manifest)["package"]
    return tuple(package["metadata"]["vibe"]["private-dependencies"])


def lines_that_name(names, homes):
    """The lines of each `.rs` and `.toml` file outside `homes` that have one of `names`."""
    _, output = run(["git", "ls-files", "*.rs", "*.toml"])
    counts = {}
    for file in output.splitlines():
        if file.startswith(homes) or not (ROOT / file).is_file():
            continue
        text = (ROOT / file).read_text(encoding="utf-8", errors="replace")
        lines = sum(any(name in line for name in names) for line in text.splitlines())
        if lines:
            counts[file] = lines
    return counts


def library_items_shown(names):
    """The items of the library that each file of `vibe-ecs` shows with `pub use`."""
    _, output = run(["git", "ls-files", ECS_CRATE_HOME + "src"])
    uses = re.compile(r"\bpub use (?:%s)::([^;]*);" % "|".join(map(re.escape, names)))
    counts = {}
    for file in output.splitlines():
        text = (ROOT / file).read_text(encoding="utf-8", errors="replace")
        items = 0
        for path in uses.findall(text):
            inside = path[path.index("{") + 1 : path.rindex("}")] if "{" in path else path
            items += sum(bool(item.strip()) for item in inside.split(","))
        if items:
            counts[file] = items
    return counts


def measure():
    """Every violation in the code as it is now, in the form of the baseline."""
    current = lint_violations()
    current[FILE_LINES] = long_files()
    names = private_names()
    current[ECS_LIBRARY] = lines_that_name(names, (ECS_CRATE_HOME,))
    current[ECS_CRATE] = lines_that_name(ECS_CRATE_NAMES, ECS_CRATE_USERS)
    current[ECS_LIBRARY_SHOWN] = library_items_shown(names)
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
    for rule in (ECS_LIBRARY, ECS_CRATE, ECS_LIBRARY_SHOWN):
        totals += [f"{rule} {sum(current[rule].values())}"]
    print("code_standards: " + ", ".join(totals))
    if problems:
        sys.exit(f"code_standards: {len(problems)} problem(s); see CONTRIBUTING.md")


if __name__ == "__main__":
    main()
