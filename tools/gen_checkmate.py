#!/usr/bin/env python3
"""Makes Checkmate's chess pieces (games/checkmate): king, queen, rook,
bishop, knight and pawn, in ivory and in ebony, each a model of one frame
standing on a square of 20 voxels (15 across, the king 37 tall:
fine enough for a crown's points, a mitre's slit and a horse's ears). Turned pieces in clean voxels: each
level of a piece a square with its corners cut, a half width a level
(its profile), the crown, cross, battlements, mitre and horse's head set
on by hand. Odd boxes, so a piece stands in the middle of its cell.
Placeholders the owner may reshape: like every generator here it only
makes what is missing unless given --force. Plain Python, no numpy."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import vvx  # noqa: E402

GAME = Path(__file__).resolve().parent.parent / "games" / "checkmate"
W = 15         # every piece's box across and deep
C = W // 2     # its middle

SIDES = {
    "white": {"body": (232, 220, 192), "trim": (176, 132, 72)},
    "black": {"body": (58, 44, 38), "trim": (176, 132, 72)},
}
BODY, TRIM = 1, 2


def ring(r):
    """The cells of a level of half width r: a square, its corners cut."""
    cells = []
    for dx in range(-r, r + 1):
        for dy in range(-r, r + 1):
            if r >= 2 and abs(dx) + abs(dy) > r + r // 2:
                continue
            if r == 1 and abs(dx) + abs(dy) > 1:
                continue
            cells.append((C + dx, C + dy))
    return cells


def turned(profile, trim_levels=()):
    """Voxels of a piece turned from its profile, half widths bottom up."""
    out = []
    for z, r in enumerate(profile):
        colour = TRIM if z in trim_levels else BODY
        out += [(x, y, z, colour) for x, y in ring(r)]
    return out


# Every piece stands on the same foot: a wide base, a gold band, a step in.
FOOT = [6, 6, 6, 5, 4]
BAND = (2,)


def pawn():
    return turned(FOOT + [3, 2, 2, 2, 2, 3, 4, 2, 3, 4, 4, 4, 3, 2], trim_levels=BAND)


def rook():
    v = turned(FOOT + [4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 5, 6, 6], trim_levels=BAND + (15,))
    # battlements: a wall round the top two thick, merlons three wide with gaps of two
    top = len(FOOT) + 13
    for x, y in ring(6):
        dx, dy = x - C, y - C
        if max(abs(dx), abs(dy)) < 5:
            continue                                   # hollow inside
        v.append((x, y, top, BODY))
        along = dx if abs(dy) >= 5 else dy
        if (along + 7) % 5 < 3:
            v += [(x, y, top + 1, BODY), (x, y, top + 2, BODY)]
    return v


def bishop():
    profile = FOOT + [3, 3, 2, 2, 2, 2, 2, 2, 3, 4, 3, 2, 3, 4, 5, 5, 5, 4, 4, 3, 2]
    v = turned(profile, trim_levels=BAND + (14,))
    # the mitre's slit: a cut slanting across its front, two voxels deep
    base = len(FOOT) + 13
    cut = {(C + d, y, base + 3 + d) for d in range(-2, 3) for y in range(0, C)}
    cut |= {(C + d, y, base + 4 + d) for d in range(-2, 2) for y in range(0, C)}
    v = [p for p in v if (p[0], p[1], p[2]) not in cut]
    top = len(profile)
    v += [(C, C, top, TRIM), (C, C, top + 1, TRIM)]    # the bead on top
    v += [(x, y, top, TRIM) for x, y in ring(1)]
    return v


def lady(profile_top):
    return FOOT + [4, 3, 3, 2, 2, 2, 2, 2, 2, 2, 2, 3, 4, 3, 2, 3, 3] + profile_top


def queen():
    profile = lady([4, 4, 5, 5, 6])
    v = turned(profile, trim_levels=BAND + (17,))
    top = len(profile)
    # the crown: points round its rim, a dome within, a bead on it
    for x, y in ring(6):
        dx, dy = x - C, y - C
        if max(abs(dx), abs(dy)) == 6 or abs(dx) + abs(dy) >= 8:
            if (dx + dy) % 3 == 0:
                v += [(x, y, top, TRIM), (x, y, top + 1, TRIM)]
    for z, r in enumerate((4, 3, 2)):
        v += [(x, y, top + z, BODY) for x, y in ring(r)]
    v += [(C, C, top + 3, TRIM), (C, C, top + 4, TRIM)]
    return v


def king():
    profile = lady([4, 4, 5, 5, 5, 4, 3])
    v = turned(profile, trim_levels=BAND + (17, len(lady([])) + 4))
    top = len(profile)
    # the cross: a post three thick, its arms across
    for z in range(top, top + 7):
        for x in range(C - 1, C + 2) if z in (top + 3, top + 4) else (C,):
            v.append((x, C, z, TRIM))
    for x in (C - 3, C - 2, C + 2, C + 3):
        v += [(x, C, top + 3, TRIM), (x, C, top + 4, TRIM)]
    return v


# The horse's head seen from its right side: rows top first, the first
# column its back, the last its nose (+y, the way it faces); five voxels
# across (x), the ears and the cheeks its outer two.
HEAD = [
    "....##.......",
    "...####......",
    "..######.....",
    "..########...",
    ".###########.",
    ".############",
    "#############",
    "######..#####",
    "######...####",
    "#######......",
    "########.....",
    "########.....",
    ".########....",
    ".########....",
    "..########...",
    "..########...",
]


def knight():
    v = turned(FOOT + [4], trim_levels=BAND)
    foot = len(FOOT) + 1
    top = foot + len(HEAD) - 1
    for row, line in enumerate(HEAD):
        z = top - row
        for col, ch in enumerate(line):
            if ch != "#":
                continue
            y = col + 1                                # 1 the back, 13 the nose
            wide = 1 if row < 2 else 2                 # the ears stand apart
            for x in range(C - wide, C + wide + 1):
                if row < 2 and x == C:
                    continue
                v.append((x, y, z, BODY))
    # the mane down its back, the eyes either side
    for row in range(2, 13):
        v.append((C, 0 if row > 5 else 1, top - row, TRIM))
    v = [p for p in v if not (p[2] == top - 4 and p[1] == 9 and abs(p[0] - C) == 2)]
    v += [(C - 2, 9, top - 4, TRIM), (C + 2, 9, top - 4, TRIM)]
    return v


PIECES = {"king": king, "queen": queen, "rook": rook, "bishop": bishop, "knight": knight, "pawn": pawn}


def main():
    force = "--force" in sys.argv
    GAME.mkdir(parents=True, exist_ok=True)
    for side, colours in SIDES.items():
        palette = {BODY: colours["body"], TRIM: colours["trim"]}
        for name, make in PIECES.items():
            path = GAME / f"{side}_{name}.vvx"
            if path.exists() and not force:
                continue
            voxels = make()
            height = max(p[2] for p in voxels) + 1
            vvx.write_frames(path, (W, W, height), [voxels], palette)
            print("wrote", path)


if __name__ == "__main__":
    main()
