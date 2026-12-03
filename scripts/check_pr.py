#!/usr/bin/env python3
"""Check a pull request's title, description and commit messages.

Run by .github/workflows/pr-check.yml. Reads:

  PR_TITLE   the pull request title
  PR_BODY    the pull request description
  BASE_SHA   the base commit; commits in BASE_SHA..HEAD_SHA are checked
  HEAD_SHA   the head commit

Rules:

  1. The title is `type(scope): description`.
  2. The description names a requirement (REQ-AREA-NNN) or contains a line
     `No requirement: <reason>`.
  3. The description references the issue the work belongs to, as `Closes #N`,
     `Fixes #N`, `Resolves #N` or `Refs #N`.
  4. Neither the description nor any commit message carries AI attribution.

Exits 1 and prints every problem when a rule is broken.
"""

from __future__ import annotations

import os
import re
import subprocess
import sys

TYPES = ["feat", "fix", "refactor", "docs", "test", "chore"]
TITLE_RE = re.compile(rf"^({'|'.join(TYPES)})\([a-z0-9][a-z0-9-]*\): \S.*$")
REQUIREMENT_RE = re.compile(r"\bREQ-[A-Z]+-\d{3}\b")
EXEMPTION_RE = re.compile(r"^No requirement:[ \t]*\S.*$", re.MULTILINE)
ISSUE_RE = re.compile(r"\b(close[sd]?|fix(e[sd])?|resolve[sd]?|refs?)\s+#\d+\b", re.IGNORECASE)
HTML_COMMENT_RE = re.compile(r"<!--.*?-->", re.DOTALL)
ATTRIBUTION_RES = [
    re.compile(r"co-authored-by:.*\b(claude|anthropic|copilot|openai|chatgpt|gemini|cursor)\b", re.I),
    re.compile(r"generated (with|by) .*\b(claude|copilot|chatgpt|openai|gemini|cursor|ai)\b", re.I),
    re.compile(r"noreply@anthropic\.com", re.I),
    re.compile("\U0001F916"),
]


def check_title(title: str) -> list[str]:
    if TITLE_RE.match(title):
        return []
    return [
        f"title {title!r} is not `type(scope): description` "
        f"(types: {', '.join(TYPES)}; scope in lower case)"
    ]


def check_requirement(body: str) -> list[str]:
    visible = HTML_COMMENT_RE.sub("", body)
    if REQUIREMENT_RE.search(visible) or EXEMPTION_RE.search(visible):
        return []
    return [
        "description names no requirement: add an identifier such as REQ-CORE-001, "
        "or a line `No requirement: <reason>`"
    ]


def check_issue(body: str) -> list[str]:
    if ISSUE_RE.search(HTML_COMMENT_RE.sub("", body)):
        return []
    return [
        "description references no issue: add `Closes #N` for the issue this completes, "
        "or `Refs #N` if the issue stays open"
    ]


def check_attribution(label: str, text: str) -> list[str]:
    for line in text.splitlines():
        if any(pattern.search(line) for pattern in ATTRIBUTION_RES):
            return [f"{label} carries AI attribution: {line.strip()!r}"]
    return []


def commit_messages(base: str, head: str) -> list[tuple[str, str]]:
    log = subprocess.run(
        ["git", "log", "--format=%h%x00%B%x01", f"{base}..{head}"],
        check=True, capture_output=True, text=True,
    ).stdout
    commits = []
    for entry in log.split("\x01"):
        if "\x00" in entry:
            sha, message = entry.strip().split("\x00", 1)
            commits.append((sha, message))
    return commits


def main() -> int:
    title = os.environ.get("PR_TITLE", "")
    body = os.environ.get("PR_BODY", "")
    base = os.environ.get("BASE_SHA", "")
    head = os.environ.get("HEAD_SHA", "")

    problems = check_title(title) + check_requirement(body) + check_issue(body)
    problems += check_attribution("description", body)
    if base and head:
        for sha, message in commit_messages(base, head):
            problems += check_attribution(f"commit {sha}", message)

    for problem in problems:
        print(f"error: {problem}", file=sys.stderr)
    if not problems:
        print("pull request metadata is valid")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
