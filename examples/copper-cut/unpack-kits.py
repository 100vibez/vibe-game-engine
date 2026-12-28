#!/usr/bin/env python3
"""Unpacks the model kits of the road for this example. The kits are not in the repository.

Usage: python3 examples/copper-cut/unpack-kits.py <folder of the archives> [<folder of the car body>]

The folder has `copper-cut-420.json` and the archives that it names, with those of the car and
of the wheel contacts. The folders `copper-shell-second` (the body) and `cabin-4` (the cabin
with the driver) are beside it. The second argument names another folder for the body. All of
them go to `examples/copper-cut/kits`, or to the folder that `COPPER_KITS` names, each in a
folder of its own.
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
BESIDE = ["gear-2-shared.zip", "copper-cut-420-contacts.zip"]
BODY = "copper-shell-second"
CABIN = "cabin-4"
# The body has plain seats of its own, where the cabin is now.
STAND_INS = ("cabin", "cabin_piping")
# What goes over the unpacked kits, with the digests: the greens of the land and of the leaves
# in the pictures, since the engine does not read the colours of the corners of a model, and
# the wet film and the level water of the road.
OVERLAYS = {
    "terrain-2-overlay.zip": "78007a27d87ba784e82026e20ea32bc0f682dd6e359788a0aeff5d8a3b0569be",
    "copper-materials-1.zip": "1345f85f19dd4a0aa11a93af5e0b7c8de3cd2975204030859c585da2919401be",
    # What was added to the scenery, with the longer list of its places.
    "scenery/copper-scenery.zip": (
        "81dfb041de2ee5318561da8022abc59e8f948ab4514006a78009be82fd1fa398"
    ),
}
# The far hills come with a painted sphere of sky around them, which is not drawn: the sky is
# that of the engine. Everything of that file farther from the start than this is left out.
FAR_HILLS = "valley-2/{tier}/backdrop.glb"
END_OF_HILLS = 3600.0


def unpack(archive: Path, digest: str | None, to: Path, is_overlay: bool = False) -> None:
    """Unpacks one archive into its own folder, after a check of its digest."""
    found = hashlib.sha256(archive.read_bytes()).hexdigest()
    if digest is not None and found != digest:
        sys.exit(f"{archive.name} is not the file that this example was made with")
    # An overlay has the names of the kits inside, the other archives have not.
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


def read_model(file: Path) -> tuple[dict, bytearray]:
    """The description and the numbers of a model file."""
    data = file.read_bytes()
    length = struct.unpack_from("<I", data, 12)[0]
    return json.loads(data[20 : 20 + length]), bytearray(data[28 + length :])


def write_model(file: Path, model: dict, binary: bytearray) -> None:
    """Writes a model file."""
    text = json.dumps(model, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    whole = struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(binary))
    whole += struct.pack("<I4s", len(text), b"JSON") + text
    file.write_bytes(whole + struct.pack("<I4s", len(binary), b"BIN\0") + bytes(binary))


def leave_out_the_stand_ins(file: Path) -> None:
    """Draws nothing for the plain seats of the body. A body without them stays as it is."""
    model, binary = read_model(file)
    for node in model["nodes"]:
        if node.get("name") in STAND_INS:
            node.pop("mesh", None)
    write_model(file, model, binary)


def leave_out_the_sky(file: Path) -> None:
    """Keeps the triangles of a model that are nearer than the end of the hills."""
    model, binary = read_model(file)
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
    write_model(file, model, binary)


def main() -> None:
    """Unpacks every archive and copies the body and the cabin of the car."""
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    source = Path(sys.argv[1]).expanduser()
    body = Path(sys.argv[2]).expanduser() if len(sys.argv) == 3 else source.parent / BODY
    # The cabin is beside the archives, or beside the body that was named.
    cabin = next((at / CABIN for at in (source.parent, body.parent) if (at / CABIN).is_dir()), None)
    if cabin is None:
        sys.exit(f"no folder {CABIN} beside {source} or {body}")
    to = Path(os.environ.get("COPPER_KITS", Path(__file__).resolve().parent / "kits"))
    to.mkdir(parents=True, exist_ok=True)
    digests = json.loads((source / MANIFEST).read_text(encoding="utf-8"))["sha256"]
    for name in [*digests, *BESIDE]:
        unpack(source / name, digests.get(name), to)
    shutil.copyfile(source / MANIFEST, to / MANIFEST)
    for name, digest in OVERLAYS.items():
        unpack(source / name, digest, to, is_overlay=True)
    for tier in ("mid", "low"):
        leave_out_the_sky(to / FAR_HILLS.format(tier=tier))
        file = f"{tier}/copper-shell-{tier}.glb"
        (to / BODY / tier).mkdir(parents=True, exist_ok=True)
        shutil.copyfile(body / file, to / BODY / file)
        digest = hashlib.sha256((body / file).read_bytes()).hexdigest()
        print(f"{file}: {digest[:8]} from {body}")
        leave_out_the_stand_ins(to / BODY / file)
        shutil.copytree(cabin / tier, to / CABIN / tier, dirs_exist_ok=True)
    print(f"the kits are in {to}")


if __name__ == "__main__":
    main()
