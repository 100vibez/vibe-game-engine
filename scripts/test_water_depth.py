#!/usr/bin/env python3
"""Tests of the script that makes the map of the depth of still water (REQ-RND-163)."""

import hashlib
import json
import math
import struct
import tempfile
import unittest
import zlib
from pathlib import Path

import water_depth

LEVEL = 10.0
SPACING = 0.25
WIDE, LONG = 41, 33
DEEPEST = 1.0


def bowl(x: float, z: float) -> float:
    """Ground that falls from every side: 1 m for each 2 m, down to 1 m under the water."""
    from_edge = min(x, z, 10.0 - x, 8.0 - z)
    return LEVEL + 1.0 - from_edge / 2.0


def write(folder: Path, ground=bowl, **other) -> Path:
    """The grid of `ground`, with an outline that is tucked half a metre into the bank."""
    heights = [ground(c * SPACING, r * SPACING) for r in range(LONG) for c in range(WIDE)]
    raw = struct.pack(f"<{len(heights)}H", *(round(h * 1000) for h in heights))
    (folder / "bed.r16").write_bytes(raw)
    about = {
        "encoded_height_file": "bed.r16",
        "sha256": hashlib.sha256(raw).hexdigest(),
        "nx": WIDE,
        "nz": LONG,
        "spacing": SPACING,
        "origin_x": 0.0,
        "origin_z": 0.0,
        "scale": 0.001,
        "offset": 0.0,
        "water_level": LEVEL,
        "waterline_xz": [[1.5, 1.5], [8.5, 1.5], [8.5, 6.5], [1.5, 6.5]],
    }
    about.update(other)
    file = folder / "bed.json"
    file.write_text(json.dumps(about), encoding="utf-8")
    return file


def read(picture: bytes) -> list[bytes]:
    """The pixels of a picture as `water_depth.png` writes it."""
    width, height = struct.unpack(">II", picture[16:24])
    start = picture.index(b"IDAT")
    size = struct.unpack(">I", picture[start - 4 : start])[0]
    rows = zlib.decompress(picture[start + 4 : start + 4 + size])
    line = width * 3 + 1
    return [
        rows[r * line + 1 + c * 3 : r * line + 4 + c * 3]
        for r in range(height)
        for c in range(width)
    ]


def metres(pixel: bytes, about: dict) -> float:
    """The depth of one point as `surface/water_depth.wgsl` reads it, less than zero on land."""
    red, _, blue = (value / 255 for value in pixel)
    return red * red * about["deepest"] - blue * blue * about["highest"]


def shore_between(pixels: list[bytes], about: dict, left: int) -> float:
    """Where the depth is zero between the point `left` of the middle row and the next one."""
    dry, wet = (metres(pixels[16 * WIDE + column], about) for column in (left, left + 1))
    return (left + dry / (dry - wet)) * SPACING


class WaterDepth(unittest.TestCase):
    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)

    def bake(self, open_at=(), **given):
        picture, about = water_depth.bake(write(self.folder, **given), 2.0, list(open_at))
        return read(picture), about

    def refused(self, why: str, **given) -> None:
        with self.assertRaisesRegex(water_depth.Refused, why):
            self.bake(**given)

    def test_req_rnd_163_the_map_has_the_depth_and_the_distance_to_the_shore(self) -> None:
        pixels, about = self.bake()
        self.assertEqual(about["deepest"], DEEPEST)
        self.assertEqual((about["corner"], about["size"]), ([0.0, 0.0], [10.0, 8.0]))
        for column in range(9, 17):
            red, green, blue = pixels[16 * WIDE + column]
            depth = column * SPACING / 2.0 - 1.0
            # Half a step of the square root, and half a millimetre of the grid.
            step = 2 * math.sqrt(depth) * 0.5 / 255 + (0.5 / 255) ** 2 + 0.0005
            self.assertAlmostEqual((red / 255) ** 2 * DEEPEST, depth, delta=step)
            self.assertAlmostEqual(green / 255 * 2.0, min((column - 8) * SPACING, 2.0), delta=0.005)
            self.assertEqual(blue, 0)

    def test_req_rnd_163_a_sheet_that_is_tucked_into_the_bank_is_dry_there(self) -> None:
        pixels, about = self.bake()
        self.assertGreater(about["tucked_in"], 0)
        red, green, blue = pixels[16 * WIDE + 7]
        self.assertEqual((red, green), (0, 0))
        self.assertAlmostEqual((blue / 255) ** 2 * about["highest"], 0.125, delta=0.003)

    def test_req_rnd_163_the_shore_lies_between_two_points(self) -> None:
        # The ground meets the water at 2.1 m, between the points at 2.0 and 2.25 m.
        pixels, about = self.bake(ground=lambda x, z: bowl(x - 0.1, z))
        self.assertAlmostEqual(shore_between(pixels, about, 8), 2.1, delta=0.01)

    def test_req_rnd_163_a_bank_that_is_higher_than_the_water_is_deep_keeps_the_shore(self) -> None:
        # 30 cm above the water at 2.0 m and 5 cm below it at 2.25 m.
        def step(x: float, z: float) -> float:
            return LEVEL - 0.05 if 2.0 < x < 8.0 and 2.0 < z < 6.0 else LEVEL + 0.3

        pixels, about = self.bake(ground=step)
        self.assertEqual((about["deepest"], about["highest"]), (0.05, 0.3))
        self.assertAlmostEqual(shore_between(pixels, about, 8), 2.0 + 0.25 * 0.3 / 0.35, delta=5e-4)
        # `req_rnd_163_the_shore_lies_between_the_points_of_the_map` draws these two.
        drawn = [list(pixels[16 * WIDE + column]) for column in (8, 9)]
        self.assertEqual(drawn, [[0, 0, 255], [255, 32, 0]])

    def test_req_rnd_163_a_cliff_behind_the_bank_takes_no_steps_from_it(self) -> None:
        def ground(x: float, z: float) -> float:
            return bowl(x - 0.1, z) + (40.0 if x < 1.0 else 0.0)

        pixels, about = self.bake(ground=ground)
        self.assertLess(about["highest"], 0.3)
        self.assertEqual(pixels[16 * WIDE][2], 255)

    def test_req_rnd_163_water_without_a_bed_is_refused(self) -> None:
        self.refused("no bed", ground=lambda x, z: LEVEL + 0.2)

    def test_req_rnd_163_a_bank_that_is_lower_than_the_water_is_refused(self) -> None:
        def gap(x: float, z: float) -> float:
            return LEVEL - 0.05 if x < 3.0 and 3.5 < z < 4.5 else bowl(x, z)

        self.refused(r"lower than the water at \d+ points .* 0\.050 m", ground=gap)
        _, about = self.bake(ground=gap, open_at=[[1.5, 4.0, 1.0]])
        self.assertEqual(about["deepest"], DEEPEST)

    def test_req_rnd_163_a_point_on_the_outline_is_no_gap(self) -> None:
        # The outline goes through the points that are 2 cm under the water, and the land behind
        # them is higher.
        def ground(x: float, z: float) -> float:
            return LEVEL - 0.02 if abs(x - 1.5) < 0.01 and 2.0 < z < 6.0 else bowl(x, z)

        outline = [[1.52, 1.5], [8.5, 1.5], [8.5, 6.5], [1.52, 6.5]]
        self.bake(ground=ground, waterline_xz=outline)

    def test_req_rnd_163_a_grid_that_is_too_small_or_not_the_named_one_is_refused(self) -> None:
        far = [[1.5, 1.5], [12.0, 1.5], [8.5, 6.5]]
        self.refused("does not cover", waterline_xz=far)
        self.refused("is not the file", sha256="0" * 64)
        self.refused("has not 40 x 33", nx=40)


if __name__ == "__main__":
    unittest.main()
