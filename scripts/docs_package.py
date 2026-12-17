"""Stage the next documentation candidate with compatibility links."""

import json
from html import escape
import os
from pathlib import Path
import posixpath
import re
import shutil
import subprocess
import tempfile

from check_book import Page
from docs_api import connect_api, validate

TARGET = Path(__file__).resolve().parents[1] / "target"
GROUPS = ("manual", "handbook")


def verify_tree(root):
    allowed = {".html", ".js", ".css", ".md", ".txt", ".json", ".png", ".svg", ".woff2",
               ".ttf", ".pagefind", ".pf_fragment", ".pf_index", ".pf_meta", ".woff"}
    for path in root.rglob("*"):
        if path.is_file() and path.name != ".lock" and path.suffix not in allowed:
            raise ValueError(f"unexpected publication input {path}")
        if path.is_symlink() or (path.name.startswith(".") and path.name != ".lock") or path.suffix in {".pem", ".key", ".env"}:
            raise ValueError(f"unexpected publication input {path}")


def routes(site, revision):
    paths = {}
    for group in GROUPS:
        root = site / group
        for file in ("index.html", "llms.txt", "pagefind/pagefind-entry.json"):
            if not (root / file).stat().st_size:
                raise ValueError(f"empty {file}")
        for row in json.loads((root / "routes.json").read_text()):
            path = row["path"]
            if row["revision"] != revision or row["version"] != "next":
                raise ValueError(f"wrong build for {path}")
            if not re.fullmatch(r"[a-zA-Z0-9._/-]+\.html", path) or ".." in path or path.startswith("/"):
                raise ValueError(f"invalid route {path}")
            if not (root / path).is_file():
                raise ValueError(f"missing route {path}")
            if path == "index.html":
                continue
            if path in paths:
                raise ValueError(f"ambiguous route {path}")
            paths[path] = f"next/{group}/{path}"
    return paths


def redirect(output, old, destination):
    relative = posixpath.relpath(destination, posixpath.dirname(old) or ".")
    target = output / old
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(
        '<!doctype html><html lang="en"><meta charset="utf-8"><title>Page moved</title>'
        f'<a href="{escape(relative)}">Continue to the documentation</a>'
        '<script>location.replace(document.querySelector("a").href+location.search+location.hash)'
        '</script></html>', encoding="utf-8")


def migrate(book, output, paths):
    paths.update({"index.html": "next/manual/introduction.html", "toc.html": "next/index.html"})
    for page in book.rglob("*.html"):
        old = page.relative_to(book).as_posix()
        if old in {"404.html", "print.html"}:
            continue
        if old not in paths:
            raise ValueError(f"unmapped page {old}")
        destination = paths[old]
        headings = set(re.findall(r'class="header" href="#([^"]+)', page.read_text()))
        missing = headings - Page(output / destination).ids
        if missing:
            raise ValueError(f"missing headings on {old} {sorted(missing)}")
        redirect(output, old, destination)
    (output / "print.html").write_text(
        '<!doctype html><html lang="en"><title>Print a chapter</title>'
        '<p>The combined print edition has retired. Open a chapter in the '
        '<a href="next/index.html">documentation</a> and print it from the browser.</p></html>')
    (output / "404.html").write_text(
        '<!doctype html><html lang="en"><title>Page unavailable</title>'
        '<a href="/vibe-game-engine/next/index.html">Find a guide or engineering record</a></html>')


def stage(target, output, revision):
    site = target / "docs-site"
    api = target / "doc"
    verify_tree(site)
    verify_tree(api)
    paths = routes(site, revision)
    if not (api / "vibe_engine/index.html").is_file() or not (target / "book/index.html").is_file():
        raise ValueError("build rustdoc and the existing book first")
    version = output / "next"
    version.mkdir()
    for group in GROUPS:
        shutil.copytree(site / group, version / group)
    shutil.copyfile(site / "index.html", version / "index.html")
    shutil.copytree(api, version / "api", ignore=shutil.ignore_patterns(".lock"))
    connect_api(version)
    validate(version)
    migrate(target / "book", output, paths)
    (output / "revision.txt").write_text(revision + "\n")


def main():
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    with tempfile.TemporaryDirectory(dir=TARGET) as tmp:
        output = Path(tmp) / "candidate"
        output.mkdir()
        stage(TARGET, output, revision)
        pages = TARGET / "pages"
        if pages.exists():
            shutil.rmtree(pages)
        os.replace(output, pages)
    print(f"Staged {revision} in {pages}")


if __name__ == "__main__":
    main()
