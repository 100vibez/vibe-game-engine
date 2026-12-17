"""Connect the two guides to the API built with cargo doc --no-deps."""

from pathlib import Path
import re

from check_book import errors

# These references come from re-exported types. Dependencies do not ship
# their documentation in this build. Keep their labels as ordinary text.
EXTERNAL = {
    "dispatcher#setting-the-default-subscriber",
    "%60QueryData::Item%60",
    "../message/trait.Message.html",
    "struct.Builder.html#method.from_random_bytes",
}
LINK = re.compile(r'<a href="([^"]+)">((?:<code>)?[^<]+(?:</code>)?)</a>')


def plain_reference(match):
    url, label = match.groups()
    if url in EXTERNAL or re.fullmatch(r"vibe_\w+(?:::\w+)+", url):
        return label
    return match.group()


def connect_api(version: Path):
    api = version / "api"
    for file in api.rglob("*.html"):
        html = file.read_text(encoding="utf-8")
        updated = LINK.sub(plain_reference, html)
        if updated != html:
            file.write_text(updated, encoding="utf-8")
    (api / "index.html").write_text(
        '<!doctype html><html lang="en"><title>Rust API</title>'
        '<h1>Rust API</h1><a href="vibe_engine/index.html">Vibe Engine</a></html>')
    guide = version / "manual/reference/api.html"
    if guide.exists():
        html = guide.read_text(encoding="utf-8")
        link = '<p><a href="../../api/vibe_engine/index.html">Browse the default Rust API</a></p>'
        guide.write_text(html.replace("</h1>", "</h1>" + link, 1), encoding="utf-8")
        with guide.with_suffix(".md").open("a", encoding="utf-8") as raw:
            raw.write("\n[Browse the default Rust API](../../api/vibe_engine/index.html)\n")


def validate(version: Path):
    for problem in errors(version, "/vibe-game-engine/next/"):
        raise ValueError(problem)
