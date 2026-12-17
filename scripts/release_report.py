#!/usr/bin/env python3
"""Offline G6 requirement coverage. See devlog/releases/README.md."""

from __future__ import annotations

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

import requirements_index as requirements

ROOT = requirements.REPO
DEFAULT_SCOPE = ROOT / "devlog/releases/1.0/scope.json"
PRIORITY = ["Critical", "High", "Medium", "Low"]
RETIRED = {"Rejected", "Superseded"}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def unique(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, f"duplicate key {key}")
        result[key] = value
    return result


def read(path):
    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique)


def fields(item, names):
    require(isinstance(item, dict) and set(item) == set(names.split()),
            f"expected fields {names}, got {item!r}")


def text(value):
    return isinstance(value, str) and value and value == value.strip()


def digest(path):
    checksum = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            checksum.update(chunk)
    return checksum.hexdigest()


def criterion_count(markdown, key):
    sections = re.split(r"^## (.+)$", markdown, flags=re.MULTILINE)
    bodies = unique(zip(sections[1::2], sections[2::2]))
    criteria = bodies.get("Acceptance criteria", "")
    numbers = re.findall(r"^(\d+)\.[ \t]+\S", criteria, re.MULTILINE)
    require(numbers and numbers == [str(i + 1) for i in range(len(numbers))],
            f"{key} needs sequential, numbered criteria from 1")
    return len(numbers)


def contracts():
    groups, problems = requirements.collect()
    require(not problems, "\n".join(problems))
    result = {}
    seen = set()
    for group in groups.values():
        for path, meta in group:
            key = meta["ID"]
            require(key not in seen, f"duplicate requirement {key}")
            seen.add(key)
            if meta["Status"] in RETIRED:
                continue
            result[key] = dict(priority=meta["Priority"], status=meta["Status"],
                               area=meta["Area"], title=meta["Title"],
                               criteria=criterion_count(path.read_text(encoding="utf-8"), key))
    require(result, "no active requirements")
    return result


def scope_problems(scope, active):
    fields(scope, "version review targets")
    require(text(scope["version"]), "missing version")
    review = scope["review"]
    require(review is None or (text(review) and re.fullmatch(r"#[1-9]\d*", review)),
            "review must be null or a review PR number such as #123")
    targets = scope["targets"]
    require(isinstance(targets, dict), "targets must be an object")
    problems = []
    if not review:
        problems.append("scope awaits review")
    if not targets:
        problems.append("no targets selected")
    for name, target in targets.items():
        fields(target, "os backend features included excluded")
        require(all(text(s) for s in [name, target["os"], target["backend"]]), "invalid target")
        features, included, excluded = target["features"], target["included"], target["excluded"]
        for values in (features, included):
            require(isinstance(values, list) and all(text(s) for s in values)
                    and len(values) == len(set(values)), f"{name} needs a list of unique names")
        require(isinstance(excluded, dict), f"{name} needs an exclusion map")
        require(not set(included).intersection(excluded), f"{name} includes and excludes the same ID")
        unknown = (set(included) | set(excluded)) - active.keys()
        require(not unknown, f"{name} unknown or retired IDs {sorted(unknown)}")
        if not included:
            problems.append(f"{name} has no included requirements")
        for key, reason in excluded.items():
            fields(reason, "reason proof")
            require(all(text(v) for v in reason.values()), f"{name} {key} needs reason and proof")
    return problems


def evidence(path, revision, targets, active):
    """Check one retained result per target, requirement and criterion."""
    if not path:
        return {}
    rows = read(path)
    require(isinstance(rows, list), "evidence must be a list")
    results, hashes = {}, {}
    root = path.resolve().parent
    for row in rows:
        fields(row, "target id criterion revision check result artifact sha256")
        name, key, number = row["target"], row["id"], row["criterion"]
        require(all(text(v) for k, v in row.items() if k != "criterion"), "empty evidence field")
        require(name in targets and key in targets[name]["included"],
                f"evidence outside scope for {name} {key}")
        require(type(number) is int and 1 <= number <= active[key]["criteria"],
                f"{key} invalid criterion {number}")
        index = (name, key, number)
        require(index not in results, f"duplicate evidence {index}")
        require(re.fullmatch("[0-9a-f]{40}", row["revision"]), "invalid commit SHA")
        require(re.fullmatch("[0-9a-f]{64}", row["sha256"]), "invalid artifact SHA-256")
        result = row["result"]
        require(result in {"passed", "failed", "skipped"}, f"unknown result {result}")
        relative = Path(row["artifact"])
        artifact = (root / relative).resolve()
        require(not relative.is_absolute() and root in artifact.parents, "artifact outside bundle")
        if row["revision"] != revision:
            result = "stale"
        elif result == "passed":
            if artifact not in hashes:
                hashes[artifact] = digest(artifact) if artifact.is_file() and artifact.stat().st_size else None
            if hashes[artifact] != row["sha256"]:
                result = "invalid artifact"
        results[index] = result
    return results


def coverage(target, name, key, contract, results):
    if key in target["excluded"]:
        return {"disposition": "excluded", **target["excluded"][key]}
    if key not in target["included"]:
        return {"disposition": "pending", "gaps": ["scope"]}
    checks = {i: results.get((name, key, i), "missing")
              for i in range(1, contract["criteria"] + 1)}
    gaps = [f"{i} {value}" for i, value in checks.items() if value != "passed"]
    if contract["status"] != "Verified":
        gaps.insert(0, "needs Verified")
    return {"disposition": "included", "results": checks, "gaps": gaps}


def report(scope, revision, active, manifest=None, extra=()):
    problems = scope_problems(scope, active) + list(extra)
    targets = scope["targets"]
    results = evidence(manifest, revision, targets, active)
    queue = []
    for key, contract in active.items():
        matrix = {name: coverage(t, name, key, contract, results)
                  for name, t in sorted(targets.items())}
        blocked = not matrix or any(row.get("gaps") for row in matrix.values())
        queue.append(dict(id=key, **contract, targets=matrix, blocked=blocked))
    queue.sort(key=lambda r: (not r["blocked"], PRIORITY.index(r["priority"]),
                              r["status"] == "Verified", r["id"]))
    failures = sum(row["blocked"] for row in queue)
    return dict(version=scope["version"], revision=revision, review=scope["review"],
                targets={k: {f: t[f] for f in ("os", "backend", "features")}
                         for k, t in targets.items()},
                problems=problems, requirements=queue, blocked=failures,
                statuses=dict(Counter(r["status"] for r in queue)),
                passed=not problems and failures == 0)


def print_queue(data):
    print(f'G6 requirement evidence {data["version"]} @ {data["revision"]}')
    print("PASS" if data["passed"] else "BLOCKED", data["blocked"], "requirements with gaps")
    print(", ".join(f"{n} {state}" for state, n in sorted(data["statuses"].items())))
    for problem in data["problems"]:
        print("-", problem)
    for row in data["requirements"]:
        if row["blocked"]:
            print(row["priority"], row["id"], row["status"], row["title"])
            for name, target in row["targets"].items():
                if target.get("gaps"):
                    print("   ", name, ", ".join(target["gaps"]))


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scope", type=Path, default=DEFAULT_SCOPE)
    parser.add_argument("--evidence", type=Path)
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--strict", action="store_true")
    args = parser.parse_args()
    try:
        extra = []
        if git("status", "--porcelain", "--untracked-files=normal"):
            extra.append("use a clean candidate checkout")
        scope = args.scope.resolve()
        if ROOT not in scope.parents or not git("ls-files", "--", str(scope.relative_to(ROOT))):
            extra.append("scope must be tracked in the candidate")
        data = report(read(scope), git("rev-parse", "HEAD"), contracts(), args.evidence, extra)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.error(str(error))
    if args.json:
        print(json.dumps(data, sort_keys=True, indent=2))
    else:
        print_queue(data)
    return int(args.strict and not data["passed"])


if __name__ == "__main__":
    sys.exit(main())
