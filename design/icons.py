#!/usr/bin/env python3
"""Draws the icons in public/. `just icons` runs it.

The mark is `t_` as the VGA font has it, 16 pixels square, and every icon is
that times a whole number, so none of them is ever blurred. The colour is the
default palette's accent, read out of the stylesheet, so the two cannot differ.
"""

import re
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PUBLIC = ROOT / "public"

MARK = """
................
................
...#............
..##............
..##............
######..........
..##............
..##............
..##............
..##............
..##.##.........
...###..........
................
........########
................
................
""".split()


def colour(name):
    """A colour of the default palette, which is the first in the file."""
    css = (ROOT / "style/main.css").read_text()
    return bytes.fromhex(re.search(rf"--{name}: #([0-9a-f]{{6}});", css)[1])


def png(size, on, off):
    scale = size // 16
    margin = (size - 16 * scale) // 2

    def lit(x, y):
        column, row = (x - margin) // scale, (y - margin) // scale
        return 0 <= column < 16 and 0 <= row < 16 and MARK[row][column] == "#"

    # Each row starts with its filter, and 0 is none.
    rows = b"".join(
        b"\0" + b"".join(on if lit(x, y) else off for x in range(size))
        for y in range(size)
    )

    def chunk(kind, data):
        check = zlib.crc32(kind + data)
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", check)

    # 8 bits to a channel, RGB.
    header = struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(rows, 9))
        + chunk(b"IEND", b"")
    )


def ico(images):
    """An .ico is a table of sizes and offsets, then the PNGs themselves."""
    table = struct.pack("<HHH", 0, 1, len(images))
    offset = len(table) + 16 * len(images)
    for size, data in images:
        table += struct.pack("<BBBBHHII", size, size, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    return table + b"".join(data for _, data in images)


def main():
    on, off = colour("accent"), colour("bg")
    small = [(size, png(size, on, off)) for size in (16, 32)]
    for size, data in small:
        (PUBLIC / f"favicon-{size}x{size}.png").write_bytes(data)
    (PUBLIC / "favicon.ico").write_bytes(ico(small))
    (PUBLIC / "apple-touch-icon.png").write_bytes(png(180, on, off))
    for size in (192, 512):
        name = f"android-chrome-{size}x{size}.png"
        (PUBLIC / name).write_bytes(png(size, on, off))


if __name__ == "__main__":
    main()
