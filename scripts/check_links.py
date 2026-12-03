#!/usr/bin/env python3
"""Check that relative links in the documentation book point at files that exist.

Checks every Markdown file under docs/ that git tracks. A link is checked when
it is relative (no scheme, not an anchor on the same page). Links inside code
blocks and inline code are ignored. A link that leaves docs/ is reported: the
published book contains only docs/, so such a link is dead on the site.

Run scripts/requirements_index.py first: pages link to the generated index.

Usage: python3 scripts/check_links.py
Exits 1 and lists every dead link when any is found.
"""

from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
DOCS = REPO / "docs"

LINK_RE = re.compile(r"(?<!\!)\[[^\]\n]*\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")
FENCE_RE = re.compile(r"^(```|~~~)")
INLINE_CODE_RE = re.compile(r"`[^`\n]*`")
SCHEME_RE = re.compile(r"^[a-zA-Z][a-zA-Z0-9+.-]*:")


def tracked_markdown() -> list[Path]:
    out = subprocess.run(
        ["git", "ls-files", "docs/*.md", "docs/**/*.md"],
        cwd=REPO, check=True, capture_output=True, text=True,
    ).stdout
    return sorted({REPO / line for line in out.splitlines() if line})


def links(path: Path) -> list[tuple[int, str]]:
    found = []
    in_fence = False
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if FENCE_RE.match(line.strip()):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        for match in LINK_RE.finditer(INLINE_CODE_RE.sub("", line)):
            found.append((number, match.group(1)))
    return found


def problem(source: Path, target: str) -> str | None:
    if not target or target.startswith("#") or SCHEME_RE.match(target):
        return None
    file_part = target.split("#", 1)[0]
    resolved = (source.parent / file_part).resolve()
    if DOCS not in resolved.parents and resolved != DOCS:
        return "leaves docs/, so it is dead on the published site"
    if not resolved.exists():
        return "file does not exist"
    return None


def main() -> int:
    dead = []
    for path in tracked_markdown():
        for number, target in links(path):
            reason = problem(path, target)
            if reason:
                dead.append(f"{path.relative_to(REPO)}:{number}: {target} ({reason})")
    for line in dead:
        print(line, file=sys.stderr)
    if dead:
        print(f"{len(dead)} dead links", file=sys.stderr)
        return 1
    print("all relative links resolve")
    return 0


if __name__ == "__main__":
    sys.exit(main())
