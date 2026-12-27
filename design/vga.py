#!/usr/bin/env python3
"""Adds to the console font the characters swagsh draws and the ROM never had:
the quadrant blocks its logo is made of, the prompt's chevron, an ellipsis and
the rounded corners.

Each is drawn here on the font's own grid, 8 wide by 16 tall, so it is as sharp
as the rest. Reads and writes public/fonts/vga-2.woff2; running it twice changes
nothing. Needs fonttools and brotli.
"""

from pathlib import Path

from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

FONT = Path(__file__).parent.parent / "public/fonts/vga-2.woff2"
COLS, ROWS = 8, 16

# Which quarters of the cell each quadrant block fills: upper left, upper
# right, lower left, lower right.
QUADRANTS = {
    "▖": "  # ",
    "▗": "   #",
    "▘": "#   ",
    "▙": "# ##",
    "▚": "#  #",
    "▛": "### ",
    "▜": "## #",
    "▝": " #  ",
    "▞": " ## ",
    "▟": " ###",
}

DRAWN = {
    "❯": """
        .##.....
        ..##....
        ...##...
        ....##..
        ....##..
        ...##...
        ..##....
        .##.....
    """,
    "…": """
        ........
        ........
        ........
        ........
        ........
        ........
        ........
        ##.##.##
        ##.##.##
    """,
}

# The corners join the ROM's own lines, which run along row 7 and columns 3
# and 4, and leave out the pixel that would make them square.
CORNERS = {
    "╭": lambda x, y: (y == 7 and x > 4) or (y > 7 and x in (3, 4)),
    "╮": lambda x, y: (y == 7 and x < 3) or (y > 7 and x in (3, 4)),
    "╰": lambda x, y: (y == 7 and x > 4) or (y < 7 and x in (3, 4)),
    "╯": lambda x, y: (y == 7 and x < 3) or (y < 7 and x in (3, 4)),
}


def cells():
    """Every character with the pixels it lights, counted from the top left."""
    for char, quarters in QUADRANTS.items():
        yield char, {
            (x, y)
            for x in range(COLS)
            for y in range(ROWS)
            if quarters[(y >= ROWS // 2) * 2 + (x >= COLS // 2)] == "#"
        }
    for char, picture in DRAWN.items():
        # Drawn from the row capitals start on.
        yield char, {
            (x, y + 3)
            for y, row in enumerate(picture.split())
            for x, pixel in enumerate(row)
            if pixel == "#"
        }
    for char, lit in CORNERS.items():
        yield char, {(x, y) for x in range(COLS) for y in range(ROWS) if lit(x, y)}


def draw(pixels, pixel, top):
    """One rectangle to a run of pixels. Runs that touch overlap in nothing."""
    pen = TTGlyphPen(None)
    for y in range(ROWS):
        x = 0
        while x < COLS:
            start = x
            while (x, y) in pixels:
                x += 1
            if x > start:
                left, right = start * pixel, x * pixel
                upper, lower = top - y * pixel, top - (y + 1) * pixel
                pen.moveTo((left, lower))
                pen.lineTo((left, upper))
                pen.lineTo((right, upper))
                pen.lineTo((right, lower))
                pen.closePath()
            x += 1
    return pen.glyph()


font = TTFont(FONT)
pixel = font["hmtx"][font.getBestCmap()[ord("█")]][0] // COLS
for char, pixels in cells():
    name = f"uni{ord(char):04X}"
    if name not in font.getGlyphOrder():
        font.setGlyphOrder([*font.getGlyphOrder(), name])
    font["glyf"][name] = draw(pixels, pixel, font["hhea"].ascent)
    font["hmtx"][name] = (COLS * pixel, min(x for x, _ in pixels) * pixel)
    for table in font["cmap"].tables:
        if table.isUnicode():
            table.cmap[ord(char)] = name
font.flavor = "woff2"
font.save(FONT)
