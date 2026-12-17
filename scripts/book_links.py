"""mdBook preprocessor: keep source links readable on GitHub and in the book."""

from __future__ import annotations

import json
import posixpath
import subprocess
import sys
from urllib.parse import quote

from check_links import FENCE_RE, INLINE_CODE_RE, LINK_RE, REPO


def chapters(items):
    for item in items:
        if isinstance(item, dict) and "Chapter" in item:
            chapter = item["Chapter"]
            if chapter["source_path"]:
                yield chapter
            yield from chapters(chapter["sub_items"])


def destination(source, link, routes, references):
    path, marker, fragment = link.partition("#")
    if not path.endswith(".md") or ":" in path or path.startswith("/"):
        return link
    folder = posixpath.dirname(source)
    target = posixpath.normpath(posixpath.join(folder, path))
    if target in routes:
        # The index preprocessor renames README.md chapters to index.md.
        path = posixpath.relpath(routes[target], folder or ".")
    elif target.startswith("decisions/") or target == "rendering/features.md":
        # These engineering sources deliberately have no page in the book.
        if target not in references:
            raise ValueError(f"{source}: {target} is missing from the current commit")
        path = references[target]
    return path + marker + fragment


def rewrite(text, source, routes, references):
    def replace(match):
        link = match.group(1)
        start = match.start(1) - match.start()
        return (match[0][:start] + destination(source, link, routes, references)
                + match[0][start + len(link):])

    result = []
    fenced = False
    for line in text.splitlines(keepends=True):
        if FENCE_RE.match(line.strip()):
            fenced = not fenced
        elif not fenced:
            # Exclude literal examples. Code in a link label is still a valid link.
            spans = [m.span() for m in INLINE_CODE_RE.finditer(line)]
            line = LINK_RE.sub(lambda m: m[0] if any(a <= m.start() < b for a, b in spans)
                               else replace(m), line)
        result.append(line)
    return "".join(result)


def main():
    if sys.argv[1:2] == ["supports"]:
        return int(sys.argv[2] != "html")
    context, book = json.load(sys.stdin)
    repo = context["config"]["output"]["html"]["git-repository-url"]
    sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=REPO, text=True).strip()
    blob = f"{repo}/blob/{sha}/docs/"
    files = subprocess.check_output(
        ["git", "ls-tree", "-r", "--name-only", sha + ":docs"], cwd=REPO, text=True
    )
    references = {path: blob + quote(path) for path in files.splitlines()}
    pages = list(chapters(book["items"] if "items" in book else book["sections"]))
    routes = {p["source_path"]: p["path"] for p in pages}
    for page in pages:
        page["content"] = rewrite(page["content"], page["source_path"], routes, references)
    json.dump(book, sys.stdout)
    return 0


if __name__ == "__main__":
    sys.exit(main())
