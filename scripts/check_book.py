"""Check href and src targets on disk after mdBook renders the HTML book."""

from __future__ import annotations

import posixpath
import re
import sys
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit

from check_links import REPO


class Page(HTMLParser):
    def __init__(self, path):
        super().__init__()
        self.ids = set()
        self.links = []
        self.feed(path.read_text(encoding="utf-8"))
        self.close()

    def handle_starttag(self, tag, attrs):
        for key, value in attrs:
            if not value:
                continue
            if key == "id" or (tag == "a" and key == "name"):
                self.ids.add(value)
            if key in ("href", "src") and tag != "base":
                self.links.append((self.getpos()[0], value))


def problem(root, pages, source, href, prefix):
    url = urlsplit(href)
    if url.scheme or url.netloc:
        return None
    path = unquote(url.path)
    if path.startswith("/"):
        if not path.startswith(prefix):
            return "outside site prefix"
        path = path[len(prefix):] or "."
    elif path:
        path = posixpath.join(posixpath.dirname(source), path)
    else:
        path = source
    target = posixpath.normpath(path)
    if target == ".." or target.startswith("../") or target.startswith("/"):
        return "outside book"
    if (root / target).is_dir():
        target = posixpath.normpath(posixpath.join(target, "index.html"))
    if target not in pages:
        return None if (root / target).is_file() else "missing file"
    ids = pages[target].ids
    if not url.fragment or url.fragment in ids or unquote(url.fragment) in ids:
        return None
    # rustdoc highlights a source range from the first line through the last.
    lines = re.fullmatch(r"(\d+)-(\d+)", url.fragment)
    if target.startswith("api/src/") and lines and all(line in ids for line in lines.groups()):
        return None
    return "missing anchor"


def errors(root, prefix):
    pages = {p.relative_to(root).as_posix(): Page(p) for p in sorted(root.rglob("*.html"))}
    if "index.html" not in pages:
        yield "missing book index.html"
    for source, page in pages.items():
        for line, href in page.links:
            reason = problem(root, pages, source, href, prefix)
            if reason:
                yield f"{source}:{line}: {href} ({reason})"


def main():
    root = REPO / "target/book"
    # mdBook writes the configured site prefix into the error page.
    error_page = root / "404.html"
    html = error_page.read_text(encoding="utf-8") if error_page.is_file() else ""
    prefix = re.search(r'<base href="([^"]+)"', html)
    problems = list(errors(root, prefix[1] if prefix else "/"))
    if problems:
        print("\n".join(problems), file=sys.stderr)
        return 1
    print("all local links and HTML anchors resolve in the rendered book")
    return 0


if __name__ == "__main__":
    sys.exit(main())
