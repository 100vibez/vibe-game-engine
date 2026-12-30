#!/usr/bin/env python3
"""Makes the map of the depth of still water from the heights of its bed (REQ-RND-163).

    python3 scripts/water_depth.py bed.json pond-depth.png

The input is a JSON file with a grid of heights in metres beside it, row by row from the smallest
Z, with X the fastest, as little-endian unsigned 16-bit numbers:

    encoded_height_file, sha256 (optional)    the file of the grid
    nx, nz, spacing, origin_x, origin_z       its points and the place of the first one
    scale, offset                             height = offset + scale * number
    water_level                               the height of the water
    waterline_xz                              the outline of the mesh of the water

The picture has one pixel for each point, and holds numbers and no colour. Red is the square root of
the depth over the greatest depth, so that shallow water has the finest steps. Green is the distance
to the nearest dry point, up to `--reach` metres. Blue is what red is, for a dry point: the square
root of how far it stands above the water, over the highest dry point beside a wet one. With it the
shore lies where the ground meets the water, between two points, however steep the bank is. Ground
farther away that is higher has the greatest blue. A mesh that is tucked into the bank is dry there
and no fault.

It refuses water that has no bed, a bank that is lower than the water beside its outline, and a grid
that does not cover the outline. An outlet, where water does leave, is named with `--open X Z R`.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import struct
import sys
import zlib
from array import array
from collections.abc import Sequence
from pathlib import Path

FAR = 1e20


class Refused(Exception):
    """Why no map is made."""


class Grid:
    """The heights of the bed and what is said about them."""

    def __init__(self, file: Path) -> None:
        about = json.loads(file.read_text(encoding="utf-8"))
        try:
            self.nx, self.nz = int(about["nx"]), int(about["nz"])
            self.spacing = float(about["spacing"])
            self.corner = (float(about["origin_x"]), float(about["origin_z"]))
            self.level = float(about["water_level"])
            self.outline = [(float(x), float(z)) for x, z in about["waterline_xz"]]
            heights = file.parent / about["encoded_height_file"]
            scale, offset = float(about["scale"]), float(about["offset"])
        except KeyError as missing:
            raise Refused(f"{file.name} does not say {missing}") from None
        raw = heights.read_bytes()
        if "sha256" in about and hashlib.sha256(raw).hexdigest() != about["sha256"]:
            raise Refused(f"{heights.name} is not the file that {file.name} names")
        if len(raw) != 2 * self.nx * self.nz:
            raise Refused(f"{heights.name} has not {self.nx} x {self.nz} heights")
        if self.spacing <= 0 or len(self.outline) < 3:
            raise Refused("the outline or the spacing is empty")
        numbers = array("H", raw)
        if sys.byteorder == "big":
            numbers.byteswap()
        self.heights = [offset + scale * number for number in numbers]

    def place(self, index: int) -> tuple[float, float]:
        row, column = divmod(index, self.nx)
        return self.corner[0] + column * self.spacing, self.corner[1] + row * self.spacing

    def check_cover(self) -> None:
        end = self.place(self.nx * self.nz - 1)
        for x, z in self.outline:
            if not (self.corner[0] <= x <= end[0] and self.corner[1] <= z <= end[1]):
                raise Refused(f"the grid does not cover the outline at {x:.2f}, {z:.2f}")


def inside(grid: Grid) -> bytearray:
    """Which points the outline goes around, by the crossings of each row."""
    found = bytearray(grid.nx * grid.nz)
    corners = list(zip(grid.outline, grid.outline[1:] + grid.outline[:1]))
    for row in range(grid.nz):
        z = grid.corner[1] + row * grid.spacing
        crossings = sorted(
            a[0] + (z - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
            for a, b in corners
            if (a[1] <= z) != (b[1] <= z)
        )
        for left, right in zip(crossings[::2], crossings[1::2]):
            first = math.ceil((left - grid.corner[0]) / grid.spacing)
            last = math.floor((right - grid.corner[0]) / grid.spacing)
            for column in range(max(first, 0), min(last, grid.nx - 1) + 1):
                found[row * grid.nx + column] = 1
    return found


def beside(grid: Grid, index: int) -> list[int]:
    """The points around one point."""
    row, column = divmod(index, grid.nx)
    return [
        r * grid.nx + c
        for r in range(max(row - 1, 0), min(row + 2, grid.nz))
        for c in range(max(column - 1, 0), min(column + 2, grid.nx))
    ]


def from_outline(grid: Grid, x: float, z: float) -> float:
    """How far a place is from the outline, in metres."""
    found = FAR
    for (ax, az), (bx, bz) in zip(grid.outline, grid.outline[1:] + grid.outline[:1]):
        dx, dz = bx - ax, bz - az
        along = ((x - ax) * dx + (z - az) * dz) / ((dx * dx + dz * dz) or 1.0)
        along = min(max(along, 0.0), 1.0)
        found = min(found, math.hypot(x - ax - along * dx, z - az - along * dz))
    return found


def is_open(grid: Grid, index: int, open_at: list[list[float]]) -> bool:
    """Whether a point is at an outlet, where the water does leave."""
    x, z = grid.place(index)
    return any(math.hypot(x - ox, z - oz) <= r for ox, oz, r in open_at)


def low_banks(grid: Grid, wet_side: bytearray, open_at: list[list[float]]) -> list[int]:
    """Points of the land that are lower than the water and hang together with its outline.

    A point nearer to the outline than half the spacing is none: the grid cannot tell on which side
    of the outline it is.
    """

    def is_low(index: int) -> bool:
        is_lower = not wet_side[index] and grid.heights[index] < grid.level
        return is_lower and not is_open(grid, index, open_at)

    todo = [
        index
        for index in range(len(wet_side))
        if is_low(index) and any(wet_side[other] for other in beside(grid, index))
    ]
    seen, low = set(todo), []
    while todo:
        index = todo.pop()
        if from_outline(grid, *grid.place(index)) > grid.spacing / 2:
            low.append(index)
            continue
        new = [other for other in beside(grid, index) if other not in seen and is_low(other)]
        seen.update(new)
        todo.extend(new)
    return low


def nearest(line: list[float]) -> list[float]:
    """The squared distance to the nearest zero, along one line, over what `line` has already
    (P. Felzenszwalb and D. Huttenlocher, Distance Transforms of Sampled Functions, 2012)."""
    places, starts, last = [0], [-FAR, FAR], 0
    for q in range(1, len(line)):
        while True:
            p = places[last]
            start = (line[q] + q * q - line[p] - p * p) / (2 * (q - p))
            if start > starts[last]:
                break
            last -= 1
        last += 1
        places[last:] = [q]
        starts[last:] = [start, FAR]
    result, at = [], 0
    for q in range(len(line)):
        while starts[at + 1] < q:
            at += 1
        result.append((q - places[at]) ** 2 + line[places[at]])
    return result


def shore_distance(grid: Grid, depth: list[float]) -> list[float]:
    """How far each point is from the nearest dry one, in metres."""
    rows = [
        nearest([FAR if d > 0 else 0.0 for d in depth[r * grid.nx : (r + 1) * grid.nx]])
        for r in range(grid.nz)
    ]
    columns = [nearest(list(column)) for column in zip(*rows)]
    return [math.sqrt(d) * grid.spacing for row in zip(*columns) for d in row]


def png(width: int, height: int, pixels: bytes) -> bytes:
    """A picture of red, green and blue with 8 bits each."""

    def chunk(kind: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    rows = b"".join(b"\0" + pixels[r * width * 3 : (r + 1) * width * 3] for r in range(height))
    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    body = chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")
    return b"\x89PNG\r\n\x1a\n" + body


def bake(file: Path, reach: float, open_at: list[list[float]]) -> tuple[bytes, dict]:
    """The picture, and what the component `WaterDepth` has to say about it."""
    grid = Grid(file)
    grid.check_cover()
    wet_side = inside(grid)
    under = [grid.level - h for h in grid.heights]
    depth = [max(d, 0.0) if w else 0.0 for d, w in zip(under, wet_side)]
    if max(depth) <= 0:
        raise Refused("the water has no bed: nothing inside its outline is lower than the water")
    low = low_banks(grid, wet_side, open_at)
    if low:
        worst = min(low, key=lambda index: grid.heights[index])
        x, z = grid.place(worst)
        raise Refused(
            f"the bank is lower than the water at {len(low)} points beside the outline, "
            f"at most by {under[worst]:.3f} m at {x:.2f}, {z:.2f}"
        )
    shore = shore_distance(grid, depth)
    wet = [d > 0 and touches(wet_side, grid, i) for i, d in enumerate(under)]
    # Behind an outlet the ground can fall far, and the water does not stand there.
    stands = (i for i, w in enumerate(wet) if w and (wet_side[i] or not is_open(grid, i, open_at)))
    deepest = max(under[index] for index in stands)
    # A place is read from the four points around it, so what stands beside no wet point can be
    # lower than it is without moving the shore.
    beside_wet = (-d for i, d in enumerate(under) if d <= 0 and touches(wet, grid, i))
    highest = max(beside_wet, default=0.0) or deepest
    pixels = bytearray()
    for distance, d, is_wet in zip(shore, under, wet):
        red = root(d / deepest) if is_wet else 0
        # Lower ground that the water does not touch is as high as the picture can say.
        blue = 0 if is_wet else root(-d / highest) if d <= 0 else 255
        pixels += bytes((red, min(round(255 * distance / reach), 255), blue))
    return png(grid.nx, grid.nz, bytes(pixels)), {
        "deepest": round(deepest, 4),
        "highest": round(highest, 4),
        "corner": list(grid.corner),
        "size": [(grid.nx - 1) * grid.spacing, (grid.nz - 1) * grid.spacing],
        "wet": sum(d > 0 for d in depth),
        "tucked_in": sum(1 for d, w in zip(depth, wet_side) if w and d <= 0),
    }


def touches(which: Sequence[int], grid: Grid, index: int) -> bool:
    """Whether one of the points around a point is one of these."""
    return any(which[other] for other in beside(grid, index))


def root(part: float) -> int:
    """A part of a scale as the picture holds it."""
    return round(255 * math.sqrt(min(part, 1.0)))


def main() -> int:
    parser = argparse.ArgumentParser(description="Makes the map of the depth of still water.")
    parser.add_argument("bed", type=Path)
    parser.add_argument("picture", type=Path)
    parser.add_argument("--reach", type=float, default=8.0, help="farthest distance to the shore")
    parser.add_argument(
        "--open", type=float, nargs=3, action="append", default=[], metavar=("X", "Z", "R")
    )
    options = parser.parse_args()
    try:
        picture, about = bake(options.bed, options.reach, options.open)
    except Refused as why:
        print(f"no map: {why}", file=sys.stderr)
        return 1
    options.picture.write_bytes(picture)
    print(json.dumps(about, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
