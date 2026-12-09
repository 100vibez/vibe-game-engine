#!/usr/bin/env python3
"""Watch a pull request until something on GitHub needs the session that opened it.

A session starts this in the background after it opens a pull request (see CLAUDE.md,
"Waiting for a pull request"). It polls GitHub and exits as soon as there is at least one
event, printing one block per event:

  MERGED / CLOSED           the pull request is finished; the watch is over
  COMMENT                   a new comment on the conversation
  REVIEW                    a new review (approved, changes requested, or with a text)
  LINE_COMMENT              a new comment on a line of the diff
  CHECK_FAILED              a check failed on the newest commit
  CONFLICT                  the branch conflicts with its base

The last line is always `WATCH-END <reason>`. After handling the events, the session
starts the watch again, unless the pull request was merged or closed.

What was reported is kept in `<git common dir>/pr-watch/<number>.json`, so starting again
never reports the same event twice, from any worktree.

Sessions and the maintainer share one GitHub user, so the author cannot tell them apart.
Comments that a session writes end with the marker `<!-- session -->`; they never wake a
watch.

Usage:
  scripts/watch_pr.py <number>               watch until an event (polls every 60 s)
  scripts/watch_pr.py <number> --once        check once, print events, never wait
  scripts/watch_pr.py <number> --baseline    mark everything present as seen, print nothing
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

MARKER = "<!-- session -->"
FIELDS = "number,state,url,headRefOid,mergeable,statusCheckRollup,comments,reviews"
FAILED = {"FAILURE", "ERROR", "TIMED_OUT", "CANCELLED", "ACTION_REQUIRED", "STARTUP_FAILURE"}
MAX_ERRORS = 10
BODY_LIMIT = 1500


def gh_json(*args: str) -> object:
    """Run `gh` and parse its output as JSON."""
    out = subprocess.run(["gh", *args], check=True, capture_output=True, text=True)
    return json.loads(out.stdout)


def fetch(number: int) -> tuple[dict, list[dict]]:
    """The pull request and its comments on lines of the diff."""
    pr = gh_json("pr", "view", str(number), "--json", FIELDS)
    lines = gh_json(
        "api", "--paginate", "--slurp", f"repos/{{owner}}/{{repo}}/pulls/{number}/comments"
    )
    return pr, [c for page in lines for c in page]


def state_path(number: int) -> Path:
    """Where the events already reported for this pull request are kept."""
    out = subprocess.run(
        ["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
        check=True,
        capture_output=True,
        text=True,
    )
    return Path(out.stdout.strip()) / "pr-watch" / f"{number}.json"


def load_seen(path: Path) -> set[str]:
    if not path.exists():
        return set()
    return set(json.loads(path.read_text()))


def save_seen(path: Path, seen: set[str]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(sorted(seen), indent=0))


def short(body: str) -> str:
    body = body.strip()
    return body if len(body) <= BODY_LIMIT else body[:BODY_LIMIT] + " [...]"


def from_session(body: str | None) -> bool:
    return MARKER in (body or "")


def comment_events(pr: dict, lines: list[dict]) -> list[tuple[str, str]]:
    """Comments, reviews and comments on lines that a session did not write."""
    events = []
    for c in pr["comments"]:
        if not from_session(c["body"]):
            text = f"COMMENT {c['url']}\n{short(c['body'])}"
            events.append((f"comment:{c['id']}", text))
    for r in pr["reviews"]:
        if from_session(r["body"]) or (r["state"] == "COMMENTED" and not r["body"].strip()):
            continue
        text = f"REVIEW {r['state']} on PR #{pr['number']}\n{short(r['body'])}"
        events.append((f"review:{r['id']}", text))
    for c in lines:
        if not from_session(c["body"]):
            where = f"{c['path']}:{c.get('line') or c.get('original_line')}"
            text = f"LINE_COMMENT {where} {c['html_url']}\n{short(c['body'])}"
            events.append((f"line:{c['id']}", text))
    return events


def check_events(pr: dict) -> list[tuple[str, str]]:
    """Failed checks and a conflict, each reported once for the newest commit."""
    head = pr["headRefOid"]
    events = []
    for check in pr["statusCheckRollup"] or []:
        name = check.get("name") or check.get("context") or "?"
        result = check.get("conclusion") or check.get("state") or ""
        if result in FAILED:
            link = check.get("detailsUrl") or check.get("targetUrl") or ""
            events.append((f"check:{head}:{name}", f"CHECK_FAILED {name} ({result}) {link}"))
    if pr["mergeable"] == "CONFLICTING":
        events.append((f"conflict:{head}", f"CONFLICT the branch conflicts with its base at {head[:7]}"))
    return events


def poll(number: int, seen: set[str]) -> tuple[list[tuple[str, str]], str | None]:
    """New events, and `merged` or `closed` when the pull request is finished."""
    pr, lines = fetch(number)
    events = [e for e in comment_events(pr, lines) + check_events(pr) if e[0] not in seen]
    end = {"MERGED": "merged", "CLOSED": "closed"}.get(pr["state"])
    if end:
        events.append((f"end:{end}", f"{end.upper()} {pr['url']}"))
    return events, end


def watch(number: int, interval: int, once: bool) -> int:
    path = state_path(number)
    seen = load_seen(path)
    errors = 0
    while True:
        try:
            events, end = poll(number, seen)
            errors = 0
        except (subprocess.CalledProcessError, json.JSONDecodeError, KeyError) as err:
            errors += 1
            print(f"poll failed ({errors}/{MAX_ERRORS}): {err}", file=sys.stderr)
            if errors >= MAX_ERRORS:
                print(f"WATCH-END error: GitHub could not be read {MAX_ERRORS} times in a row")
                return 2
            time.sleep(interval)
            continue
        if events or end or once:
            for _, text in events:
                print(text, end="\n\n")
            save_seen(path, seen | {key for key, _ in events})
            print(f"WATCH-END {end or ('events' if events else 'nothing new')}")
            return 0
        time.sleep(interval)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("number", type=int, help="number of the pull request")
    parser.add_argument("--interval", type=int, default=60, help="seconds between polls")
    parser.add_argument("--once", action="store_true", help="check once and never wait")
    parser.add_argument("--baseline", action="store_true", help="mark all as seen, print nothing")
    args = parser.parse_args()
    if args.baseline:
        events, _ = poll(args.number, set())
        path = state_path(args.number)
        save_seen(path, load_seen(path) | {key for key, _ in events if not key.startswith("end:")})
        return 0
    return watch(args.number, args.interval, args.once)


if __name__ == "__main__":
    sys.exit(main())
