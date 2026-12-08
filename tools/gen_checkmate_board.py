#!/usr/bin/env python3
"""Makes Checkmate's board and the marks on its squares (games/checkmate):
`board.vvx`, eight by eight squares of 27 voxels in maple and walnut, a
frame round them with the files and ranks inlaid on all four sides (each
read from its own side, since the board turns), and in two frames the
player's colour inlaid along the side it plays from (frame 0 white's,
south, frame 1 black's, north), and `marks/*.vvx`, a
square's ring, corners and dot in the colours the game shows them in.
Models, not the level's voxels: the game turns the board freely.
Like every generator here it only makes what is missing unless given
--force. Plain Python, no numpy."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import vvx  # noqa: E402

GAME = Path(__file__).resolve().parent.parent / "games" / "checkmate"
TILE, RIM, THICK = 27, 12, 12
SIDE = 8 * TILE + 2 * RIM

LIGHT = [(226, 206, 163), (223, 202, 159), (229, 209, 167)]   # maple
DARK = [(128, 84, 47), (124, 81, 45), (132, 87, 49)]          # walnut
FRAME = [(74, 47, 29), (69, 43, 26), (79, 51, 31)]
INLAY = (201, 164, 106)
SIDES = [(232, 220, 192), (58, 44, 38)]    # the white and the black pieces' colours
COLOURS = LIGHT + DARK + FRAME + [INLAY] + SIDES
BAND = range(4, 8)                         # the layers the side's colour is inlaid in
BAND_END = 8                               # voxels of frame left at each end of it

GLYPHS = {
    "a": ["010", "101", "111", "101", "101"], "b": ["110", "101", "110", "101", "110"],
    "c": ["011", "100", "100", "100", "011"], "d": ["110", "101", "101", "101", "110"],
    "e": ["111", "100", "110", "100", "111"], "f": ["111", "100", "110", "100", "100"],
    "g": ["011", "100", "101", "101", "011"], "h": ["101", "101", "111", "101", "101"],
    "1": ["010", "110", "010", "010", "111"], "2": ["110", "001", "010", "100", "111"],
    "3": ["110", "001", "010", "001", "110"], "4": ["101", "101", "111", "001", "001"],
    "5": ["111", "100", "110", "001", "110"], "6": ["011", "100", "110", "101", "010"],
    "7": ["111", "001", "010", "010", "010"], "8": ["010", "101", "010", "101", "010"],
}


def speck(x, y, z):
    h = (x * 374761393 + y * 668265263 + z * 1274126177) & 0x7FFFFFFF
    h = ((h ^ (h >> 13)) * 1274126177) & 0x7FFFFFFF
    return h ^ (h >> 16)


def grain(first, x, y, z, along):
    """Wood: the grain runs along one axis, three tones in streaks."""
    streak = speck(0, y, z) if along == "x" else speck(x, 0, z)
    return first + (streak + speck(x // 5, y // 5, z)) % 7 % 3


def glyph(ch, x, y, turned):
    """The cells of a figure, each point two voxels square, its bottom
    left at x, y read from the south; turned: read from the north."""
    cells = []
    for row, bits in enumerate(GLYPHS[ch]):
        for col, bit in enumerate(bits):
            if bit != "1":
                continue
            gx, gy = col * 2, (4 - row) * 2
            if turned:
                gx, gy = 4 - gx, 8 - gy
            cells += [(x + gx + dx, y + gy + dy) for dx in (0, 1) for dy in (0, 1)]
    return cells


def band(cells, side):
    """The player's colour inlaid in the frame's side: white's along the
    south (y 0), black's along the north."""
    y = 0 if side == 0 else SIDE - 1
    for x in range(BAND_END, SIDE - BAND_END):
        for z in BAND:
            cells[(x, y, z)] = 10 + side
        # a line of the inlay's brass above and below, as the pieces' rings
        cells[(x, y, BAND[0] - 1)] = 9
        cells[(x, y, BAND[-1] + 1)] = 9


def board(side):
    """The board, with side's colour (0 white, 1 black) inlaid along the
    side it plays from."""
    top = THICK - 1
    cells = {}
    for x in range(SIDE):
        for y in range(SIDE):
            f, r = (x - RIM) // TILE, (y - RIM) // TILE
            inside = RIM <= x < SIDE - RIM and RIM <= y < SIDE - RIM
            along = "x" if (y < RIM or y >= SIDE - RIM) else "y"
            for z in range(THICK):
                # only the faces that show: the top, the sides, the bottom's rim
                if 0 < z < top and 0 < x < SIDE - 1 and 0 < y < SIDE - 1:
                    continue
                if inside and z == top:
                    dark = (f + r) % 2 == 0
                    cells[(x, y, z)] = grain(3 if dark else 0, x, y, f * 8 + r, "x" if (f + r) % 2 == 0 else "y")
                else:
                    cells[(x, y, z)] = grain(6, x, y, z, along)
    for i in range(8):
        mid = RIM + i * TILE + TILE // 2
        for x, y in glyph("abcdefgh"[i], mid - 2, 1, False) + glyph("abcdefgh"[i], mid - 3, SIDE - RIM + 1, True):
            cells[(x, y, top)] = 9
        for x, y in glyph("12345678"[i], 3, mid - 4, False) + glyph("12345678"[i], SIDE - RIM + 3, mid - 5, True):
            cells[(x, y, top)] = 9
    band(cells, side)
    return [(x, y, z, c) for (x, y, z), c in cells.items()]


MARKS = {"gold": (255, 214, 90), "red": (230, 70, 50), "blue": (110, 180, 255), "white": (245, 245, 245),
         "green": (120, 220, 140), "amber": (235, 190, 90)}


def ring():
    return [(x, y, 0, 0) for x in range(TILE) for y in range(TILE) if x in (0, TILE - 1) or y in (0, TILE - 1)]


def corners():
    out = set()
    for cx, sx in ((0, 1), (TILE - 1, -1)):
        for cy, sy in ((0, 1), (TILE - 1, -1)):
            for i in range(6):
                out.add((cx + sx * i, cy))
                out.add((cx, cy + sy * i))
    return [(x, y, 0, 0) for x, y in out]


def dot():
    c = TILE // 2
    return [(x, y, 0, 0) for x in range(c - 2, c + 3) for y in range(c - 2, c + 3) if abs(x - c) + abs(y - c) < 4]


def fresh(path, force):
    return force or not path.exists()


def main():
    force = "--force" in sys.argv
    path = GAME / "board.vvx"
    if fresh(path, force):
        vvx.write_frames(path, (SIDE, SIDE, THICK), [board(0), board(1)], dict(enumerate(COLOURS)))
        print(path.name, SIDE, "by", SIDE, "by", THICK)
    shapes = {"ring": ring, "corners": corners, "dot": dot}
    wanted = [("ring", "gold"), ("ring", "red"), ("ring", "blue"), ("ring", "white"),
              ("corners", "amber"), ("corners", "green"), ("dot", "green")]
    (GAME / "marks").mkdir(exist_ok=True)
    for shape, colour in wanted:
        path = GAME / "marks" / f"{shape}_{colour}.vvx"
        if fresh(path, force):
            glow = {0: {"_type": "_emit", "_emit": 0.5}} if shape != "corners" else None
            vvx.write_frames(path, (TILE, TILE, 1), [shapes[shape]()], {0: MARKS[colour]}, glow)
            print("marks/" + path.name)


if __name__ == "__main__":
    main()
