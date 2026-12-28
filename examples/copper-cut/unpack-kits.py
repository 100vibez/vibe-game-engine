#!/usr/bin/env python3
"""Unpacks the model kits of the road for this example. The kits are not in the repository.

Usage: python3 examples/copper-cut/unpack-kits.py <folder of the archives> [<folder of the car body>]

The folder has `copper-cut-420.json` and the archives that it names, with those of the car and
of the wheel contacts. They go to `examples/copper-cut/kits`, or to the folder that
`COPPER_KITS` names, each in a folder of its own.
"""

from __future__ import annotations

import hashlib
import json
import os
import shutil
import struct
import sys
import zipfile
from pathlib import Path

MANIFEST = "copper-cut-420.json"
BESIDE = ["gear-2-shared.zip", "cabin-3-shared.zip", "copper-cut-420-contacts.zip"]
BODY = "copper-shell-second"
# What goes over the land once it is unpacked: the greens of its verges and slopes in its
# pictures, since the engine does not read the colours of the corners of a model.
OVERLAY = "terrain-2-overlay.zip"
# The far hills come with a painted sphere of sky around them, which is not drawn: the sky is
# that of the engine. Everything of that file farther from the start than this is left out.
FAR_HILLS = "valley-2/{tier}/backdrop.glb"
END_OF_HILLS = 3600.0


def unpack(archive: Path, digest: str | None, to: Path) -> None:
    """Unpacks one archive into its own folder, after a check of its digest."""
    found = hashlib.sha256(archive.read_bytes()).hexdigest()
    if digest is not None and found != digest:
        sys.exit(f"{archive.name} is not the file that {MANIFEST} names")
    # An overlay has the name of its kit inside, the other archives have not.
    is_overlay = archive.name == OVERLAY
    folder = to if is_overlay else to / archive.name.split(".zip")[0].split("-shared")[0]
    with zipfile.ZipFile(archive) as files:
        for name in files.namelist():
            if not (folder / name).resolve().is_relative_to(folder.resolve()):
                sys.exit(f"{archive.name} has a file outside its folder: {name}")
        files.extractall(folder, [name for name in files.namelist() if name != "SHA256SUMS"])
    print(f"{archive.name}: ready")


def numbers(model: dict, binary: bytes, index: int) -> tuple[int, str, int]:
    """Where an accessor starts in the binary chunk, the letter of its numbers, and its step."""
    accessor = model["accessors"][index]
    view = model["bufferViews"][accessor["bufferView"]]
    letter, size = {5123: ("H", 2), 5125: ("I", 4), 5126: ("f", 12)}[accessor["componentType"]]
    start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
    return start, letter, view.get("byteStride", size)


def leave_out_the_sky(file: Path) -> None:
    """Keeps the triangles of a model that are nearer than the end of the hills."""
    data = file.read_bytes()
    length = struct.unpack_from("<I", data, 12)[0]
    model = json.loads(data[20 : 20 + length])
    binary = bytearray(data[28 + length :])
    for mesh in model["meshes"]:
        for part in mesh["primitives"]:
            start, _, step = numbers(model, binary, part["attributes"]["POSITION"])
            accessor = model["accessors"][part["indices"]]
            first, letter, _ = numbers(model, binary, part["indices"])
            indices = struct.unpack_from(f"<{accessor['count']}{letter}", binary, first)
            far = {
                index
                for index in set(indices)
                if sum(x * x for x in struct.unpack_from("<3f", binary, start + index * step))
                > END_OF_HILLS**2
            }
            corners = [indices[at : at + 3] for at in range(0, len(indices), 3)]
            kept = [index for three in corners if far.isdisjoint(three) for index in three]
            struct.pack_into(f"<{len(kept)}{letter}", binary, first, *kept)
            accessor["count"] = len(kept)
            accessor.pop("min", None)
            accessor.pop("max", None)
    text = json.dumps(model, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    whole = struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(binary))
    whole += struct.pack("<I4s", len(text), b"JSON") + text
    file.write_bytes(whole + struct.pack("<I4s", len(binary), b"BIN\0") + bytes(binary))


def main() -> None:
    """Unpacks every archive and copies the body of the car."""
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    source = Path(sys.argv[1]).expanduser()
    body = Path(sys.argv[2]).expanduser() if len(sys.argv) == 3 else source.parent / BODY
    to = Path(os.environ.get("COPPER_KITS", Path(__file__).resolve().parent / "kits"))
    to.mkdir(parents=True, exist_ok=True)
    digests = json.loads((source / MANIFEST).read_text(encoding="utf-8"))["sha256"]
    for name in [*digests, *BESIDE]:
        unpack(source / name, digests.get(name), to)
    unpack(source / OVERLAY, (source / f"{OVERLAY}.sha256").read_text().split()[0], to)
    for tier in ("mid", "low"):
        leave_out_the_sky(to / FAR_HILLS.format(tier=tier))
        file = f"{tier}/copper-shell-{tier}.glb"
        (to / BODY / tier).mkdir(parents=True, exist_ok=True)
        shutil.copyfile(body / file, to / BODY / file)
    shutil.copyfile(source / MANIFEST, to / MANIFEST)
    print(f"the kits are in {to}")


if __name__ == "__main__":
    main()
