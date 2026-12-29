#!/usr/bin/env python3
"""Unpacks the model kits of the road for this example. The kits are not in the repository.

Usage: python3 examples/copper-cut/unpack-kits.py <folder of the archives> [<folder of the car body>]

The folder has `copper-cut-420.json` and the archives that it names, with that of the wheel
contacts. The folders `copper-shell-second` (the body) and `cabin-4` (the cabin with the driver)
are beside it. The second argument names another folder for the body. The wheels, `gear-3`, are
a folder beside the body. All of them go to `examples/copper-cut/kits`, or to the folder that
`COPPER_KITS` names, each in a folder of its own.

The body and the wheels have the tiers `high`, `mid` and `low`. The cabin and the scenery have
`mid` and `low`, and `mid` is drawn for them where `high` is asked for. Beside each tier of the
body a second file is written for the view from the seat: what of the body lies under the lower
edge of the side panes or before them, and the mirrors. Pillars, roof and glass come from the
cabin there.

The copy of the body is not the file of the kit in two things. Its glass lets light through (the
windscreen leaves 0.8 of it, the side panes 0.3) and the dark box inside the canopy is left out,
so that the driver shows. Its lamps are 8000 (red) and 16000 (white) candela a square metre,
strong enough to read as lit by day.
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
BESIDE = ["copper-cut-420-contacts.zip"]
BODY = "copper-shell-second"
GEAR = "gear-3"
CABIN = "cabin-4"
# The body has plain seats of its own, where the cabin is now.
STAND_INS = ("cabin", "cabin_piping")
# What of the body is not drawn from the seat: the panes, the dark box in the canopy that
# hides its empty inside from outside, and the canopy itself. Pillars, header and roof are
# those of the cabin alone, so that no second opening of the windscreen crosses the view. The
# engine draws a model file whole, so the seat gets a file of its own,
# `copper-shell-<tier>-seat.glb`.
PANES = ("glass_side_left", "glass_side_right")
NOT_FROM_THE_SEAT = ("glass_windscreen", *PANES, "cabin_shade", "body_roof")
# Of the other nodes the seat file keeps what lies under the belt line or before the base of
# the windscreen: bonnet, wings, doors up to the panes. The mirrors are kept whole.
WHOLE_FROM_THE_SEAT = ("mirror_left", "mirror_right")
# What the glass of the car leaves of the light behind it: the windscreen, and the side panes.
# The file of the kit has one dark, nearly solid glass and a dark box inside the canopy.
GLASS = {"glass_tint": 0.8, "glass_side": 0.3}
# How strong the lamps are, in candela a square metre. Those of the kit (683 and 2049) are lost
# in daylight: a white sheet in the sun of the route has about 4450.
LAMPS = {"lamp_red": 8000.0, "lamp_white": 16000.0}
# What goes over the unpacked kits, with the digests: the greens of the land and of the leaves
# in the pictures, since the engine does not read the colours of the corners of a model, and
# the wet film and the level water of the road.
OVERLAYS = {
    "terrain-2-overlay.zip": "78007a27d87ba784e82026e20ea32bc0f682dd6e359788a0aeff5d8a3b0569be",
    "copper-materials-1.zip": "1345f85f19dd4a0aa11a93af5e0b7c8de3cd2975204030859c585da2919401be",
    # What was added to the scenery, with the longer list of its places.
    "scenery/copper-scenery.zip": (
        "21bbd670d4e698e577aab6fa4440f35b79911888452becf5fbcfee7ed1d05d00"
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


def leave_out(file: Path, names: tuple[str, ...], to: Path | None = None) -> None:
    """Draws nothing for the nodes with these names, in the file or in the copy `to`.

    Nothing else of the model is changed. A model without such nodes stays as it is.
    """
    model, binary = read_model(file)
    for node in model["nodes"]:
        if node.get("name") in names:
            node.pop("mesh", None)
    write_model(to or file, model, binary)


def pane(name: str, left: float) -> dict:
    """A material of glass that leaves `left` of the light behind it. The whole pane is glass:
    a part that is not would be a painted surface in the colour of the tint."""
    return {
        "name": name,
        "pbrMetallicRoughness": {
            "baseColorFactor": [left * 0.96, left, left * 0.99, 1.0],
            "metallicFactor": 0.0,
            "roughnessFactor": 0.02,
        },
        "extensions": {"KHR_materials_transmission": {"transmissionFactor": 1.0}},
    }


def light_the_car(file: Path) -> None:
    """Lets light through the panes of a body, takes the dark box out of its canopy so that
    the cabin shows, and makes its lamps strong enough for daylight."""
    model, binary = read_model(file)
    materials = model["materials"]
    names = [material.get("name") for material in materials]
    materials[names.index("glass_tint")] = pane("glass_tint", GLASS["glass_tint"])
    materials.append(pane("glass_side", GLASS["glass_side"]))
    model["extensionsUsed"] = sorted({*model.get("extensionsUsed", []), "KHR_materials_transmission"})
    for node in model["nodes"]:
        if node.get("name") in PANES:
            for part in model["meshes"][node["mesh"]]["primitives"]:
                part["material"] = len(materials) - 1
        if node.get("name") == "cabin_shade":
            node.pop("mesh", None)
    for material in materials:
        if material.get("name") in LAMPS:
            strength = material["extensions"]["KHR_materials_emissive_strength"]
            strength["emissiveStrength"] = LAMPS[material["name"]]
    write_model(file, model, binary)


def corners(model: dict, binary: bytes, part: dict) -> list[tuple[float, float, float]]:
    """The corners of a part of a mesh."""
    start, _, step = numbers(model, binary, part["attributes"]["POSITION"])
    count = model["accessors"][part["attributes"]["POSITION"]]["count"]
    return [struct.unpack_from("<3f", binary, start + at * step) for at in range(count)]


def belt_line(model: dict, binary: bytes) -> tuple[float, list[tuple[float, float]]]:
    """Where the side panes begin at the front (z), and their lower edge from there to the
    rear: the height (y) of the lowest corner in each of twelve steps along the car."""
    nodes = [node for node in model["nodes"] if node.get("name") in PANES and "mesh" in node]
    parts = [part for node in nodes for part in model["meshes"][node["mesh"]]["primitives"]]
    pane = [corner for part in parts for corner in corners(model, binary, part)]
    front, rear = max(z for _, _, z in pane), min(z for _, _, z in pane)
    step = (front - rear) / 12
    edge = []
    for at in range(12):
        low = rear + at * step
        inside = [y for _, y, z in pane if low <= z <= low + step]
        if inside:
            edge.append((low + step / 2, min(inside)))
    return front, edge


def keep_under_the_belt(file: Path) -> None:
    """Keeps of a body the triangles under the lower edge of its side panes or before them.

    No corner moves and no triangle is added: the others are no longer listed.
    """
    model, binary = read_model(file)
    front, edge = belt_line(model, binary)

    def is_kept(corner: tuple[float, float, float]) -> bool:
        _, y, z = corner
        nearest = min(edge, key=lambda step: abs(step[0] - z))
        return z >= front or y <= nearest[1]

    for node in model["nodes"]:
        if "mesh" not in node or node.get("name") in WHOLE_FROM_THE_SEAT:
            continue
        for part in model["meshes"][node["mesh"]]["primitives"]:
            keeps = [is_kept(corner) for corner in corners(model, binary, part)]
            accessor = model["accessors"][part["indices"]]
            first, letter, _ = numbers(model, binary, part["indices"])
            indices = struct.unpack_from(f"<{accessor['count']}{letter}", binary, first)
            threes = [indices[at : at + 3] for at in range(0, len(indices), 3)]
            kept = [index for three in threes if all(keeps[i] for i in three) for index in three]
            struct.pack_into(f"<{len(kept)}{letter}", binary, first, *kept)
            accessor["count"] = len(kept)
    write_model(file, model, binary)


def keep_under_the_belt_of(body: Path, seat: Path) -> None:
    """Writes the body as the seat sees it. The belt line is read before the panes go."""
    shutil.copyfile(body, seat)
    keep_under_the_belt(seat)
    leave_out(seat, NOT_FROM_THE_SEAT)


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


def copy_the_car(body: Path, cabin: Path, to: Path) -> None:
    """Copies the body, the wheels and the cabin of the car, each tier that there is of them."""
    for tier in ("high", "mid", "low"):
        file = f"{tier}/copper-shell-{tier}.glb"
        if (body / file).is_file():
            (to / BODY / tier).mkdir(parents=True, exist_ok=True)
            shutil.copyfile(body / file, to / BODY / file)
            digest = hashlib.sha256((body / file).read_bytes()).hexdigest()
            print(f"{file}: {digest[:8]} from {body}")
            leave_out(to / BODY / file, STAND_INS)
            light_the_car(to / BODY / file)
            seat = to / BODY / tier / f"copper-shell-{tier}-seat.glb"
            keep_under_the_belt_of(to / BODY / file, seat)
        for kit, folder in ((GEAR, body.parent / GEAR), (CABIN, cabin)):
            if (folder / tier).is_dir():
                shutil.copytree(folder / tier, to / kit / tier, dirs_exist_ok=True)
    print(f"{GEAR} from {body.parent}, {CABIN} from {cabin.parent}")


def main() -> None:
    """Unpacks every archive and copies the body, the wheels and the cabin of the car."""
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    source = Path(sys.argv[1]).expanduser()
    body = Path(sys.argv[2]).expanduser() if len(sys.argv) == 3 else source.parent / BODY
    # The cabin is beside the archives, or beside the body that was named.
    cabin = next((at / CABIN for at in (source.parent, body.parent) if (at / CABIN).is_dir()), None)
    if cabin is None:
        sys.exit(f"no folder {CABIN} beside {source} or {body}")
    if not (body.parent / GEAR).is_dir():
        sys.exit(f"no folder {GEAR} beside {body}")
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
    copy_the_car(body, cabin, to)
    print(f"the kits are in {to}")


if __name__ == "__main__":
    main()
