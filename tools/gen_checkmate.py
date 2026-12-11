#!/usr/bin/env python3
"""Makes Checkmate's chess pieces (games/checkmate): king, queen, rook,
bishop, knight and pawn, in ivory and in ebony, each a model of one frame
standing on a square of 28 voxels. Every box is 21 across and deep (odd,
so a piece stands in the middle of its cell), its foot 17 to 19 wide; the
heights squat enough that a piece hides little of the one behind it: the
king 43 with its cross, the queen 40, the bishop 34, the knight 31, the
rook 27, the pawn 23.

Turned Staunton pieces in clean voxels: each level of a piece a round
disc (`disc`: the cells within r of the middle, so a wide level is an
honest round, a narrow one a clean octagon or square), a radius a level
(its profile, bottom up), balls and domes too; the crowns' points, the
battlements, the mitre's slit and the horse's head set on by hand. Both sides alike left to right; one colour a material (ivory or
ebony, gold trim), the engine doing the light. The knight faces +y.

Placeholders the owner may reshape: like every generator here it only
makes what is missing unless given --force. Plain Python, no numpy."""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import vvx  # noqa: E402

GAME = Path(__file__).resolve().parent.parent / "games" / "checkmate"
W = 21         # every piece's box across and deep
C = W // 2     # its middle

SIDES = {
    "white": {"body": (232, 220, 192), "trim": (176, 132, 72)},
    "black": {"body": (58, 44, 38), "trim": (176, 132, 72)},
}
BODY, TRIM = 1, 2


def disc(r):
    """The cells of a level of radius r about the middle: round for a wide
    one, a clean octagon or square for a narrow one (r 1 a 3 by 3 square,
    r 0 the middle alone), the same every quarter turn."""
    reach = int(r) + 1
    return [(C + dx, C + dy)
            for dx in range(-reach, reach + 1) for dy in range(-reach, reach + 1)
            if dx * dx + dy * dy <= r * r + r]


def turned(profile, z0=0):
    """Voxels of a piece turned from its profile: a radius a level bottom
    up, or (radius, colour) for a level of trim."""
    out = []
    for z, level in enumerate(profile):
        r, colour = level if isinstance(level, tuple) else (level, BODY)
        out += [(x, y, z0 + z, colour) for x, y in disc(r)]
    return out


# A bead of gold: a cross of five, a square of three, a cross of five.
BEAD = [(0.7, TRIM), (1, TRIM), (0.7, TRIM)]


def at_angles(dx, dy, count, half_width):
    """Whether a cell lies within half_width degrees of one of count ways
    spread evenly round the middle, the first straight ahead (+y): points
    and merlons placed alike every quarter turn."""
    a = math.degrees(math.atan2(dx, dy)) % (360 / count)
    return min(a, 360 / count - a) <= half_width


# Every piece stands on the same kind of foot: a broad plinth, a gold
# band set back from it, a torus, a cove into the stem.
def foot(r):
    return [r, r, (r - 1, TRIM), r - 2, r - 2, r - 3]


def collar():
    """Under a head: a ring, a wide gold disc, a ring, the neck."""
    return [4, (6, TRIM), 4, 3]


def pawn():
    head = [2, 3, 4, 4, 4, 4, 4, 3, 2]                          # a ball 9 tall: z 14..22
    return turned(foot(8) + [4, 4, 3, 3, 3, (5, TRIM), 3, 2] + head)


def rook():
    # a stout tower, a gold collar, the turret wider over it
    profile = foot(9) + [6, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, (6, TRIM), 7, 7, 7, 7]   # z 0..21
    v = turned(profile)
    top = len(profile)
    # the battlements: a wall two thick round a hollow, four crenels in it
    for x, y in disc(7):
        dx, dy = x - C, y - C
        if dx * dx + dy * dy <= 5 * 5 + 5:
            continue
        v += [(x, y, z, BODY) for z in range(top, top + 2)]
        if not at_angles(dx, dy, 4, 12):
            v += [(x, y, z, BODY) for z in range(top + 2, top + 5)]
    return v


def bishop():
    profile = foot(9) + [4, 4, 3, 3, 3, 3, 3, 3, 2, 2] + collar()[1:]      # z 0..18
    mitre = [3, 4, 4, 5, 5, 5, 5, 4, 4, 3, 2, 1]                           # z 19..30
    v = turned(profile + mitre)
    base = len(profile)
    # the slit: a cut across the mitre's front half, slanting down to its front
    # (+y); the back half stays whole and holds the tip on
    v = [p for p in v
         if not (p[2] >= base + 3 and p[1] >= C and p[2] - base + (p[1] - C) in (7, 8, 9))]
    v += turned(BEAD, z0=base + len(mitre))               # the bead: z 31..33
    return v


def queen():
    stem = foot(9) + [5, 5, 5, 4, 4, 4, 4, 3, 3, 3, 3, 3, 3, 3, 3, 3]   # z 0..21
    profile = stem + collar() + [4, 5, 5, 6, 6, 7, (7, TRIM), 7]        # z 22..33
    v = turned(profile)
    top = len(profile)
    # the coronet: eight points round the rim (each a block two high, its
    # outer middle a voxel higher), a dome within, a bead on the dome
    for x, y in disc(7):
        dx, dy = abs(x - C), abs(y - C)
        if dx * dx + dy * dy <= 5 * 5 + 5:
            continue
        straight = min(dx, dy) <= 1
        slanted = 4 <= dx <= 5 and 4 <= dy <= 5
        if straight or slanted:
            v += [(x, y, top, BODY), (x, y, top + 1, BODY)]
            if (straight and min(dx, dy) == 0 and max(dx, dy) == 7) or (dx == dy == 5):
                v.append((x, y, top + 2, BODY))
    v += turned([4, 3, 2] + BEAD, z0=top)                 # the dome, the bead to z top + 5
    return v


def king():
    stem = foot(9) + [5, 5, 5, 4, 4, 4, 4, 3, 3, 3, 3, 3, 3, 3]   # z 0..19
    profile = stem + collar() + [4, 5, 5, 6, 6, (7, TRIM), 6, 5, 3]   # z 20..32
    v = turned(profile)
    top = len(profile)
    v += turned([2, 1], z0=top)                           # the cross's foot
    # the cross, its arms four ways so it reads from above as from the side
    post = top + 2
    v += [(C, C, z, TRIM) for z in range(post, post + 8)]
    for d in range(1, 4):
        for z in (post + 4, post + 5):
            v += [(C + d, C, z, TRIM), (C - d, C, z, TRIM), (C, C + d, z, TRIM), (C, C - d, z, TRIM)]
    return v


# The horse's head and neck seen from its right side, top row first (z
# 30 down to 7): a column a voxel of y, the first its back, the nose to
# the right (+y). A digit is the half width across (x) there: the muzzle
# narrow, the cheeks wide, the edges rounded off; E an ear (two apart, a
# voxel between), e an ear's tip, m the mane standing out behind the neck.
HEAD = [
    # 012345678901234567890
    ".......e.............",   # z 30
    ".......EE............",
    "......mEE2...........",
    ".....m23332..........",
    ".....m234432.........",
    "....m23445432........",   # z 25
    "....m234554432.......",
    "....m2345554332......",
    "....m23455543322.....",
    "....m234555433222....",
    "....m2344544332222...",   # z 20
    "...m23344443322222...",
    "...m233333333222222..",
    "...m23333333322222...",
    "...m2333333...12221..",
    "...m2333333....111...",   # z 15
    "...m2333333..........",
    "...m23333333.........",
    "..m2333333333........",
    "..m23333333333.......",
    "..m233444444332......",   # z 10
    "...23344444433.......",
    "...234444444432......",
    "....3444444443.......",   # z 7
]
EYE = (12, 24)                      # (y, z) of the eyes, either side
NOSTRIL = (18, 18)                  # (y, z) of the nostrils, either side
MOUTH = (17, 16)                    # (z, y from) of the mouth's line, to the front


def knight():
    v = turned(foot(9) + [(6, TRIM)])                     # z 0..6: the foot, a gold socle
    top = 30
    widths = {}
    for row, line in enumerate(HEAD):
        z = top - row
        for y, ch in enumerate(line):
            if ch == ".":
                continue
            if ch in "Ee":
                v += [(C + s * d, y, z, BODY) for s in (-1, 1) for d in ((2,) if ch == "e" else (1, 2))]
            elif ch == "m":
                v += [(C, y, z, TRIM)]
            else:
                w = widths[y, z] = int(ch)
                v += [(x, y, z, BODY) for x in range(C - w, C + w + 1)]
    carve = set()
    # the mouth a groove along the muzzle's sides, the nostrils sunk in
    z, y0 = MOUTH
    carve |= {(C + s * widths[y, z], y, z) for s in (-1, 1) for y in range(y0, 21) if (y, z) in widths}
    y, z = NOSTRIL
    carve |= {(C + s * widths[y, z], y, z) for s in (-1, 1)}
    v = [p for p in v if p[:3] not in carve]
    y, z = EYE
    eyes = {(C + s * widths[y, z], y, z) for s in (-1, 1)}
    return [(x, y, z, TRIM if (x, y, z) in eyes else c) for x, y, z, c in v]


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
