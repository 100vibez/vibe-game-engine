#!/usr/bin/env python3
"""Reports which dependencies of the workspace are behind their newest version.

Three lists:

- the packages from outside the workspace that depend on `wgpu`. ADR-0016 allows none, so
  that a `wgpu` upgrade waits for no other crate, and the list is empty while the rule holds;
- the direct dependencies of the workspace crates (registry only) that have a newer
  version on crates.io. "breaking" means the newer version is outside the range that
  Cargo.toml allows, so the upgrade changes Cargo.toml and probably code; "compatible"
  means `cargo update` can take it; "held back" means it is allowed by Cargo.toml but
  another dependency pins an older one; "pinned" means Cargo.toml asks for one version;
- the packages of Cargo.lock, direct or not, that `cargo update` would move to a newer
  compatible version, and whether the locked version was yanked.

Nothing is changed: `cargo update` runs with `--dry-run`. The newest versions come from
the sparse index of crates.io. The report is Markdown.

Usage:
    python3 scripts/dependency_report.py                   print the report
    python3 scripts/dependency_report.py --output FILE     write it to FILE
    python3 scripts/dependency_report.py --issue           also write it into the report
                                                           issue on GitHub (needs `gh`)

The weekly workflow `.github/workflows/dependencies.yml` runs it with `--issue`. How the
report is used is in CONTRIBUTING.md, section 8.3.
"""

import argparse
import json
import re
import subprocess
import sys
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from datetime import UTC, datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
INDEX = "https://index.crates.io"
USER_AGENT = "dependency-report-script (python urllib)"
ISSUE_TITLE = "Dependencies: weekly report of versions behind"
ISSUE_LABEL = "area: process"
# GitHub refuses an issue body over 65536 characters.
ISSUE_LIMIT = 60000
UPDATE_LINE = re.compile(r"^\s*Updating (\S+) v(\S+) -> v(\S+)")
UNCHANGED_LINE = re.compile(r"^\s*Unchanged (\S+) v(\S+) \(available: v(\S+)\)")
VERSION = re.compile(r"^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+.*)?$")


def parse_version(text):
    """Returns (major, minor, patch, prerelease) or None for text that is not semver."""
    match = VERSION.match(text)
    if not match:
        return None
    major, minor, patch, pre = match.groups()
    return int(major), int(minor), int(patch), pre


def compat_class(version):
    """The range of versions that a caret requirement on `version` accepts."""
    major, minor, patch, _ = version
    if major > 0:
        return (major,)
    if minor > 0:
        return (0, minor)
    return (0, 0, patch)


def cargo(*args):
    result = subprocess.run(["cargo", *args], cwd=ROOT, capture_output=True, text=True, check=False)
    if result.returncode != 0:
        sys.exit(f"cargo {' '.join(args)} failed:\n{result.stderr}")
    return result


def read_metadata():
    return json.loads(cargo("metadata", "--format-version", "1", "--all-features").stdout)


def outside_wgpu_users(metadata):
    """[(name, version, wgpu version)] of the outside packages that depend on wgpu."""
    packages = {package["id"]: package for package in metadata["packages"]}
    members = set(metadata["workspace_members"])
    users = set()
    for node in metadata["resolve"]["nodes"]:
        if node["id"] in members:
            continue
        package = packages[node["id"]]
        for dep in node["deps"]:
            target = packages[dep["pkg"]]
            if target["name"] == "wgpu":
                users.add((package["name"], package["version"], target["version"]))
    return sorted(users)


def direct_dependencies(metadata):
    """{(name, locked version): {"req", "users", "kinds"}} of the workspace crates."""
    packages = {package["id"]: package for package in metadata["packages"]}
    members = set(metadata["workspace_members"])
    direct = {}
    for node in metadata["resolve"]["nodes"]:
        if node["id"] not in members:
            continue
        member = packages[node["id"]]
        for dep in node["deps"]:
            target = packages[dep["pkg"]]
            if target["source"] is None or not target["source"].startswith("registry+"):
                continue
            declared = [d for d in member["dependencies"] if d["name"] == target["name"]]
            entry = direct.setdefault(
                (target["name"], target["version"]), {"reqs": set(), "users": set(), "kinds": set()}
            )
            entry["reqs"].update(d["req"] for d in declared)
            entry["users"].add(member["name"])
            entry["kinds"].update(k["kind"] or "normal" for k in dep["dep_kinds"])
    return direct


def lock_updates():
    """What `cargo update --dry-run` would change: (updates, names held back)."""
    output = cargo("update", "--dry-run", "--verbose").stderr
    updates, held = [], set()
    for line in output.splitlines():
        if match := UPDATE_LINE.match(line):
            updates.append(match.groups())
        elif match := UNCHANGED_LINE.match(line):
            held.add(match.group(1))
    return updates, held


def index_path(name):
    name = name.lower()
    if len(name) <= 2:
        return f"{len(name)}/{name}"
    if len(name) == 3:
        return f"3/{name[0]}/{name}"
    return f"{name[:2]}/{name[2:4]}/{name}"


def fetch_versions(name):
    """{version text: yanked} of one crate, or None when the index cannot be read."""
    request = urllib.request.Request(
        f"{INDEX}/{index_path(name)}", headers={"User-Agent": USER_AGENT}
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            lines = response.read().decode().splitlines()
    except OSError as error:
        print(f"warning: cannot read the index entry of {name}: {error}", file=sys.stderr)
        return None
    entries = (json.loads(line) for line in lines if line.strip())
    return {entry["vers"]: entry["yanked"] for entry in entries}


def fetch_all(names):
    names = sorted(set(names))
    with ThreadPoolExecutor(max_workers=8) as pool:
        return dict(zip(names, pool.map(fetch_versions, names)))


def releases(versions):
    """The parsed versions that are neither yanked nor prereleases, sorted."""
    parsed = (parse_version(text) for text, yanked in versions.items() if not yanked)
    return sorted(v for v in parsed if v and not v[3])


def classify(locked, latest, reqs, held_back):
    """The kind of upgrade from `locked` to `latest`."""
    if compat_class(latest) != compat_class(locked):
        return "breaking"
    if any(req.startswith("=") for req in reqs):
        return "pinned"
    return "held back" if held_back else "compatible"


def direct_rows(direct, versions, held):
    rows = []
    for (name, locked_text), entry in direct.items():
        locked = parse_version(locked_text)
        known = versions.get(name)
        if locked is None or not known or not releases(known):
            continue
        latest = releases(known)[-1]
        if latest[:3] <= locked[:3]:
            continue
        behind = {compat_class(v) for v in releases(known) if v[:3] > locked[:3]}
        behind.discard(compat_class(locked))
        rows.append(
            {
                "name": name,
                "used": locked_text,
                "latest": "{}.{}.{}".format(*latest[:3]),
                "kind": classify(locked, latest, entry["reqs"], name in held),
                "steps": len(behind),
                "reqs": ", ".join(sorted(entry["reqs"])),
                "users": entry["users"],
                "dev": entry["kinds"] == {"dev"},
            }
        )
    order = {"breaking": 0, "held back": 1, "pinned": 2, "compatible": 3}
    rows.sort(key=lambda r: (order[r["kind"]], -r["steps"], r["name"]))
    return rows


def users_text(users):
    crates = sorted(u for u in users if u.startswith("vibe-"))
    others = len(users) - len(crates)
    shown = ", ".join(f"`{u}`" for u in crates[:4])
    if len(crates) > 4:
        shown += f" and {len(crates) - 4} more"
    if others:
        noun = "example or tool" if others == 1 else "examples or tools"
        shown += f"{', ' if shown else ''}{others} {noun}"
    return shown


def wgpu_section(users):
    lines = ["## Packages from outside the workspace that depend on wgpu", ""]
    if not users:
        return lines + ["None: only crates of the workspace depend on `wgpu` (ADR-0016).", ""]
    noun, verb = ("package", "depends") if len(users) == 1 else ("packages", "depend")
    lines += [
        (
            f"{len(users)} {noun} from outside the workspace {verb} on `wgpu`, and ADR-0016 allows "
            "none: a `wgpu` upgrade would wait for their releases. Bring their GPU part into the "
            "workspace, or remove them (CONTRIBUTING.md, section 8.3)."
        ),
        "",
        "| Package | Version | `wgpu` |",
        "|---|---|---|",
    ]
    lines += [f"| `{name}` | {version} | {wgpu} |" for name, version, wgpu in users]
    return lines + [""]


def direct_section(rows, checked):
    lines = ["## Direct dependencies with a newer version", ""]
    if not rows:
        return lines + [f"None: all {checked} direct dependencies are at their newest version.", ""]
    lines += [
        (
            f"{len(rows)} of the {checked} direct dependencies have a newer version. Kind: "
            "**breaking** is outside the range of Cargo.toml (Cargo.toml and probably code change); "
            "**held back** is inside it, but another dependency pins an older version; **pinned** "
            "is excluded by an `=` requirement; **compatible** comes with `cargo update`. "
            '"Breaking releases" counts the semver-incompatible releases between the used and '
            "the newest version."
        ),
        "",
        "| Crate | Used | Latest | Kind | Breaking releases | Cargo.toml | Used by |",
        "|---|---|---|---|---|---|---|",
    ]
    for r in rows:
        dev = " (dev)" if r["dev"] else ""
        lines.append(
            f"| `{r['name']}`{dev} | {r['used']} | {r['latest']} | {r['kind']} | {r['steps']} "
            f"| `{r['reqs']}` | {users_text(r['users'])} |"
        )
    return lines + [""]


def lock_section(updates, versions):
    lines = ["## Compatible updates of Cargo.lock", ""]
    if not updates:
        return lines + ["None: `cargo update` would change nothing.", ""]
    yanked = [name for name, old, _ in updates if (versions.get(name) or {}).get(old)]
    lines += [
        f"`cargo update` would update {len(updates)} packages"
        + (f", {len(yanked)} of them from a yanked version." if yanked else "."),
        "",
        "| Package | Locked | Update | Locked version yanked |",
        "|---|---|---|---|",
    ]
    for name, old, new in updates:
        mark = "yes" if (versions.get(name) or {}).get(old) else ""
        lines.append(f"| `{name}` | {old} | {new} | {mark} |")
    return lines + [""]


def build_report():
    resolved = read_metadata()
    direct = direct_dependencies(resolved)
    updates, held = lock_updates()
    versions = fetch_all([name for name, _ in direct] + [name for name, _, _ in updates])
    rows = direct_rows(direct, versions, held)
    commit = subprocess.run(
        ["git", "rev-parse", "--short", "HEAD"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    ).stdout.strip()
    date = datetime.now(UTC).strftime("%Y-%m-%d")
    header = [
        (
            f"Written by `scripts/dependency_report.py` on {date}, at commit `{commit or 'unknown'}`. "
            "The weekly workflow `.github/workflows/dependencies.yml` replaces this text; how it is "
            "used to plan upgrades is in CONTRIBUTING.md, section 8.3."
        ),
        "",
    ]
    return "\n".join(
        header
        + wgpu_section(outside_wgpu_users(resolved))
        + direct_section(rows, len({name for name, _ in direct}))
        + lock_section(updates, versions)
    )


def gh(*args, stdin=None):
    result = subprocess.run(
        ["gh", *args], cwd=ROOT, input=stdin, capture_output=True, text=True, check=False
    )
    if result.returncode != 0:
        sys.exit(f"gh {' '.join(args[:2])} failed:\n{result.stderr}")
    return result.stdout


def publish(report):
    """Writes the report into the open report issue, or opens it."""
    if len(report) > ISSUE_LIMIT:
        cut = report.rfind("\n", 0, ISSUE_LIMIT)
        report = report[:cut] + "\n\nThe report is cut here; the job summary has all of it.\n"
    body = json.dumps({"body": report + "\n<!-- session -->\n"})
    issues = json.loads(
        gh(
            "api",
            "--method",
            "GET",
            "repos/{owner}/{repo}/issues",
            "-f",
            "state=open",
            "-f",
            f"labels={ISSUE_LABEL}",
            "-f",
            "per_page=100",
        )
    )
    found = [i["number"] for i in issues if i["title"] == ISSUE_TITLE and "pull_request" not in i]
    if found:
        gh(
            "api",
            "--method",
            "PATCH",
            f"repos/{{owner}}/{{repo}}/issues/{found[0]}",
            "--input",
            "-",
            stdin=body,
        )
        print(f"Updated issue #{found[0]}.", file=sys.stderr)
        return
    data = json.loads(body) | {"title": ISSUE_TITLE, "labels": [ISSUE_LABEL]}
    created = json.loads(
        gh(
            "api",
            "--method",
            "POST",
            "repos/{owner}/{repo}/issues",
            "--input",
            "-",
            stdin=json.dumps(data),
        )
    )
    print(f"Opened issue #{created['number']}.", file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--output", type=Path, help="write the report to this file")
    parser.add_argument(
        "--issue", action="store_true", help="write the report into the GitHub issue"
    )
    args = parser.parse_args()
    report = build_report()
    if args.output:
        args.output.write_text(report)
    else:
        print(report)
    if args.issue:
        publish(report)


if __name__ == "__main__":
    main()
