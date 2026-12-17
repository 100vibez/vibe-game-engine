"""Rehearse release documentation locally. Never contact Pages or create tags."""

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

from docs_package import verify_tree
from release_report import ROOT, digest, git, read, require

STORE = ROOT / "target/docs-rehearsal"


def version_path(store, version):
    require(re.fullmatch(r"\d+\.\d+\.\d+", version), "expected a release version")
    path = store / version
    require(not path.is_symlink(), "invalid version directory")
    return path


def inventory(root):
    verify_tree(root)
    return {p.relative_to(root).as_posix(): digest(p)
            for p in sorted(root.rglob("*")) if p.is_file()}


def validate(root, version, revision):
    for group in ("manual", "handbook"):
        site = root / group
        routes = read(site / "routes.json")
        require(routes and (site / "pagefind/pagefind-entry.json").is_file(), "missing index")
        for row in routes:
            require(row["version"] == version and row["revision"] == revision, "stale route")
            path = site / row["path"]
            require(site.resolve() in path.resolve().parents and path.is_file(), "missing page")
            require(path.with_suffix(".md").is_file(), "missing Markdown")
        require(revision in (site / "llms.txt").read_text(), "stale agent index")
    for name in ("index.html", "api/vibe_engine/index.html", "LICENSE.txt"):
        require((root / name).stat().st_size, f"empty {name}")


def retain(store, source, report, revision):
    require(report["passed"] is True and not report["blocked"] and not report["problems"],
            "release evidence incomplete")
    require(report["revision"] == revision, "stale evidence")
    version = report["version"]
    target = version_path(store, version)
    require(not target.exists(), "version already retained")
    files = inventory(source)
    validate(source, version, revision)
    manifest = dict(version=version, revision=revision, files=files)
    store.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=store) as tmp:
        folder = Path(tmp) / "candidate"
        shutil.copytree(source, folder)
        require(inventory(folder) == files, "files changed during staging")
        (folder / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
        folder.rename(target)
    return digest(target / "manifest.json")


def switch(store, version, checksum):
    root = version_path(store, version)
    manifest = root / "manifest.json"
    require(digest(manifest) == checksum, "unexpected manifest")
    data = read(manifest)
    require(data["version"] == version, "version mismatch")
    files = inventory(root)
    del files["manifest.json"]
    require(data["files"] == files, "candidate changed")
    validate(root, version, data["revision"])
    with tempfile.NamedTemporaryFile(dir=store, mode="w", delete=False) as stream:
        json.dump(dict(version=version, revision=data["revision"], sha256=checksum), stream)
    os.replace(stream.name, store / "stable.json")


def stage(evidence, scope):
    args = [sys.executable, "-B", "scripts/release_report.py", "--strict", "--json",
            "--evidence", str(evidence)]
    if scope:
        args += ["--scope", str(scope)]
    check = subprocess.run(args, cwd=ROOT, capture_output=True, text=True)
    require(check.returncode == 0, check.stderr or "blocked, inspect release_report.py --strict")
    report = json.loads(check.stdout)
    revision = git("rev-parse", "HEAD")
    version = report["version"]
    version_path(STORE, version)
    subprocess.run(["npm", "run", "build"], cwd=ROOT / "tools/docs-site", check=True,
                   env={**os.environ, "DOCS_VERSION": version})
    with tempfile.TemporaryDirectory(dir=ROOT / "target") as tmp:
        build = Path(tmp)
        subprocess.run(["cargo", "doc", "--locked", "--no-deps", "-p", "vibe-engine",
                        "--target-dir", str(build)], cwd=ROOT, check=True)
        source = build / "site"
        shutil.copytree(ROOT / "target/docs-site", source)
        shutil.copytree(build / "doc", source / "api", ignore=shutil.ignore_patterns(".lock"))
        shutil.copyfile(ROOT / "LICENSE", source / "LICENSE.txt")
        require(git("rev-parse", "HEAD") == revision and not git("status", "--porcelain"),
                "checkout changed during build")
        print(version, retain(STORE, source, report, revision))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    create = commands.add_parser("stage")
    create.add_argument("--evidence", type=Path, required=True)
    create.add_argument("--scope", type=Path)
    select = commands.add_parser("switch")
    select.add_argument("version")
    select.add_argument("sha256")
    args = parser.parse_args()
    try:
        if args.command == "stage":
            stage(args.evidence.resolve(), args.scope.resolve() if args.scope else None)
        else:
            switch(STORE, args.version, args.sha256)
    except (ValueError, KeyError, OSError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
