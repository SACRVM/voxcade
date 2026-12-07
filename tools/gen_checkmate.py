#!/usr/bin/env python3
"""Makes Checkmate's chess pieces (games/checkmate): king, queen, rook,
bishop, knight and pawn, in ivory and in ebony, each a model of one frame
standing on a square of 12 voxels. Turned pieces in clean voxels: each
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
W = 9          # every piece's box across and deep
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


def pawn():
    return turned([3, 3, 2, 1, 1, 1, 2, 2, 2, 1], trim_levels=(1,))


def rook():
    v = turned([3, 3, 2, 2, 2, 2, 2, 2, 3, 3], trim_levels=(1,))
    # battlements: the top's edge, every other cell standing two higher
    for x in range(C - 3, C + 4):
        for y in range(C - 3, C + 4):
            edge = max(abs(x - C), abs(y - C)) == 3
            if edge and (x, y) in ring(3) and (x + y) % 2 == 0:
                v += [(x, y, 10, BODY), (x, y, 11, BODY)]
    return v


def bishop():
    profile = [3, 3, 2, 1, 1, 1, 1, 2, 1, 2, 2, 2, 1, 1]
    v = turned(profile, trim_levels=(1, 7))
    # the mitre's slit: a cut slanting across its front
    cut = {(C + d, C - 2, 10 + d) for d in range(-1, 2)} | {(C + d, C - 2 + 0, 9 + d) for d in range(0, 1)}
    v = [p for p in v if (p[0], p[1], p[2]) not in cut]
    v.append((C, C, 14, TRIM))   # the bead on top
    return v


def queen():
    profile = [3, 3, 2, 2, 1, 1, 1, 1, 1, 2, 1, 2, 2, 3]
    v = turned(profile, trim_levels=(1, 9))
    # the crown's points round its rim
    for x, y in ring(3):
        if max(abs(x - C), abs(y - C)) == 3 and (x + y) % 2 == 0:
            v.append((x, y, 14, TRIM))
    v += [(C, C, 14, BODY), (C, C, 15, TRIM)]
    return v


def king():
    profile = [3, 3, 2, 2, 1, 1, 1, 1, 1, 2, 1, 2, 2, 3, 2]
    v = turned(profile, trim_levels=(1, 9))
    # the cross
    for z in range(15, 19):
        v.append((C, C, z, TRIM))
    v += [(C - 1, C, 17, TRIM), (C + 1, C, 17, TRIM)]
    return v


# The horse's head seen from its right side: rows top first, the first
# column its back, the last its nose (+y, the way it faces); each cell
# three voxels wide across (x), the mane one wider at its back.
HEAD = [
    "..##....",
    ".####...",
    ".######.",
    "########",
    "####.###",
    "####....",
    "#####...",
    ".####...",
]


def knight():
    v = turned([3, 3, 2, 2], trim_levels=(1,))
    top = 4 + len(HEAD) - 1
    for row, line in enumerate(HEAD):
        z = top - row
        for col, ch in enumerate(line):
            if ch != "#":
                continue
            y = col  # 0 the back, 7 the nose
            for x in range(C - 1, C + 2):
                v.append((x, y, z, BODY))
            if col <= 1 and z >= 6:
                v.append((C, y - 1 if y > 0 else y, z, TRIM))   # the mane down its back
    # the eyes, either side
    v = [p for p in v if not (p[2] == top - 2 and p[1] == 5 and p[0] != C)]
    v += [(C - 1, 5, top - 2, TRIM), (C + 1, 5, top - 2, TRIM)]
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
