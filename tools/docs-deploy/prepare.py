"""Select successful develop builds and unpack their static assets without credentials."""

from hashlib import sha256
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import time
from zipfile import ZipFile

REPO = "100vibez/vibe-game-engine"
SITES = {"handbook": "dev-next", "manual": "docs-next"}
EXTENSIONS = set(".html .js .css .md .txt .json .png .svg .woff2 .ttf .woff "
                 ".pagefind .pf_fragment .pf_index .pf_meta".split())
HEADERS = """/*
  X-Robots-Tag: noindex
  X-Content-Type-Options: nosniff
/revision.txt
  Cache-Control: no-store
"""


def require(ok, message):
    if not ok:
        raise ValueError(message)


def github(path):
    command = ["gh", "api", f"repos/{REPO}/{path}"]
    return json.loads(subprocess.check_output(command, timeout=40))


def current(sha):
    require(github("commits/develop")["sha"] == sha, "develop advanced, refusing stale build")


def select(workflow, sha):
    query = f"actions/workflows/{workflow}.yml/runs?event=push&branch=develop&head_sha={sha}"
    runs = github(query)["workflow_runs"]
    if not runs or runs[0]["status"] != "completed":
        return None
    run = runs[0]
    require(run["path"] == f".github/workflows/{workflow}.yml"
            and run["event"] == "push" and run["head_branch"] == "develop"
            and run["repository"]["full_name"] == REPO and run["head_sha"] == sha
            and run["conclusion"] == "success", f"invalid or failed {workflow} run")
    return str(run["id"])


def wait_for_checks(sha):
    for _ in range(90):
        current(sha)
        docs = select("docs-preview", sha)
        if docs and select("ci", sha):
            print(f"Verified CI and documentation run {docs} at {sha}")
            return docs
        time.sleep(20)
    raise TimeoutError("checks did not finish in 30 minutes")


def validate_entry(entry):
    name = entry.filename
    path = Path(name)
    require(not path.is_absolute() and path.parts and path.as_posix() == name.rstrip("/")
            and not any(part.startswith(".") for part in path.parts)
            and "\\" not in name and ":" not in name, "unsafe archive path")
    mode = stat.S_IFMT(entry.external_attr >> 16)
    require(mode in (0, stat.S_IFREG, stat.S_IFDIR), "non-regular archive entry")
    require(entry.is_dir() or name == "_headers" or path.suffix in EXTENSIONS,
            "unexpected asset type")


def unpack(root, group, info, sha):
    archive = root / (group + ".zip")
    require(not archive.is_symlink() and archive.stat().st_size < 100_000_000, "invalid ZIP")
    require(info == dict(host=SITES[group] + ".vibe-engine.com", archive=archive.name,
                         sha256=sha256(archive.read_bytes()).hexdigest()), "host or digest mismatch")
    with ZipFile(archive) as z:
        names = z.namelist()
        require(len(set(names)) == len(names) <= 20000, "duplicate or excessive entries")
        require(sum(e.file_size for e in z.infolist()) < 500_000_000, "excessive archive size")
        for entry in z.infolist():
            validate_entry(entry)
        require(z.read("_headers").decode() == HEADERS, "unexpected headers")
        require(z.read("revision.txt").decode().strip() == sha, "mixed revisions")
        require(b"Development" in z.read("index.html"), "missing development label")
        dest = root / group
        dest.mkdir()
        z.extractall(dest)


def verify(root, sha, run):
    expected = {"manual.zip", "handbook.zip", "manifest.json"}
    require({p.name for p in root.iterdir()} == expected
            and all(p.is_file() and not p.is_symlink() for p in root.iterdir()), "unexpected files")
    manifest = json.loads((root / "manifest.json").read_text())
    fields = dict(repository=REPO, event="push", ref="refs/heads/develop", revision=sha,
                  run=run, version="next", environment="docs-next")
    require(all(manifest[k] == v for k, v in fields.items()), "invalid provenance")
    require(manifest["sites"].keys() == SITES.keys(), "unexpected sites")
    for group in SITES:
        unpack(root, group, manifest["sites"][group], sha)


def main():
    sha = os.environ["GITHUB_SHA"]
    require(os.environ["GITHUB_REPOSITORY"] == REPO and os.environ["GITHUB_REF"] == "refs/heads/develop"
            and re.fullmatch("[0-9a-f]{40}", sha), "wrong deployment source")
    run = wait_for_checks(sha)
    root = Path(sys.argv[1])
    subprocess.run(["gh", "run", "download", run, "-R", REPO, "-n", "docs-next",
                    "-D", root], check=True, timeout=180)
    verify(root, sha, run)


if __name__ == "__main__":
    main()
