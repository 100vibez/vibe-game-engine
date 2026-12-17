"""Split a verified next package into two Cloudflare development origins."""

from __future__ import annotations

import hashlib
from html import escape
import json
import os
import platform
from pathlib import Path
import posixpath
import re
import shutil
import subprocess
import tempfile
from urllib.parse import urlsplit

from check_book import errors
from docs_package import TARGET, routes, verify_tree

HOSTS = {"manual": "docs-next.vibe-engine.com", "handbook": "dev-next.vibe-engine.com"}
PAGES = "https://100vibez.github.io/vibe-game-engine/next/"
HEADERS = """/*
  X-Robots-Tag: noindex
  X-Content-Type-Options: nosniff
/revision.txt
  Cache-Control: no-store
"""
LINK = re.compile(r'(href="|src="|\]\()([^"\s)]+)')


def relocate(group, path, href):
    """Preserve same-origin links and move sibling references to their own host."""
    if href.startswith(PAGES):
        href = "/" + href[len(PAGES):]
    url = urlsplit(href)
    if url.scheme or url.netloc or not url.path:
        return href
    source = posixpath.dirname("/" + group + "/" + path)
    resolved = posixpath.normpath(posixpath.join(source, url.path))
    collection, _, rest = resolved.lstrip("/").partition("/")
    if collection == "api":
        collection, rest = "manual", "api/" + rest
    if collection not in HOSTS:
        return href
    if collection == group and not href.startswith("/") and not resolved.startswith("/api/"):
        relative = posixpath.normpath(posixpath.join(posixpath.dirname(path), url.path))
        if relative == rest:
            return href
    if collection == group:
        destination = posixpath.relpath(rest or ".", posixpath.dirname(path) or ".")
    else:
        destination = "https://" + HOSTS[collection] + "/" + rest
    return destination + href[len(url.path):]


def rewrite(group, path, content):
    return LINK.sub(lambda m: m[1] + relocate(group, path, m[2]), content)


def decorate(group, path, content, revision):
    other = "handbook" if group == "manual" else "manual"
    label = "Engineering handbook" if group == "manual" else "Game manual"
    canonical = path.removesuffix("index.html") if path.split("/")[-1] == "index.html" else path.removesuffix(".html")
    origin = "https://" + HOSTS[group] + "/"
    metadata = f'<link rel="canonical" href="{origin}{escape(canonical)}">'
    link = f'<a href="https://{HOSTS[other]}/">{label}</a>'
    stamp = "Development · " + revision[:8]
    html = content.replace("</head>", metadata + "</head>", 1)
    html = html.replace("</nav>", link + "</nav>", 1)
    return html.replace(" · next</div>", f" · {stamp}</div>", 1)


def prepare_collection(source, dest, group, revision):
    shutil.copytree(source / group, dest)
    for route in json.loads((dest / "routes.json").read_text()):
        path = route["path"]
        page = dest / path
        raw = page.with_suffix(".md")
        html = rewrite(group, path, page.read_text())
        page.write_text(decorate(group, path, html, revision))
        raw.write_text(rewrite(group, path, raw.read_text()))
    for name in ("llms.txt", "tasks.json", "history.json"):
        file = dest / name
        if not file.exists():
            continue
        data = file.read_text().replace(PAGES + group + "/", "https://" + HOSTS[group] + "/")
        if name == "history.json":
            records = json.loads(data)
            for record in records:
                record["md"] = rewrite(group, record["path"], record["md"])
            data = json.dumps(records, ensure_ascii=False)
        if PAGES in data:
            raise ValueError(f"unconverted Pages URL in {name}")
        file.write_text(data)
    if group == "manual":
        shutil.copytree(source / "api", dest / "api")
        for page in (dest / "api").rglob("*.html"):
            html = page.read_text()
            stamp = f'<p>Development · {revision[:8]}</p>'
            html, count = re.subn(r"<body[^>]*>", lambda m: m[0] + stamp, html, count=1)
            page.write_text(html if count else html.replace("<h1>", stamp + "<h1>", 1))
    (dest / "revision.txt").write_text(revision + "\n")
    (dest / "404.html").write_text(
        '<!doctype html><html lang="en"><title>Page unavailable</title>'
        '<h1>Page unavailable</h1><p>Development · ' + revision[:8] +
        '</p><a href="/">Browse the documentation</a></html>')
    verify_tree(dest)
    (dest / "_headers").write_text(HEADERS)


def archive(root, group):
    folder = root / group
    for issue in errors(folder, "/"):
        raise ValueError(f"{group} {issue}")
    path = Path(shutil.make_archive(str(folder), "zip", folder))
    return dict(host=HOSTS[group], archive=path.name, sha256=hashlib.sha256(path.read_bytes()).hexdigest())


def metadata(revision):
    tools = {"python": platform.python_version()}
    for tool in ("node", "rustdoc", "cargo"):
        tools[tool] = subprocess.check_output([tool, "--version"], text=True).strip()
    return dict(
        repository=os.getenv("GITHUB_REPOSITORY", "100vibez/vibe-game-engine"),
        event=os.getenv("GITHUB_EVENT_NAME", "local"),
        ref=os.getenv("GITHUB_REF", subprocess.check_output(
            ["git", "rev-parse", "--symbolic-full-name", "HEAD"], text=True).strip()),
        run=os.getenv("GITHUB_RUN_ID"), version="next", tools=tools,
        revision=revision, environment="docs-next", sites={},
    )


def package(pages, output, revision):
    if (pages / "revision.txt").read_text().strip() != revision:
        raise ValueError("rebuild the Pages package at the current revision")
    source = pages / "next"
    verify_tree(source)
    routes(source, revision)
    manifest = metadata(revision)
    for group in HOSTS:
        prepare_collection(source, output / group, group, revision)
        manifest["sites"][group] = archive(output, group)
    (output / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")


def main():
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    with tempfile.TemporaryDirectory(dir=TARGET) as tmp:
        staged = Path(tmp) / "workers"
        staged.mkdir()
        package(TARGET / "pages", staged, revision)
        destination = TARGET / "workers"
        if destination.exists():
            shutil.rmtree(destination)
        staged.rename(destination)
    print(f"Staged both development hosts at {revision} in {destination}")


if __name__ == "__main__":
    main()
