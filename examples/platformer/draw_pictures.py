#!/usr/bin/env python3
"""Draws the pictures of the platformer: `assets/sprites/hero.png` and `assets/sprites/tiles.png`.

The pictures are made here, pixel by pixel, and belong to the example. Run the script again
after a change: `python3 examples/platformer/draw_pictures.py`. It needs only Python.
"""

import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
SPRITES = os.path.join(HERE, "assets", "sprites")
CELL = 16

# The colours, as a picture file stores them.
COLOURS = {
    "k": (26, 28, 44),  # outline
    "r": (177, 62, 83),  # cap
    "s": (255, 205, 117),  # skin
    "b": (59, 93, 201),  # shirt
    "d": (51, 60, 87),  # trousers
    "o": (93, 39, 93),  # shoes
}
GRASS = [(167, 240, 112), (56, 183, 100), (37, 113, 121)]
DIRT = [(148, 92, 56), (110, 62, 40), (176, 118, 72)]
STONE = [(148, 176, 194), (86, 108, 134), (51, 60, 87)]
WOOD = [(205, 140, 80), (150, 90, 50), (93, 39, 93)]
PLANK_TOP = (236, 186, 120)
CLOUD = [(244, 244, 244), (200, 222, 240)]
FLOWER = [(239, 125, 87), (255, 205, 117)]

# The character, looking to the right. Rows 2 to 12: cap, face and shirt.
UPPER = [
    ".....kkkkk......",
    "....krrrrrk.....",
    "...krrrrrrrk....",
    "...krrrrrrrrkk..",
    "...kssssskssk...",
    "...kssssskssk...",
    "....kssssssk....",
    "....kbbbbbbk....",
    "...kbbbbbbbbk...",
    "...ksbbbbbbsk...",
    "....kbbbbbbk....",
]
# Rows 13 to 15: the legs.
LEGS_STAND = ["....kddddddk....", "....kddkkddk....", "....kookkook...."]
LEGS_STRIDE = ["....kddddddk....", "...kddk..kddk...", "..kook....kook.."]
LEGS_TUCKED = ["....kddddddk....", "....kookkook....", "................"]
# Rows 10 and 11 with the arms out, forward and back.
ARMS_UP = ["..skbbbbbbbbks..", "...kbbbbbbbbk..."]
ARM_FORWARD = "...kbbbbbbbbks.."
ARM_BACK = "..skbbbbbbbbk..."
EMPTY = "." * CELL


def hero_frame(upper_top, upper, legs):
    """A cell of 16 x 16 letters: the upper body from row `upper_top`, the legs at the bottom."""
    rows = [EMPTY] * CELL
    for i, row in enumerate(upper):
        rows[upper_top + i] = row
    for i, row in enumerate(legs):
        rows[13 + i] = row
    return rows


def with_rows(upper, changes):
    """The upper body with some of its rows, counted from row 2 of the cell, replaced."""
    upper = list(upper)
    for row, text in changes.items():
        upper[row - 2] = text
    return upper


def hero_frames():
    """The eight cells of `hero.vsheet`: two to stand, four to run, one to jump, one to fall."""
    breathing = UPPER[:9] + UPPER[10:]
    raised = UPPER + [UPPER[-1]]
    forward = with_rows(UPPER, {11: ARM_FORWARD})
    back = with_rows(UPPER, {11: ARM_BACK})
    arms_up = with_rows(UPPER, {10: ARMS_UP[0], 11: ARMS_UP[1]})
    return [
        hero_frame(2, UPPER, LEGS_STAND),
        hero_frame(3, breathing, LEGS_STAND),
        hero_frame(2, forward, LEGS_STRIDE),
        hero_frame(1, raised, LEGS_STAND),
        hero_frame(2, back, LEGS_STRIDE),
        hero_frame(1, raised, LEGS_STAND),
        hero_frame(2, arms_up, LEGS_TUCKED),
        hero_frame(2, arms_up, LEGS_STAND),
    ]


def letters_to_pixels(rows):
    for row in rows:
        assert len(row) == CELL, row
    return lambda x, y: COLOURS.get(rows[y][x])


def speckle(x, y):
    """A pattern that looks random and is the same in every run."""
    return (x * 7 + y * 13 + x * y * 3) % 11


def dirt(x, y):
    spot = speckle(x, y)
    return DIRT[1] if spot == 0 else DIRT[2] if spot == 5 else DIRT[0]


def grass(x, y):
    """Grass on dirt, with a wavy lower edge."""
    edge = 4 + (1 if x % 4 in (1, 2) else 0)
    if y == 0:
        return GRASS[0]
    if y < edge:
        return GRASS[1]
    if y == edge:
        return GRASS[2]
    return dirt(x, y)


def grass_end(x, y):
    """The left end of the grass. Mirrored, it is the right end."""
    if x == 0 and y == 0:
        return None
    if x == 0:
        return GRASS[2] if y <= 5 else DIRT[1]
    return grass(x, y)


def dirt_side(x, y):
    """Dirt with its left edge. Mirrored, it is the right edge."""
    return DIRT[1] if x == 0 else dirt(x, y)


def bricks(x, y):
    """Two rows of stone bricks, the lower one shifted by half a brick."""
    across = x if y < 8 else (x + 4) % 16
    if y % 8 == 7 or across % 8 == 7:
        return STONE[2]
    if y % 8 == 0:
        return (min(STONE[0][0] + 30, 255), min(STONE[0][1] + 30, 255), 230)
    return STONE[1] if y % 8 == 6 else STONE[0]


def crate(x, y):
    if x in (0, 15) or y in (0, 15):
        return WOOD[2]
    if x in (1, 14) or y in (1, 14) or x == y or x == 15 - y:
        return WOOD[1]
    return WOOD[0]


def planks(x, y):
    """A board at the top of the cell, which the character stands on and jumps through. Its
    dark brown is not the purple of the crates, which is also that of the shoes."""
    if y == 0:
        return PLANK_TOP
    if y == 4:
        return DIRT[1]
    if y < 4:
        nail = y == 2 and x in (2, 13)
        return DIRT[1] if nail else WOOD[1] if x == 15 else WOOD[0]
    return None


def tuft(x, y):
    blades = {(4, 12), (5, 11), (5, 10), (7, 13), (8, 11), (8, 10), (8, 9), (11, 12), (10, 11)}
    if y >= 14 and 3 <= x <= 12:
        return GRASS[1]
    if y == 13 and 4 <= x <= 11:
        return GRASS[1]
    return GRASS[0] if (x, y) in blades else None


def flower(x, y):
    if 7 <= x <= 8 and y >= 9:
        return GRASS[2]
    if (x - 7.5) ** 2 + (y - 6.5) ** 2 <= 2.5:
        return FLOWER[1]
    if (x - 7.5) ** 2 + (y - 6.5) ** 2 <= 9:
        return FLOWER[0]
    return None


def bush(x, y):
    inside = (x - 7.5) ** 2 / 64 + (y - 15) ** 2 / 64 <= 1.0
    if not inside:
        return None
    edge = (x - 7.5) ** 2 / 42 + (y - 15) ** 2 / 42 > 1.0
    if edge:
        return GRASS[2]
    return GRASS[0] if speckle(x, y) == 3 else GRASS[1]


def sign(x, y):
    if 7 <= x <= 8 and y >= 9:
        return WOOD[1]
    if 3 <= y <= 8 and 2 <= x <= 12:
        if y in (3, 8) or x in (2, 12):
            return WOOD[2]
        arrow = (y == 5 or y == 6) and 4 <= x <= 9 or (x == 10 and 4 <= y <= 7)
        return WOOD[2] if arrow or (x == 11 and y in (5, 6)) else WOOD[0]
    if x == 13 and 4 <= y <= 7 or x == 14 and y in (5, 6):
        return WOOD[2]
    return None


def cloud_end(x, y):
    """The left end of a cloud. Mirrored, it is the right end."""
    inside = (x - 16) ** 2 / 196 + (y - 10) ** 2 / 25 <= 1.0
    if not inside:
        return None
    return CLOUD[1] if y >= 12 else CLOUD[0]


def cloud_middle(x, y):
    top = 4 + (1 if 4 <= x <= 11 else 2) - (1 if 6 <= x <= 9 else 0)
    if y < top or y > 14:
        return None
    return CLOUD[1] if y >= 12 else CLOUD[0]


def flag_top(x, y):
    """The top of the flag at the end of the level: a knob, the pole and the cloth."""
    if y <= 1 and 2 <= x <= 5:
        return FLOWER[1]
    if 3 <= x <= 4:
        return STONE[1]
    if 2 <= y <= 9 and 5 <= x <= 14 - (y - 2) // 2:
        return FLOWER[1] if (x + y) % 6 < 3 else FLOWER[0]
    return None


def flag_foot(x, y):
    """The lower half of the pole, on a stone."""
    if y >= 13 and 1 <= x <= 6:
        return STONE[2] if y == 15 or x in (1, 6) else STONE[0]
    return STONE[1] if 3 <= x <= 4 else None


def nothing(_x, _y):
    return None


# The cells of `tiles.vsheet`, row by row. The level names them by their number.
TILES = [
    grass, grass_end, dirt, dirt_side,
    bricks, crate, flag_top, flag_foot,
    tuft, flower, bush, sign,
    cloud_end, cloud_middle, planks, nothing,
]


def sheet(cells, columns):
    """One picture with the cells in rows of `columns`. A cell is a function of x and y."""
    rows = (len(cells) + columns - 1) // columns
    width, height = columns * CELL, rows * CELL
    pixels = [[(0, 0, 0, 0)] * width for _ in range(height)]
    for index, cell in enumerate(cells):
        left, top = index % columns * CELL, index // columns * CELL
        for y in range(CELL):
            for x in range(CELL):
                colour = cell(x, y)
                if colour is not None:
                    pixels[top + y][left + x] = (*colour, 255)
    return pixels


def write_png(path, pixels):
    """Writes RGBA pixels as a PNG file, without anything that changes from run to run."""
    height, width = len(pixels), len(pixels[0])
    raw = b"".join(b"\0" + bytes(c for pixel in row for c in pixel) for row in pixels)

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
    png += chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")
    with open(path, "wb") as file:
        file.write(png)


def main():
    hero = [letters_to_pixels(frame) for frame in hero_frames()]
    write_png(os.path.join(SPRITES, "hero.png"), sheet(hero, 4))
    write_png(os.path.join(SPRITES, "tiles.png"), sheet(TILES, 4))


if __name__ == "__main__":
    main()
