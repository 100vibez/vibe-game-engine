#!/usr/bin/env python3
"""Makes `assets/fonts/pixels.ttf`, the font of the menus: letters of 5 x 7 pixels.

Each pixel of a letter is a square of 128 units of a font of 1024 units to the em, so at a
size of 8 pixels a pixel of a letter is a pixel of the screen, and at 8 times a whole number
it is a square of that many pixels, without a blurred edge. Every letter is 6 pixels wide,
with the space between letters. Small letters are the capitals. The font has only the
characters below; it is made here and belongs to the example.

Run the script again after a change: `python3 examples/platformer/make_font.py`. It needs
only Python.
"""

import os
import struct

HERE = os.path.dirname(os.path.abspath(__file__))
FONT = os.path.join(HERE, "assets", "fonts", "pixels.ttf")

PIXEL = 128
EM = 8 * PIXEL
ADVANCE = 6 * PIXEL
ASCENT, DESCENT = 7 * PIXEL, PIXEL

# The letters, row by row from the top; `#` is a pixel. The lowest row is on the baseline.
LETTERS = """
A .###. #...# #...# ##### #...# #...# #...#
B ####. #...# #...# ####. #...# #...# ####.
C .###. #...# #.... #.... #.... #...# .###.
D ####. #...# #...# #...# #...# #...# ####.
E ##### #.... #.... ####. #.... #.... #####
F ##### #.... #.... ####. #.... #.... #....
G .###. #...# #.... #.### #...# #...# .####
H #...# #...# #...# ##### #...# #...# #...#
I .###. ..#.. ..#.. ..#.. ..#.. ..#.. .###.
J ..### ...#. ...#. ...#. ...#. #..#. .##..
K #...# #..#. #.#.. ##... #.#.. #..#. #...#
L #.... #.... #.... #.... #.... #.... #####
M #...# ##.## #.#.# #.#.# #...# #...# #...#
N #...# #...# ##..# #.#.# #..## #...# #...#
O .###. #...# #...# #...# #...# #...# .###.
P ####. #...# #...# ####. #.... #.... #....
Q .###. #...# #...# #...# #.#.# #..#. .##.#
R ####. #...# #...# ####. #.#.. #..#. #...#
S .#### #.... #.... .###. ....# ....# ####.
T ##### ..#.. ..#.. ..#.. ..#.. ..#.. ..#..
U #...# #...# #...# #...# #...# #...# .###.
V #...# #...# #...# #...# #...# .#.#. ..#..
W #...# #...# #...# #.#.# #.#.# #.#.# .#.#.
X #...# #...# .#.#. ..#.. .#.#. #...# #...#
Y #...# #...# .#.#. ..#.. ..#.. ..#.. ..#..
Z ##### ....# ...#. ..#.. .#... #.... #####
0 .###. #...# #..## #.#.# ##..# #...# .###.
1 ..#.. .##.. ..#.. ..#.. ..#.. ..#.. .###.
2 .###. #...# ....# ...#. ..#.. .#... #####
3 ##### ...#. ..#.. ...#. ....# #...# .###.
4 ...#. ..##. .#.#. #..#. ##### ...#. ...#.
5 ##### #.... ####. ....# ....# #...# .###.
6 ..##. .#... #.... ####. #...# #...# .###.
7 ##### ....# ...#. ..#.. .#... .#... .#...
8 .###. #...# #...# .###. #...# #...# .###.
9 .###. #...# #...# .#### ....# ...#. .##..
! ..#.. ..#.. ..#.. ..#.. ..#.. ..... ..#..
. ..... ..... ..... ..... ..... ..... ..#..
, ..... ..... ..... ..... ..... ..#.. .#...
: ..... ..#.. ..... ..... ..... ..#.. .....
- ..... ..... ..... .###. ..... ..... .....
' ..#.. ..#.. ..... ..... ..... ..... .....
? .###. #...# ....# ...#. ..#.. ..... ..#..
/ ....# ....# ...#. ..#.. .#... #.... #....
( ...#. ..#.. .#... .#... .#... ..#.. ...#.
) .#... ..#.. ...#. ...#. ...#. ..#.. .#...
+ ..... ..#.. ..#.. ##### ..#.. ..#.. .....
"""

# The glyph of a character that the font does not have: a frame.
MISSING = "##### #...# #...# #...# #...# #...# #####"


def rectangles(rows):
    """The pixels of a letter as rectangles, one for each run of pixels in a row, in units:
    left, bottom, right, top."""
    found = []
    for index, row in enumerate(rows):
        bottom = (len(rows) - 1 - index) * PIXEL
        x = 0
        while x < len(row):
            if row[x] != "#":
                x += 1
                continue
            end = x
            while end < len(row) and row[end] == "#":
                end += 1
            found.append((x * PIXEL, bottom, end * PIXEL, bottom + PIXEL))
            x = end
    return found


def glyph(rows):
    """A simple glyph of the `glyf` table: a contour for each rectangle, clockwise."""
    boxes = rectangles(rows)
    if not boxes:
        return b"", (0, 0, 0, 0), 0
    points = []
    for left, bottom, right, top in boxes:
        points += [(left, bottom), (left, top), (right, top), (right, bottom)]
    xs, ys = [p[0] for p in points], [p[1] for p in points]
    bounds = (min(xs), min(ys), max(xs), max(ys))
    data = struct.pack(">h4h", len(boxes), *bounds)
    data += b"".join(struct.pack(">H", 4 * i + 3) for i in range(len(boxes)))
    data += struct.pack(">H", 0) + bytes([1]) * len(points)
    for axis in (0, 1):
        last = 0
        for point in points:
            data += struct.pack(">h", point[axis] - last)
            last = point[axis]
    return data + b"\0" * (-len(data) % 4), bounds, len(points)


def glyphs():
    """The glyphs, the first for missing characters, and the map from characters to them."""
    shapes = [MISSING.split(), []]
    chars = {32: 1}
    for line in LETTERS.strip().splitlines():
        char, *rows = line.split()
        chars[ord(char)] = len(shapes)
        if char.isalpha():
            chars[ord(char.lower())] = len(shapes)
        shapes.append(rows)
    return shapes, chars


def cmap(chars):
    """A `cmap` of format 4, with a segment for each character."""
    codes = sorted(chars)
    segments = [(code, code, (chars[code] - code) % 65536) for code in codes]
    segments.append((0xFFFF, 0xFFFF, 1))
    count = len(segments)
    power = 1 << (count.bit_length() - 1)
    head = struct.pack(">7H", 4, 16 + 8 * count, 0, 2 * count, 2 * power,
                       power.bit_length() - 1, 2 * count - 2 * power)
    body = b"".join(struct.pack(">H", s[1]) for s in segments) + b"\0\0"
    body += b"".join(struct.pack(">H", s[0]) for s in segments)
    body += b"".join(struct.pack(">H", s[2]) for s in segments)
    body += b"\0\0" * count
    return struct.pack(">HHHHI", 0, 1, 3, 1, 12) + head + body


def name_table():
    names = {1: "Platformer Pixels", 2: "Regular", 4: "Platformer Pixels",
             6: "PlatformerPixels-Regular"}
    records, strings = b"", b""
    for name_id, text in names.items():
        data = text.encode("utf-16-be")
        records += struct.pack(">6H", 3, 1, 0x409, name_id, len(data), len(strings))
        strings += data
    return struct.pack(">3H", 0, len(names), 6 + len(records)) + records + strings


def os2_table(first, last):
    table = struct.pack(">HhHHH", 4, ADVANCE, 400, 5, 0)
    table += struct.pack(">10h", 5 * PIXEL, 5 * PIXEL, 0, PIXEL, 5 * PIXEL, 5 * PIXEL, 0,
                         3 * PIXEL, PIXEL // 2, 3 * PIXEL)
    table += struct.pack(">h10s4I4s", 0, b"\0" * 10, 1, 0, 0, 0, b"NONE")
    table += struct.pack(">3H3h2H2I", 0x40, first, last, ASCENT, -DESCENT, 0, ASCENT, DESCENT,
                         1, 0)
    table += struct.pack(">2h3H", 5 * PIXEL, 7 * PIXEL, 0, 32, 1)
    return table


def tables():
    shapes, chars = glyphs()
    made = [glyph(rows) for rows in shapes]
    glyf = b"".join(data for data, _, _ in made)
    offsets, at = [], 0
    for data, _, _ in made:
        offsets.append(at)
        at += len(data)
    offsets.append(at)
    count = len(made)
    max_points = max(points for _, _, points in made)
    max_contours = max(len(rectangles(rows)) for rows in shapes)
    head = struct.pack(">IIIIHHqqhhhhHHhhh", 0x00010000, 0x00010000, 0, 0x5F0F3CF5, 0x000B,
                       EM, 0, 0, 0, -PIXEL, 5 * PIXEL, ASCENT, 0, 8, 2, 1, 0)
    hhea = struct.pack(">I3hH3h3h4hhH", 0x00010000, ASCENT, -DESCENT, 0, ADVANCE, 0, PIXEL,
                       5 * PIXEL, 1, 0, 0, 0, 0, 0, 0, 0, count)
    maxp = struct.pack(">I14H", 0x00010000, count, max_points, max_contours, 0, 0, 2,
                       0, 0, 0, 0, 0, 0, 0, 0)
    hmtx = b"".join(struct.pack(">Hh", 4 * PIXEL if i == 1 else ADVANCE, bounds[0])
                    for i, (_, bounds, _) in enumerate(made))
    post = struct.pack(">IIhhIIIII", 0x00030000, 0, -PIXEL, PIXEL // 2, 0, 0, 0, 0, 0)
    return {
        b"OS/2": os2_table(min(chars), max(chars)),
        b"cmap": cmap(chars),
        b"glyf": glyf,
        b"head": head,
        b"hhea": hhea,
        b"hmtx": hmtx,
        b"loca": b"".join(struct.pack(">I", offset) for offset in offsets),
        b"maxp": maxp,
        b"name": name_table(),
        b"post": post,
    }


def checksum(data):
    data += b"\0" * (-len(data) % 4)
    return sum(struct.unpack(f">{len(data) // 4}I", data)) & 0xFFFFFFFF


def font():
    """The bytes of the font: the table directory, then the tables, each on 4 bytes."""
    found = tables()
    count = len(found)
    power = 1 << (count.bit_length() - 1)
    directory = struct.pack(">IHHHH", 0x00010000, count, 16 * power,
                            power.bit_length() - 1, 16 * (count - power))
    at = 12 + 16 * count
    body = b""
    for tag in sorted(found):
        data = found[tag]
        directory += struct.pack(">4sIII", tag, checksum(data), at + len(body), len(data))
        body += data + b"\0" * (-len(data) % 4)
    whole = bytearray(directory + body)
    head_at = whole.index(b"head") + 8
    head_offset = struct.unpack(">I", whole[head_at:head_at + 4])[0]
    adjustment = (0xB1B0AFBA - checksum(bytes(whole))) & 0xFFFFFFFF
    whole[head_offset + 8:head_offset + 12] = struct.pack(">I", adjustment)
    return bytes(whole)


def main():
    os.makedirs(os.path.dirname(FONT), exist_ok=True)
    with open(FONT, "wb") as file:
        file.write(font())


if __name__ == "__main__":
    main()
