#!/usr/bin/env python3
"""Decide which CI jobs a pull request needs.

Run by the `changes` job in .github/workflows/ci.yml, on the merge commit that
GitHub creates for a pull request. Prints lines for $GITHUB_OUTPUT:

  code=true|false      anything but documentation changed
  doctests=true|false  code changed, or documentation with compiled samples

When in doubt the answer is true, so that a job runs without need rather than
being skipped by mistake.
"""

from __future__ import annotations

import os
import subprocess

# The samples in these files are doctests, see `rendering_guide` in
# crates/vibe-engine/src/lib.rs.
COMPILED_DOCS = ("docs/rendering/",)


def is_documentation(path: str) -> bool:
    return path.endswith(".md") or path.startswith(("docs/", "devlog/"))


def areas(paths: list[str]) -> dict[str, bool]:
    code = not paths or not all(is_documentation(path) for path in paths)
    return {
        "code": code,
        "doctests": code or any(path.startswith(COMPILED_DOCS) for path in paths),
    }


def changed_paths() -> list[str]:
    # The first parent of the merge commit is the target branch. Without rename
    # detection, a moved file counts at its old and its new place.
    output = subprocess.run(
        ["git", "diff", "--name-only", "--no-renames", "-z", "HEAD^1", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    return [path for path in output.split("\0") if path]


def main() -> None:
    # Pushes to develop always run everything.
    is_pull_request = os.environ.get("GITHUB_EVENT_NAME") == "pull_request"
    result = areas(changed_paths() if is_pull_request else [])
    for name, needed in result.items():
        print(f"{name}={str(needed).lower()}")


if __name__ == "__main__":
    main()
