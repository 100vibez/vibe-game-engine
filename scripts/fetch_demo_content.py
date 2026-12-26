#!/usr/bin/env python3
"""Fetches the CC0 models, materials, sky and sounds of the demo game (G14 of the demo plan).

    python3 scripts/fetch_demo_content.py                  fetch into demo/project/Content/Fetched
    python3 scripts/fetch_demo_content.py --dest DIR       fetch into another folder
    python3 scripts/fetch_demo_content.py --check          only check the files that are there
    python3 scripts/fetch_demo_content.py --credits        write demo/project/CREDITS.md
    python3 scripts/fetch_demo_content.py --check-credits  check that CREDITS.md matches

What is fetched is listed in `fetch_demo_content.json`, next to this script: for each file its
URL, size, SHA-256 and path under the folder, and for each item its author, licence and the
page it comes from. Every item is CC0. About 71 MB are downloaded.

A file that is in place with the right size and SHA-256 is not downloaded again. A download is
refused when it is larger than the manifest says, and kept only when its SHA-256 matches. An
item that comes in a zip archive is downloaded to a temporary folder, checked, and only the
files that the manifest names are unpacked from it, each to the path of the manifest and
checked again; the names inside the archive never choose where a file goes.

Of the folder only the `.vmeta` files are kept in git (ADR-0023, ADR-0189). The engine's loaders read every file of it in
`cargo test -p vibe-demo --test fetched_content -- --ignored`.

Needs only the Python standard library.
"""

import argparse
import hashlib
import http.client
import json
import posixpath
import shutil
import sys
import tempfile
import urllib.error
import urllib.request
from urllib.parse import unquote
import zipfile
from pathlib import Path, PurePosixPath

SCRIPTS = Path(__file__).resolve().parent
ROOT = SCRIPTS.parent
MANIFEST = SCRIPTS / "fetch_demo_content.json"
DEFAULT_DEST = ROOT / "demo" / "project" / "Content" / "Fetched"
CREDITS = ROOT / "demo" / "project" / "CREDITS.md"
CHUNK = 1 << 20
AGENT = "fetch_demo_content"
ATTEMPTS = 3


class FetchError(Exception):
    """A download or an archive that cannot be used; the message says which and why."""


def read_manifest():
    try:
        manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    except (OSError, ValueError) as err:
        sys.exit(f"{MANIFEST} cannot be read: {err}")
    for item in manifest["items"]:
        for entry in item["files"]:
            relative_path(entry["path"])
    return manifest


def relative_path(text):
    """The path of the manifest as a relative path that stays inside the folder."""
    path = PurePosixPath(text)
    bad = path.is_absolute() or "\\" in text or any(p in ("", ".", "..") for p in path.parts)
    if bad or not path.parts:
        sys.exit(f"{MANIFEST.name}: the path {text!r} must be relative and stay in the folder.")
    return path


def target(dest, entry):
    return dest.joinpath(*relative_path(entry["path"]).parts)


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while block := f.read(CHUNK):
            h.update(block)
    return h.hexdigest()


def is_good(path, entry):
    """Whether the file is in place with the size and the SHA-256 of the manifest."""
    if not path.is_file() or path.stat().st_size != entry["size"]:
        return False
    return sha256(path) == entry["sha256"]


def copy_checked(source, out, size, name):
    """Copies at most `size` bytes and returns their SHA-256; more than `size` is an error."""
    h = hashlib.sha256()
    done = 0
    while block := source.read(CHUNK):
        done += len(block)
        if done > size:
            raise FetchError(f"{name} is larger than the {size} bytes of the manifest.")
        h.update(block)
        out.write(block)
    if done != size:
        raise FetchError(f"{name} has {done} bytes, the manifest says {size}.")
    return h.hexdigest()


def write_checked(path, source, entry, name):
    """Writes `source` to `path` through a part file, kept only when size and sum match."""
    path.parent.mkdir(parents=True, exist_ok=True)
    part = path.with_name(path.name + ".part")
    try:
        with open(part, "wb") as out:
            digest = copy_checked(source, out, entry["size"], name)
        if digest != entry["sha256"]:
            raise FetchError(f"{name} has SHA-256 {digest}, the manifest says {entry['sha256']}.")
        part.replace(path)
    finally:
        part.unlink(missing_ok=True)


def download(url, path, entry):
    if not url.startswith("https://"):
        raise FetchError(f"{url} is not an https address.")
    request = urllib.request.Request(url, headers={"User-Agent": AGENT})
    for attempt in range(1, ATTEMPTS + 1):
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                write_checked(path, response, entry, url)
            return
        except (urllib.error.URLError, http.client.HTTPException, OSError) as err:
            if attempt == ATTEMPTS:
                raise FetchError(f"{url} cannot be downloaded: {err}") from err
            print(f"  {url}: {err}; trying again")


def unpack(archive, dest, entries):
    """Unpacks the named members, each to its path in the manifest, checked."""
    try:
        with zipfile.ZipFile(archive) as z:
            for entry in entries:
                member = entry["member"]
                try:
                    info = z.getinfo(member)
                except KeyError:
                    raise FetchError(f"The archive has no file {member}.") from None
                if info.file_size != entry["size"]:
                    raise FetchError(f"{member} in the archive has {info.file_size} bytes, "
                                     f"the manifest says {entry['size']}.")
                with z.open(info) as source:
                    write_checked(target(dest, entry), source, entry, member)
    except (zipfile.BadZipFile, OSError) as err:
        raise FetchError(f"The archive cannot be read: {err}") from err


def fetch_item(item, dest):
    """Fetches the files of an item that are missing or differ. Returns how many."""
    missing = [e for e in item["files"] if not is_good(target(dest, e), e)]
    if not missing:
        return 0
    if "archive" not in item:
        for entry in missing:
            print(f"  {entry['path']} ({entry['size'] / 1e6:.2f} MB)")
            download(entry["url"], target(dest, entry), entry)
        return len(missing)
    archive = item["archive"]
    print(f"  {archive['url']} ({archive['size'] / 1e6:.2f} MB), {len(missing)} of its files")
    with tempfile.TemporaryDirectory(prefix="fetch_demo_content_") as folder:
        path = Path(folder) / "archive.zip"
        download(archive["url"], path, archive)
        unpack(path, dest, missing)
    return len(missing)


def need_space(folder, manifest):
    size = sum(item.get("archive", {}).get("size", 0) + sum(e["size"] for e in item["files"])
               for item in manifest["items"])
    free = shutil.disk_usage(folder).free
    if free < size:
        sys.exit(f"Not enough space in {folder}: {size / 1e6:.0f} MB needed, "
                 f"{free / 1e6:.0f} MB free.")


def fetch(dest):
    manifest = read_manifest()
    dest.mkdir(parents=True, exist_ok=True)
    need_space(dest, manifest)
    fetched = 0
    for item in manifest["items"]:
        print(f"{item['name']} ({item['author']}, {item['licence']})")
        try:
            fetched += fetch_item(item, dest)
        except FetchError as err:
            sys.exit(f"{item['name']}: {err}\nNothing wrong was kept; run the script again.")
    warn_about_coverage(manifest, dest)
    total = sum(len(item["files"]) for item in manifest["items"])
    print(f"Fetched {fetched} files; all {total} files of {dest} match {MANIFEST.name}.")


def check(dest):
    wrong = []
    manifest = read_manifest()
    for item in manifest["items"]:
        for entry in item["files"]:
            path = target(dest, entry)
            if not path.is_file():
                wrong.append(f"missing: {entry['path']}")
            elif not is_good(path, entry):
                wrong.append(f"differs: {entry['path']}")
    if wrong:
        print(f"{len(wrong)} files of {dest} are missing or differ from {MANIFEST.name}:")
        for line in wrong:
            print(f"  {line}")
        print("Run python3 scripts/fetch_demo_content.py to fetch them.")
        sys.exit(1)
    warn_about_coverage(manifest, dest)
    total = sum(len(item["files"]) for item in manifest["items"])
    print(f"All {total} files of {dest} match {MANIFEST.name}.")


def warn_about_coverage(manifest, dest):
    """Inspect only verified relative file names. Never follow a URI to another file."""
    known = {entry["path"]: target(dest, entry)
             for item in manifest["items"] for entry in item["files"]}
    for name, path in known.items():
        if not name.lower().endswith(".gltf"):
            continue
        model = json.loads(path.read_text(encoding="utf-8"))
        for index, material in enumerate(model.get("materials", [])):
            image = base_picture(model, material)
            if not image:
                continue
            relative = posixpath.normpath(posixpath.join(posixpath.dirname(name), unquote(image)))
            if relative not in known:
                continue
            with known[relative].open("rb") as picture:
                if picture.read(3) != b"\xff\xd8\xff":
                    continue
            label = material.get("name") or f"material {index}"
            print(f"Warning: {name}, {label}, {relative}: JPEG supplies no alpha. "
                  "This blended surface can appear opaque. Check the intended coverage "
                  "and use a verified image with alpha, such as an RGBA PNG, if needed.",
                  file=sys.stderr)


def base_picture(model, material):
    """An external base image of a fully covered blend without transmission."""
    pbr = material.get("pbrMetallicRoughness", {})
    glass = material.get("extensions", {}).get("KHR_materials_transmission", {})
    if (material.get("alphaMode") != "BLEND"
            or pbr.get("baseColorFactor", [1] * 4)[3] != 1
            or glass.get("transmissionFactor", 0) > 0):
        return None
    texture = pbr.get("baseColorTexture", {}).get("index")
    if texture is None:
        return None
    image = model["textures"][texture].get("source")
    return model["images"][image].get("uri") if image is not None else None


def folder_of(item):
    """The folder that the files of an item share, for the list of authors."""
    return posixpath.commonpath([str(relative_path(e["path"]).parent) for e in item["files"]])


def credits_text(manifest):
    licences = manifest["licences"]
    lines = [
        "# Credits of the demo content",
        "",
        "The demo game uses the models, materials, sky and sounds below. All of them are in the",
        "public domain under CC0, so no credit is required; the authors are named here with thanks.",
        "`python3 scripts/fetch_demo_content.py` fetches them into `Content/Fetched/`, which is",
        "not kept in git.",
        "",
        "This file is written from `scripts/fetch_demo_content.json` by",
        "`python3 scripts/fetch_demo_content.py --credits`; do not edit it by hand.",
        "",
        "| Content | Author | Licence | Used for | Folder under `Content/Fetched/` |",
        "|---|---|---|---|---|",
    ]
    for item in manifest["items"]:
        licence = licences[item["licence"]]
        author = item["author"] + (f". {item['notice']}" if "notice" in item else "")
        lines.append(f"| [{item['name']}]({item['source']}) | {author} "
                     f"| [{item['licence']}]({licence['url']}) | {item['use']} "
                     f"| `{folder_of(item)}` |")
    return "\n".join(lines) + "\n"


def write_credits():
    CREDITS.write_text(credits_text(read_manifest()), encoding="utf-8")
    print(f"Wrote {CREDITS.relative_to(ROOT)}.")


def check_credits():
    have = CREDITS.read_text(encoding="utf-8") if CREDITS.is_file() else ""
    if have != credits_text(read_manifest()):
        sys.exit(f"{CREDITS.relative_to(ROOT)} does not match {MANIFEST.name}. "
                 "Run python3 scripts/fetch_demo_content.py --credits.")
    print(f"{CREDITS.relative_to(ROOT)} matches {MANIFEST.name}.")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--dest", default=str(DEFAULT_DEST), help="folder to fetch into")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true", help="only check the files in the folder")
    mode.add_argument("--credits", action="store_true", help="write the list of authors")
    mode.add_argument("--check-credits", action="store_true",
                      help="check that the list of authors matches the manifest")
    args = parser.parse_args()
    dest = Path(args.dest).resolve()
    if args.check:
        check(dest)
    elif args.credits:
        write_credits()
    elif args.check_credits:
        check_credits()
    else:
        fetch(dest)


if __name__ == "__main__":
    main()
