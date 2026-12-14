#!/usr/bin/env python3
"""Fetches the base scene of Intel Sponza (REQ-RND-016).

    python3 scripts/fetch_sponza.py                     fetch into external/sponza
    python3 scripts/fetch_sponza.py --dest DIR          fetch into another folder
    python3 scripts/fetch_sponza.py --zip FILE          use an archive that is already here
    python3 scripts/fetch_sponza.py --keep-zip          keep the downloaded archive
    python3 scripts/fetch_sponza.py --check DIR         only check the files in DIR

The archive comes from Intel (main_sponza.zip, about 4 GB). Its size and SHA-256 are checked
before anything is unpacked. Only the files the engine needs are unpacked: the glTF file, its
buffer, the 72 textures it uses, the license and the pictures that come with the scene. Each
of them is checked against `fetch_sponza.sha256`, next to this script. A second run that finds
the files in place downloads nothing.

The viewer, the benchmark and `vibe-reference` find the scene in external/sponza. For another
folder, set VIBE_SPONZA as the script prints.

Green points down in the normal maps of the scene, and glTF says up. The script writes a
`.vmeta` file beside each of them that says so, and the engine reads it (REQ-RND-038). For a
copy of the scene from before, run the script again with the same folder.

The scene is licensed under CC BY 4.0, with the note "For personal use and educational use.
Limited commercial use for marketing and print purposes." (credits_license.txt). It is a test
scene: it is never committed and never shipped with the engine or a game.

Needs only the Python standard library.
"""

import argparse
import hashlib
import json
import shutil
import sys
import urllib.request
import uuid
import zipfile
from pathlib import Path

URL = "https://cdrdv2.intel.com/v1/dl/getContent/830833"
ARCHIVE = "main_sponza.zip"
ARCHIVE_SIZE = 3_987_608_266
ARCHIVE_SHA256 = "b8bb853884ab1566b3beb35666bd09882a4e0dc16661e4684e103792cf0229b9"
FOLDER = "main_sponza"
GLTF = "NewSponza_Main_glTF_003.gltf"
UNPACKED_SIZE = 2_300_000_000
CHUNK = 1 << 20

SCRIPTS = Path(__file__).resolve().parent
ROOT = SCRIPTS.parent
SUMS = SCRIPTS / "fetch_sponza.sha256"
DEFAULT_DEST = ROOT / "external" / "sponza"


def read_sums():
    """Returns {relative path: SHA-256} of the files to unpack."""
    sums = {}
    for line in SUMS.read_text(encoding="utf-8").splitlines():
        if line.strip():
            digest, name = line.split(maxsplit=1)
            sums[name] = digest
    return sums


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while block := f.read(CHUNK):
            h.update(block)
    return h.hexdigest()


def wrong_files(scene, sums):
    """Names of the files in `scene` that are missing or differ from the recorded sums."""
    wrong = []
    for name, digest in sums.items():
        path = scene / name
        if not path.is_file() or sha256(path) != digest:
            wrong.append(name)
    return wrong


def settings_of_maps(scene):
    """Returns {path: text} of the `.vmeta` files of the normal maps that the glTF file uses."""
    gltf = json.loads((scene / GLTF).read_text(encoding="utf-8"))
    uses = [m["normalTexture"]["index"] for m in gltf["materials"] if "normalTexture" in m]
    maps = {gltf["images"][gltf["textures"][index]["source"]]["uri"] for index in uses}
    settings = {}
    for name in sorted(maps):
        meta = {
            "schema_version": 1,
            "guid": str(uuid.uuid5(uuid.NAMESPACE_URL, f"{URL}#{name}")),
            "source_path": name,
            "type": "texture2d",
            "import": {"normal_green": "down"},
        }
        settings[scene / f"{name}.vmeta"] = json.dumps(meta, indent=2)
    return settings


def without_settings(scene):
    """The normal maps of `scene` whose `.vmeta` file is missing or is not the one of this script."""
    settings = settings_of_maps(scene).items()
    return [path for path, text in settings
            if not path.is_file() or path.read_text(encoding="utf-8") != text]


def write_settings(scene):
    missing = without_settings(scene)
    texts = settings_of_maps(scene)
    for path in missing:
        path.write_text(texts[path], encoding="utf-8")
    if missing:
        print(f"Wrote the settings of {len(missing)} normal maps.")


def need_space(folder, size):
    free = shutil.disk_usage(folder).free
    if free < size:
        sys.exit(f"Not enough space in {folder}: {size / 1e9:.1f} GB needed, {free / 1e9:.1f} GB free.")


def download(target):
    """Downloads the archive to `target`, continuing a part that an earlier run left."""
    part = target.with_name(target.name + ".part")
    have = part.stat().st_size if part.exists() else 0
    request = urllib.request.Request(URL, headers={"User-Agent": "fetch_sponza"})
    if have:
        request.add_header("Range", f"bytes={have}-")
    print(f"Downloading {URL}")
    with urllib.request.urlopen(request) as response:
        if have and response.status != 206:
            have = 0
        with open(part, "ab" if have else "wb") as out:
            copy_with_progress(response, out, have)
    part.replace(target)


def copy_with_progress(response, out, done):
    step = ARCHIVE_SIZE // 20
    shown = done // step
    while block := response.read(CHUNK):
        out.write(block)
        done += len(block)
        if done // step > shown:
            shown = done // step
            print(f"  {done / 1e9:.2f} of {ARCHIVE_SIZE / 1e9:.2f} GB", flush=True)


def check_archive(archive):
    size = archive.stat().st_size
    if size != ARCHIVE_SIZE:
        sys.exit(f"{archive} has {size} bytes, expected {ARCHIVE_SIZE}. Delete it and run again.")
    print(f"Checking {archive}")
    digest = sha256(archive)
    if digest != ARCHIVE_SHA256:
        sys.exit(f"{archive} has SHA-256 {digest}, expected {ARCHIVE_SHA256}. Delete it and run again.")


def unpack(archive, dest, sums):
    """Unpacks the recorded files. zipfile checks the CRC of each while reading it."""
    print(f"Unpacking {len(sums)} files into {dest / FOLDER}")
    with zipfile.ZipFile(archive) as z:
        for name in sums:
            target = dest / FOLDER / name
            target.parent.mkdir(parents=True, exist_ok=True)
            with z.open(f"{FOLDER}/{name}") as src, open(target, "wb") as out:
                shutil.copyfileobj(src, out, CHUNK)


def obtain_archive(args, dest):
    """Returns the archive to unpack and whether it is ours to delete afterwards."""
    if args.zip:
        archive = Path(args.zip).resolve()
        if not archive.is_file():
            sys.exit(f"{archive} does not exist.")
        need_space(dest, UNPACKED_SIZE)
        return archive, False
    archive = dest / ARCHIVE
    if not archive.exists():
        need_space(dest, ARCHIVE_SIZE + UNPACKED_SIZE)
        download(archive)
    return archive, not args.keep_zip


def report(scene):
    gltf = scene / GLTF
    if scene.parent == DEFAULT_DEST:
        print("The scene is ready: cargo run --release -p sponza-viewer")
        return
    print("The scene is ready. It is not in the default folder, so set:")
    print(f"export VIBE_SPONZA={gltf}")


def fetch(args):
    sums = read_sums()
    dest = Path(args.dest).resolve()
    dest.mkdir(parents=True, exist_ok=True)
    scene = dest / FOLDER
    if scene.is_dir() and not wrong_files(scene, sums):
        print(f"{scene} is complete; nothing to download.")
        write_settings(scene)
        report(scene)
        return
    archive, delete = obtain_archive(args, dest)
    check_archive(archive)
    unpack(archive, dest, sums)
    wrong = wrong_files(scene, sums)
    if wrong:
        sys.exit(f"{len(wrong)} unpacked files differ from {SUMS.name}, first {wrong[0]}.")
    if delete:
        archive.unlink()
    write_settings(scene)
    report(scene)


def check(folder):
    scene = Path(folder).resolve()
    wrong = wrong_files(scene, read_sums())
    if wrong:
        print(f"{len(wrong)} files are missing or differ, for example:")
        for name in wrong[:10]:
            print(f"  {name}")
        sys.exit(1)
    missing = without_settings(scene)
    if missing:
        print(f"The settings of {len(missing)} normal maps are missing. "
              "Run the script without --check to write them.")
        sys.exit(1)
    print(f"All files of {scene} match {SUMS.name}.")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--dest", default=str(DEFAULT_DEST), help="folder to unpack into")
    parser.add_argument("--zip", help="use this copy of main_sponza.zip instead of downloading")
    parser.add_argument("--keep-zip", action="store_true", help="keep the downloaded archive")
    parser.add_argument("--check", metavar="DIR", help="check the files of a main_sponza folder")
    args = parser.parse_args()
    if args.check:
        check(args.check)
    else:
        fetch(args)


if __name__ == "__main__":
    main()
