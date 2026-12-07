#!/usr/bin/env python3
"""Makes Warriors of Vox's decor (games/warriorsofvox/decor/): barrels, crates, a
banner, a wall torch, chains, a cobweb, bones, candles, pillars, the
room's gate and a chest, all as .vvx.

The look of a dungeon crawl seen from above at a slant: chunky forms,
every material its own colour (the engine lights them, nothing painted),
stones of uneven size with chipped edges rather than a stack of even
cubes, wood in planks and staves of uneven width. The camera looks at
the models from a corner (yaw 45), so both sides that show are worked
alike. Each model is seeded: the same files every run.

Things standing on the floor face +y (south, towards the camera, where
things face unless turned); the pieces hung on a wall (banner, sconce,
chains, cobweb) have their back at +y: set them with `rotation = 0`
(north) against a wall's south face. A first result for the owner to
reshape in the voxel editor. Plain Python, no numpy.

    python3 tools/gen_warriorsofvox_decor.py"""

import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import figures  # noqa: E402
from figures import Fig, metal, save  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "games" / "warriorsofvox" / "decor"
figures.KEEP_EXISTING = False


def hexc(s):
    return tuple(int(s[i:i + 2], 16) for i in (1, 3, 5))


def glow(rgb, strength=1.0):
    figures.METALS[rgb] = {"_type": "_emit", "_emit": str(strength)}
    return rgb


def glass(rgb, see_through=0.5, rough=0.3):
    figures.METALS[rgb] = {"_type": "_glass", "_trans": str(see_through), "_rough": str(rough)}
    return rgb


# ---------------------------------------------------------------- colours

WALL = [hexc("#857a68"), hexc("#93866f"), hexc("#74695a"), hexc("#7d7767")]   # the walls' warm stone (gen_warriorsofvox_blocks.py)
MORTAR = hexc("#4a4238")
WOOD = hexc("#7a5230")
WOOD_DARK = hexc("#5c3c22")
WOOD_MID = hexc("#6b4729")
WOODS = [WOOD, WOOD_MID, WOOD_DARK]
IRON = metal(hexc("#3e4048"), 1.0, 0.4)
GOLD = metal(hexc("#d8a838"), 1.0, 0.3)
BONE = hexc("#e2d8bc")
HOLLOW = hexc("#241e1c")          # eye holes, a keyhole, a bung: the dark inside
CLOTH = hexc("#8e1c22")           # the banner's deep red
WAX = hexc("#efe6cf")
WICK = hexc("#2e2620")
FLAME = glow(hexc("#ff8a24"))
FLAME_TIP = glow(hexc("#ffe08a"))
PITCH = hexc("#3a2c22")           # a torch's head, wrapped and tarred
WEB = glass(hexc("#dfe2e8"), 0.45, 0.0)

MARK = (1, 2, 3)                  # stone not yet cut into blocks (`masonry`)

SIDES = ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))


def add(p, d, k=1):
    return (p[0] + d[0] * k, p[1] + d[1] * k, p[2] + d[2] * k)


def drop_none(f):
    for p in [p for p, c in f.v.items() if c is None]:
        del f.v[p]


# ----------------------------------------------------------------- masonry

def courses(rng, lo, hi, least, most):
    """Joints along one axis from `lo` to `hi`: pieces of uneven length."""
    joints, at = [], lo + rng.randint(least, most) - rng.randint(0, least)
    while at <= hi:
        joints.append(at)
        at += rng.randint(least, most)
    return joints


def segment(joints, c):
    return sum(1 for j in joints if j <= c)


def blocks_by_courses(rng, lo, hi, high=(4, 7), long=(5, 9)):
    """A block function: courses of uneven height, in each its own joints
    across x and y, so stones are of uneven length and no joint runs on."""
    zs = courses(rng, lo[2] + 1, hi[2], *high)
    rows = {}

    def block(p):
        c = segment(zs, p[2])
        if c not in rows:
            rows[c] = (courses(rng, lo[0], hi[0], *long), courses(rng, lo[1], hi[1], *long))
        xs, ys = rows[c]
        return (c, segment(xs, p[0]), segment(ys, p[1]))
    return block


# Stonework is laid flush, a line of mortar level with the stones, no groove
# between them, none set back, no edge chipped (the owner, 2026-12-07:
# relief on a stone wall turns restless at this size).
FLAT = True


def _mix(a, b, c, seed):
    h = (a * 73856093) ^ (b * 19349663) ^ (c * 83492791) ^ (seed * 2654435761)
    h = (h ^ (h >> 13)) * 1274126177 & 0xffffffff
    return ((h ^ (h >> 16)) & 0xffff) / 65536.0


def grain(c, p, strength=0.07, pits=0.025):
    """A stone's grain at the voxel p: a little lighter or darker in small
    irregular clouds, a pit now and then, as the walls' blocks have it
    (gen_warriorsofvox_blocks.py's `grain`): the stone's own look, no light
    painted on."""
    x, y, z = p
    cloud = (_mix((x + 1) // 2, (y + z) // 2, (z + 3 * x) // 3, 5) + _mix((x + y) // 3, (y + 2) // 2, z // 2, 12)) / 2
    k = 1 - strength if cloud < 0.34 else 1 + strength if cloud > 0.66 else 1.0
    if _mix(x, y, z, 18) < pits:
        k = 1 - 2.2 * strength
    return tuple(max(0, min(255, int(v * k + 0.5))) for v in c)


def masonry(f, block, tones, rng, sink=0.08, chip=0.5, keep_bottom=True):
    """Cuts the voxels marked MARK into stones: each `block(p)` a stone of
    one of `tones`; a groove a voxel deep between stones, the mortar at its
    foot; some stones set back a voxel; edges of stones chipped."""
    cells = {p for p, c in f.v.items() if c == MARK}
    ids = {p: block(p) for p in cells}
    colour, sunk = {}, {}
    for b in sorted(set(ids.values())):
        colour[b] = rng.choice(tones)
        sunk[b] = rng.random() < sink
    for p in cells:
        f.v[p] = colour[ids[p]]
    if FLAT:
        # A line of mortar between two stones, level with them: the voxel
        # whose neighbour to the east, the north or above is another stone.
        for p in cells:
            if any(ids.get(add(p, d), ids[p]) != ids[p] for d in ((1, 0, 0), (0, 1, 0), (0, 0, 1))):
                f.v[p] = MORTAR
            else:
                f.v[p] = grain(f.v[p], p)
        return
    solid = set(f.v)

    def open_sides(p):
        return [d for d in SIDES if add(p, d) not in solid and not (keep_bottom and d[2] == -1)]

    # Stones set back: their face voxels go where something stands behind.
    gone = set()
    for p in cells:
        if sunk[ids[p]]:
            for d in open_sides(p):
                if d[2] == 0 and add(p, d, -1) in cells:
                    gone.add(p)
    # Grooves: a face voxel whose neighbour along the face is another stone.
    mortar = set()
    for p in cells:
        for d in open_sides(p):
            if d[2] != 0:
                continue                                  # tops show stones by colour only
            for a in SIDES:
                if a[0] * d[0] + a[1] * d[1] + a[2] * d[2] != 0:
                    continue
                q = add(p, a)
                if q in cells and ids[q] != ids[p] and ids[q] < ids[p]:
                    gone.add(p)
                    if add(p, d, -1) in cells:
                        mortar.add(add(p, d, -1))
    for p in gone:
        f.v.pop(p, None)
    for p in mortar - gone:
        f.v[p] = MORTAR
    # Chips: a stone's corner on an edge of the model (open two ways and
    # beside another stone two ways) knocked off now and then.
    solid = set(f.v)
    for p in sorted(cells - gone):
        if f.v.get(p) not in tones:
            continue
        opens = [d for d in SIDES if add(p, d) not in solid and d[2] != -1]
        others = [a for a in SIDES if add(p, a) in gone or (add(p, a) in cells and ids[add(p, a)] != ids[p])]
        if len(opens) >= 2 and len(others) >= 2 and rng.random() < chip:
            del f.v[p]


# ------------------------------------------------------------------- wood

def barrel(f, base, axis, length, radius, rng, hoops=None, lid=True):
    """A barrel from `base` (its axis's low end; the other two the middle,
    floats) along `axis` ("x" or "z"): staves of uneven width in the wood
    tones, bellied, two iron hoops standing out, a lid sunk in its rim."""
    hoops = hoops or (1, length - 2)
    staves, at = [], rng.random() * 0.5
    while at < 2 * math.pi - 0.35:
        staves.append(at)
        at += rng.uniform(0.45, 0.75)
    tones = [WOODS[(i + rng.randint(0, 1)) % 3] for i in range(len(staves))]
    cu, cv = (base[1], base[2]) if axis == "x" else (base[0], base[1])
    reach = int(radius + 2)
    for t in range(length):
        r = radius - 0.75 + 0.75 * math.sin(math.pi * (t + 0.5) / length)
        for i in range(math.floor(cu) - reach, math.floor(cu) + reach + 1):
            for j in range(math.floor(cv) - reach, math.floor(cv) + reach + 1):
                u, v = i + 0.5 - cu, j + 0.5 - cv
                d = math.hypot(u, v)
                ring = t in hoops and d <= r + 0.6
                if d > r and not ring:
                    continue
                if lid and t == length - 1 and d <= r - 1.1:
                    continue
                if ring and d > r - 1:
                    c = IRON
                elif lid and t == length - 2 and d <= r - 1.1:
                    c = WOOD_MID if (i // 2) % 2 else WOOD
                else:
                    a = math.atan2(v, u) % (2 * math.pi)
                    c = tones[segment(staves, a) % len(tones)]
                f.put((i, j, base[2] + t) if axis == "z" else (base[0] + t, i, j), c)


def barrel_model(path):
    rng = random.Random(11)
    f = Fig((9, 9, 10))
    barrel(f, (4.5, 4.5, 0), "z", 10, 4.2, rng, hoops=(2, 7))
    save(path, (9, 9, 10), [f])


def barrels_model(path):
    rng = random.Random(12)
    size = (21, 16, 10)
    f = Fig(size)
    barrel(f, (5.5, 11.5, 0), "z", 10, 4.2, rng, hoops=(2, 7))
    barrel(f, (14.5, 12.0, 0), "z", 9, 4.0, rng, hoops=(1, 6))
    # The third lies in front along x, chocked on both sides.
    barrel(f, (6, 4.0, 4.0), "x", 10, 4.0, rng, hoops=(2, 7))
    f.put((15, 4, 4), HOLLOW)                      # its bung in the lid
    for x in (8, 13):
        f.box((x, 0, 0), (x + 1, 0, 0), WOOD_DARK)
        f.box((x, 7, 0), (x + 1, 7, 0), WOOD_DARK)
    save(path, size, [f])


def crate(f, lo, n, rng):
    """A crate `n` across: a frame of dark wood on its twelve edges, each
    side boards of uneven width with a groove between them and a dark
    brace from corner to corner; a corner of the frame knocked off."""
    hi = (lo[0] + n - 1, lo[1] + n - 1, lo[2] + n - 1)
    f.box(lo, hi, WOOD_MID)
    boards = {}
    for x in range(lo[0], hi[0] + 1):
        for y in range(lo[1], hi[1] + 1):
            for z in range(lo[2], hi[2] + 1):
                l = (x - lo[0], y - lo[1], z - lo[2])
                outer = [k for k in range(3) if l[k] in (0, n - 1)]
                if len(outer) >= 2:
                    f.v[(x, y, z)] = WOOD_DARK
                    continue
                if not outer:
                    continue
                k = outer[0]
                a, b = [l[j] for j in range(3) if j != k]
                flip = (k + l[k]) % 2
                if k != 2 and (n - 1 - b if flip else b) in (a, a - 1) and 1 <= a <= n - 2:
                    f.v[(x, y, z)] = WOOD_DARK            # the brace
                    continue
                along = b if k != 2 else a                # boards lie level on the sides
                key = (k, l[k])
                if key not in boards:
                    boards[key] = courses(rng, 2, n - 3, 2, 3)
                if along in boards[key]:
                    del f.v[(x, y, z)]                    # the groove between boards
                    continue
                f.v[(x, y, z)] = (WOOD, WOOD_MID)[segment(boards[key], along) % 2]
    for corner in [(lo[0], lo[1], hi[2]), (hi[0], lo[1], hi[2]), (lo[0], hi[1], hi[2]), (hi[0], hi[1], hi[2])]:
        if rng.random() < 0.4:
            f.v.pop(corner, None)


def crate_model(path):
    rng = random.Random(21)
    f = Fig((9, 9, 9))
    crate(f, (0, 0, 0), 9, rng)
    save(path, (9, 9, 9), [f])


def crates_model(path):
    rng = random.Random(22)
    size = (20, 13, 18)
    f = Fig(size)
    crate(f, (0, 3, 0), 9, rng)
    crate(f, (10, 1, 0), 9, rng)
    crate(f, (5, 2, 9), 9, rng)
    save(path, size, [f])


# ------------------------------------------------------------ on the wall

EMBLEM = [  # a key crossed with a blade, woven in gold, top row first
    "GGG.....G",
    "G.G....GG",
    "GGG...GG.",
    "...G.GG..",
    "....GG...",
    "...GGGG..",
    "..GG..GG.",
    ".GG.G..G.",
    "GG...G...",
    "G........",
]


def banner_model(path):
    """A banner of deep red cloth on an iron rod, gold woven along its
    edges and point and a key crossed with a blade on it; 2 deep, its back
    (+y) to the wall, the cloth's face at y 0."""
    size = (13, 2, 23)
    f = Fig(size)
    for x in range(1, 12):
        lowest = 1 + abs(x - 6)                          # the point
        for z in range(lowest, 21):
            f.put((x, 0, z), CLOTH)
        f.put((x, 0, lowest), GOLD)                      # the hem
        f.put((x, 0, 19), GOLD)
    for z in range(6, 20):
        f.put((1, 0, z), GOLD)
        f.put((11, 0, z), GOLD)
    f.v.pop((3, 0, 3), None)                             # a tear by the point
    f.v.pop((4, 0, 3), None)
    for row, line in enumerate(EMBLEM):
        for i, ch in enumerate(line):
            if ch == "G":
                f.put((2 + i, 0, 17 - row), GOLD)
    f.box((0, 0, 20), (12, 0, 20), IRON)                 # the rod through the cloth's top
    for x in (0, 12):                                    # its ends on brackets to the wall
        f.box((x, 0, 21), (x, 1, 21), IRON)
        f.put((x, 1, 20), IRON)
    save(path, size, [f])


def sconce_model(path):
    """A torch in an iron bracket out of the wall (+y the wall): a plate,
    an arm, a ring round the torch, the torch's tarred head, a flame."""
    size = (5, 6, 12)
    f = Fig(size)
    f.box((1, 5, 2), (3, 5, 7), IRON)                    # the plate on the wall
    f.put((2, 5, 1), IRON)
    f.put((2, 5, 8), IRON)
    f.box((2, 3, 5), (2, 4, 5), IRON)                    # the arm
    f.put((2, 4, 3), IRON)                               # the strut under it
    f.put((2, 3, 4), IRON)
    for p in ((1, 2, 5), (3, 2, 5), (2, 1, 5), (1, 1, 5), (3, 1, 5), (1, 3, 5), (3, 3, 5)):
        f.put(p, IRON)                                   # the ring round the torch
    f.box((2, 2, 1), (2, 2, 7), WOOD)                    # the torch
    f.box((1, 1, 7), (3, 3, 8), PITCH)
    for p in ((1, 1, 7), (3, 3, 7), (1, 3, 7), (3, 1, 7)):
        f.v.pop(p)
    f.box((2, 1, 9), (2, 3, 9), FLAME)
    f.box((1, 2, 9), (3, 2, 9), FLAME)
    f.put((2, 2, 10), FLAME)
    f.put((2, 2, 11), FLAME_TIP)
    save(path, size, [f])


def chain(f, c, top, links, ends):
    """A chain hanging from `top` down: links 4 tall one in three overlapping,
    face-on (3 wide, a hole) and side-on (1 wide, through the hole) in turn."""
    z = top
    for i in range(links):
        z0 = z - 3
        if i % 2 == 0:
            f.box((c - 1, 0, z0), (c + 1, 0, z), IRON)
            f.v.pop((c, 0, z0 + 1))
            f.v.pop((c, 0, z0 + 2))
            for x in (c - 1, c + 1):
                for zz in (z0, z):
                    f.v.pop((x, 0, zz))
        else:
            f.box((c, 0, z0), (c, 1, z), IRON)
            f.v.pop((c, 1, z0 + 1), None)
            f.v.pop((c, 1, z0 + 2), None)
        z -= 3
    ends(f, c, z)


def chains_model(path):
    """Two chains from rings on the wall, one long ending in a cuff, one
    short ending in a hook; 2 deep, the back (+y) to the wall."""
    size = (9, 2, 24)
    f = Fig(size)

    def cuff(f, c, z):
        f.box((c - 2, 0, z - 3), (c + 2, 1, z), IRON)
        f.box((c - 1, 0, z - 2), (c + 1, 1, z - 1), None)
        drop_none(f)

    def hook(f, c, z):
        f.box((c, 0, z - 3), (c, 0, z), IRON)
        f.box((c, 0, z - 3), (c + 2, 0, z - 3), IRON)
        f.put((c + 2, 0, z - 2), IRON)

    for c, links, end in ((2, 6, cuff), (6, 4, hook)):
        f.box((c - 1, 1, 22), (c + 1, 1, 23), IRON)      # the ring's plate on the wall
        f.put((c, 0, 23), IRON)
        chain(f, c, 22, links, end)
    save(path, size, [f])


def line(f, a, b, c):
    """A line of voxels from a to b (x, z) at y 0."""
    n = max(abs(b[0] - a[0]), abs(b[1] - a[1]), 1)
    for i in range(round(n) + 1):
        t = i / n
        f.put((round(a[0] + (b[0] - a[0]) * t), 0, round(a[1] + (b[1] - a[1]) * t)), c)


def cobweb_model(path):
    """A web in a wall's top left corner: strands from the corner at
    uneven angles, threads across them sagging; 1 deep."""
    size = (12, 1, 12)
    f = Fig(size)
    corner = (0, 11)
    angles = [8, 41, 63, 86]
    lengths = [11, 11.5, 9.5, 11]
    spokes = [(corner[0] + L * math.sin(math.radians(a)), corner[1] - L * math.cos(math.radians(a)) + 0.0)
              for a, L in zip(angles, lengths)]
    # spokes run from the corner out: angle from straight down
    for (sx, sz) in spokes:
        line(f, corner, (sx, sz), WEB)
    for k, r in enumerate((4.5, 8.5)):
        pts = [(corner[0] + r * math.sin(math.radians(a)), corner[1] - r * math.cos(math.radians(a))) for a in angles]
        for (ax, az), (bx, bz) in zip(pts, pts[1:]):
            mid = ((ax + bx) / 2 + 0.4, (az + bz) / 2 - 0.4 - 0.2 * k)
            line(f, (ax, az), mid, WEB)
            line(f, mid, (bx, bz), WEB)
    save(path, size, [f])


# ----------------------------------------------------------- on the floor

def long_bone(f, a, b, z=0):
    """A bone from a to b (x, y) on the floor: a shaft, a knuckle of two
    voxels across at each end."""
    line_xy(f, a, b, z, BONE)
    dx, dy = (b[0] - a[0]), (b[1] - a[1])
    side = (0, 1) if abs(dx) >= abs(dy) else (1, 0)
    for p in (a, b):
        f.put((p[0] + side[0], p[1] + side[1], z), BONE)
        f.put((p[0] - side[0], p[1] - side[1], z), BONE)


def line_xy(f, a, b, z, c):
    n = max(abs(b[0] - a[0]), abs(b[1] - a[1]), 1)
    for i in range(n + 1):
        t = i / n
        f.put((round(a[0] + (b[0] - a[0]) * t), round(a[1] + (b[1] - a[1]) * t), z), c)


def bones_model(path):
    """A skull looking out (+y), dark eyes and nose, a jaw; bones strewn."""
    size = (11, 9, 5)
    f = Fig(size)
    f.rbox((5, 3, 1), (9, 7, 4), BONE)                   # the cranium
    f.box((6, 6, 0), (8, 8, 1), BONE)                    # the face and jaw
    f.v.pop((6, 8, 0))
    f.v.pop((8, 8, 0))
    f.put((6, 7, 2), BONE)
    f.put((8, 7, 2), BONE)
    for p in ((6, 8, 2), (8, 8, 2)):                     # the eyes, set into the face
        f.put(p, HOLLOW)
    f.put((7, 8, 1), HOLLOW)                             # the nose
    f.put((7, 8, 2), BONE)
    f.put((7, 8, 0), BONE)                               # the teeth
    long_bone(f, (1, 1), (6, 2))
    long_bone(f, (1, 7), (3, 3))
    long_bone(f, (9, 1), (10, 6), z=0)
    long_bone(f, (2, 5), (6, 6), z=1)                    # lying across another
    f.put((2, 5, 0), BONE)
    save(path, size, [f])


def candle(f, x, y, high, wide, drips):
    f.box((x, y, 1), (x + wide - 1, y + wide - 1, high), WAX)
    f.put((x, y, high + 1), WICK)
    f.put((x, y, high + 2), FLAME)
    f.put((x, y, high + 3), FLAME_TIP)
    for p in drips:
        f.put(p, WAX)


def candles_model(path):
    """Four candles of different heights in their own wax on the floor,
    drips down their sides, each a flame."""
    size = (7, 7, 10)
    f = Fig(size)
    for p in ((1, 1), (2, 1), (3, 1), (4, 1), (0, 2), (1, 2), (2, 2), (3, 2), (4, 2), (5, 2),
              (0, 3), (1, 3), (2, 3), (3, 3), (4, 3), (5, 3), (6, 3), (1, 4), (2, 4), (3, 4),
              (4, 4), (5, 4), (6, 4), (1, 5), (2, 5), (3, 5), (4, 5), (5, 5), (2, 6), (3, 6), (5, 0)):
        f.put((p[0], p[1], 0), WAX)                      # the puddle
    candle(f, 1, 3, 6, 2, [(0, 3, 4), (0, 3, 3), (1, 5, 2)])
    candle(f, 4, 3, 4, 2, [(6, 4, 2), (5, 5, 3)])
    candle(f, 2, 1, 2, 1, [])
    candle(f, 4, 1, 3, 1, [(5, 1, 1)])
    save(path, size, [f])


# ----------------------------------------------------------------- pillars

def pillar(f, cx, cy, top, rng):
    """A pillar on (cx, cy), the middle of a 12-wide footprint: a stepped
    base, an octagonal shaft, a capital, all of uneven stones."""
    x0, y0 = cx - 6, cy - 6
    f.rbox((x0, y0, 0), (x0 + 11, y0 + 11, 2), MARK, bevel=1, axes=2)
    f.rbox((x0 + 1, y0 + 1, 3), (x0 + 10, y0 + 10, 4), MARK, bevel=2, axes=2)
    f.rbox((x0 + 2, y0 + 2, 5), (x0 + 9, y0 + 9, min(top, 24)), MARK, bevel=2, axes=2)
    if top >= 25:
        f.rbox((x0 + 1, y0 + 1, 25), (x0 + 10, y0 + 10, 26), MARK, bevel=2, axes=2)
        f.rbox((x0, y0, 27), (x0 + 11, y0 + 11, 29), MARK, bevel=1, axes=2)
    return (x0, y0, 0), (x0 + 11, y0 + 11, 29)


def pillar_model(path):
    rng = random.Random(31)
    f = Fig((12, 12, 30))
    lo, hi = pillar(f, 6, 6, 29, rng)
    courses_of = blocks_by_courses(rng, lo, hi)
    masonry(f, lambda p: (99, int(p[0] >= 7), 0) if p[2] >= 27 else courses_of(p), WALL, rng)
    for p in ((0, 2, 29), (1, 0, 29), (11, 9, 29), (10, 11, 29), (11, 10, 29), (0, 1, 28)):
        f.v.pop(p, None)                                  # the capital's corners knocked
    save(path, (12, 12, 30), [f])


def pillar_broken_model(path):
    """The same pillar broken off about 14 up, its top jagged, chunks of it
    lying round its foot."""
    rng = random.Random(32)
    size = (22, 20, 17)
    f = Fig(size)
    lo, hi = pillar(f, 10, 11, 18, rng)
    # The break: each column ends at its own height, higher on one side.
    for (x, y, z) in [p for p in f.v]:
        h = 12 + (x - 4) * 0.25 + (y - 5) * 0.15 + rng.uniform(-1.3, 1.3)
        if z > h:
            del f.v[(x, y, z)]
    chunks = [((1, 2, 0), (4, 5, 2)), ((16, 2, 0), (20, 5, 1)), ((17, 7, 0), (19, 9, 2)), ((2, 15, 0), (4, 17, 1))]
    for a, b in chunks:
        f.rbox(a, b, MARK, bevel=1)
    f.put((6, 3, 0), MARK)
    f.put((15, 17, 0), MARK)
    masonry(f, blocks_by_courses(rng, (0, 0, 0), (21, 19, 18)), WALL, rng, chip=0.45)
    f.tidy()
    save(path, size, [f])


# -------------------------------------------------------------------- gate

# The walls' own stonework for a model that stands in a wall (the blocks'
# generator lays the same: gen_warriorsofvox_blocks.py's `masonry` and
# `wall_crown`): courses at the wall's heights, a line of mortar under each
# and between two stones, the stones' upper corners worn, the wall's tones.
WALL_STONE = WALL + [hexc("#8a7660")]
COPING = [hexc("#9a917f"), hexc("#a39a86"), hexc("#8f8674")]
JOINT = hexc("#55535b")
COURSE_FROM = (0, 5, 10)              # where a course begins, in every 16 up


PLINTH = [hexc("#5f574b"), hexc("#685f51")]


def wall_stone(f, rng, cells, own=None, plinth=False):
    """Paints `cells` of f as the wall is built. `own(p)` gives a stone of
    its own for a cell (a wedge of an arch's ring) or None; `plinth`: its
    lowest course of the wall's foot's dark stones."""
    solid = set(f.v)
    cuts, tones, worn = {}, {}, {}

    def cut(key, run):
        """The stone `run` lies in along a face's course: (its number, is
        its last column, is its first or last-but-one)."""
        if key not in cuts:
            at, ends = rng.randint(-3, 0), []
            while at < 64:
                at += rng.randint(3, 4) if rng.random() < 0.15 else rng.randint(6, 11)
                ends.append(at - 1)
            cuts[key] = ends
        ends = cuts[key]
        i = next(k for k, e in enumerate(ends) if run <= e)
        first = ends[i - 1] + 1 if i else -99
        return i, run == ends[i], run in (first, ends[i] - 1)

    def chance(table, key, odds):
        if key not in table:
            table[key] = rng.random() < odds
        return table[key]

    for p in sorted(cells):
        x, y, z = p
        mine = own(p) if own else None
        if mine is not None:
            other = any(add(p, d) in cells and own(add(p, d)) != mine for d in ((1, 0, 0), (0, 0, 1)))
            if mine not in tones:
                tones[mine] = rng.choice(WALL_STONE)
            f.v[p] = MORTAR if other else grain(tones[mine], p)
            continue
        z0 = z // 16 * 16 + max(c for c in COURSE_FROM if c <= z % 16)
        top = z + 1 == z // 16 * 16 + ([c for c in COURSE_FROM if c > z % 16] + [16])[0]
        # The face it shows: front or back before a side.
        if add(p, (0, -1, 0)) not in solid:
            face, run = "front", x
        elif add(p, (0, 1, 0)) not in solid:
            face, run = "back", x
        else:
            face, run = ("west" if add(p, (-1, 0, 0)) not in solid else "east"), y
        key = (z0, face, x if face in ("west", "east") else 0)
        i, last, corner = cut(key, run)
        if z == z0 or last or (top and corner and chance(worn, key + (i, run), 0.55)):
            f.v[p] = MORTAR
        else:
            if key + (i,) not in tones:
                tones[key + (i,)] = rng.choice(PLINTH if plinth and z0 == 0 else WALL_STONE)
            f.v[p] = grain(tones[key + (i,)], p)


def coping(f, z):
    """Coping stones over the top at z and z + 1, as the wall's crown has
    them: 8 across and deep, a joint a voxel lower along their west and
    south edges."""
    w, d = f.size[0], f.size[1]
    for x in range(w):
        for y in range(d):
            f.v[(x, y, z)] = grain(JOINT, (x, y, z), 0.08, 0.0)
            if x % 8 and y % 8:
                tone = COPING[(x // 8 * 5 + y // 8 * 3) % len(COPING)]
                f.v[(x, y, z)] = f.v[(x, y, z + 1)] = grain(tone, (x, y, z + 1))
            else:
                f.v.pop((x, y, z + 1), None)


def gate_model(path, arch_path):
    """The camp's way out, in two files: the arch (`arch_path`), which a
    level sets down baked, so it is the level's voxels and lit as the wall
    round it; and the portcullis in it (`path`), the gate's own model, in a
    box of the same size so both stand on the same spot.

    The arch is the wall itself with an arch in it. As wide as
    the gap of three cells it stands in (48), as deep as the wall (16) and
    as high (32), built as the wall is, its courses and its coping running
    on from the wall's on both sides; its opening 24 wide and 26 high, a
    ring of wedge stones round it and a lighter keystone; a portcullis of
    iron bars in a slot in its middle, shut (0) and raised into the arch
    (1), only its spikes below. The pivot the middle of its foot."""
    rng = random.Random(41)
    size = (48, 16, 32)
    W, D, H = size
    mid, spring, r_in, r_out = W / 2, 14.0, 12.0, 15.5
    left, right = int(mid - 12), int(mid + 11)            # the opening's first and last column

    def opening(x, z):
        dx = x + 0.5 - mid
        return left <= x <= right and (z + 0.5 <= spring or math.hypot(dx, z + 0.5 - spring) <= r_in)

    def ring(x, z):
        d = math.hypot(x + 0.5 - mid, z + 0.5 - spring)
        return z + 0.5 > spring and r_in < d <= r_out

    wall = Fig(size)
    for x in range(W):
        for z in range(H - 2):
            if not opening(x, z):
                for y in range(D):
                    wall.put((x, y, z), MARK)
    # The ring's own stones: wedges by the angle, of uneven width.
    cuts, a = [], rng.uniform(0.1, 0.2)
    while a < math.pi:
        cuts.append(a)
        a += rng.uniform(0.2, 0.3)

    def wedge(p):
        x, _, z = p
        if ring(x, z):
            return ("ring", segment(cuts, math.atan2(z + 0.5 - spring, x + 0.5 - mid)))
        return None
    wall_stone(wall, rng, set(wall.v), wedge, plinth=True)
    coping(wall, H - 2)
    # The keystone, of the coping's lighter stone.
    for x in range(int(mid) - 2, int(mid) + 2):
        for z in range(26, 30):
            if not opening(x, z) and not (z == 29 and x in (int(mid) - 2, int(mid) + 1)):
                for y in range(0, D):
                    wall.v[(x, y, z)] = grain(COPING[1], (x, y, z))

    bars = tuple(left + 1 + 5 * i for i in range(5))      # each 2 wide: x and x + 1
    slot = D // 2 - 1                                     # the bars' two rows deep

    def portcullis(f, bottom, under):
        for x in bars:
            for z in range(bottom + 1, 26):
                for xx in (x, x + 1):
                    for y in (slot, slot + 1):
                        f.put((xx, y, z), IRON, under)
            f.put((x, slot, bottom), IRON, under)         # the spike, front half
            f.put((x + 1, slot + 1, bottom), IRON, under)
        for z in (bottom + 6, bottom + 13, bottom + 20):
            for x in range(left, right + 1):
                f.put((x, slot + 2, z), IRON, under)
            for x in bars:                                # rivets where they cross
                f.put((x, slot + 3, z), IRON, under)
                f.put((x + 1, slot + 3, z), IRON, under)

    save(arch_path, size, [wall])
    shut = Fig(size)
    portcullis(shut, 0, True)
    raised = Fig(size)
    portcullis(raised, 21, True)
    save(path, size, [shut, raised])


# ------------------------------------------------------------------- chest

def chest_model(path):
    """A chest of planks bound in iron, a gold lock in front (+y): shut (0)
    and open (1), its lid stood up behind and gold inside."""
    rng = random.Random(51)
    size = (12, 13, 15)
    planks = courses(rng, 1, 5, 2, 3)

    def body(f):
        for x in range(12):
            for y in range(3, 12):
                for z in range(0, 6):
                    f.put((x, y, z), WOODS[segment(planks, z) % 2 * 2])
        f.box((2, 5, 2), (9, 9, 5), None)                 # hollow inside, walls 2 thick
        drop_none(f)
        for z in planks:                                  # grooves between planks
            for x in range(1, 11):
                f.v.pop((x, 11, z), None)
                f.v.pop((x, 3, z), None)
            for y in range(4, 11):
                f.v.pop((0, y, z), None)
                f.v.pop((11, y, z), None)
        for x in (2, 9):                                  # bands round it
            for z in range(0, 6):
                f.v[(x, 11, z)] = IRON
                f.v[(x, 3, z)] = IRON
        for x, y in ((0, 3), (11, 3), (0, 11), (11, 11)):  # corner irons
            for z in range(0, 6):
                f.v[(x, y, z)] = IRON
        for y in range(3, 12):
            for x in (2, 9):
                f.v[(x, y, 0)] = IRON

    def lid(f, at, upright):
        cells = {}
        for x in range(12):
            for a in range(9):                            # along the depth
                for b in range(3):                        # its thickness
                    if (a in (0, 8)) and b == 2:
                        continue                          # rounded over
                    cells[(x, a, b)] = WOOD
        for (x, a, b) in list(cells):
            if x in (2, 9) or (x in (0, 11) and a in (0, 8)):
                cells[(x, a, b)] = IRON
        for (x, a, b), c in cells.items():
            if upright:
                f.put((x, at[1] + b, at[2] + a), c)       # stood up, its inside to the front
            else:
                f.put((x, at[1] + a, at[2] + b), c)

    shut = Fig(size)
    body(shut)
    lid(shut, (0, 3, 6), False)
    shut.box((5, 12, 3), (6, 12, 6), GOLD)                # the lock
    shut.put((5, 12, 4), HOLLOW)

    open_ = Fig(size)
    body(open_)
    lid(open_, (0, 0, 5), True)
    open_.box((2, 5, 3), (9, 9, 3), GOLD)                 # gold inside, heaped
    open_.box((3, 6, 4), (6, 8, 4), GOLD)
    open_.box((7, 5, 4), (8, 7, 4), GOLD)
    open_.put((4, 7, 5), GOLD)
    open_.box((5, 12, 3), (6, 12, 4), GOLD)               # the lock's lower half
    save(path, size, [shut, open_])


# ------------------------------------------------------- the missions' own

RUNE = glow(hexc("#7fd0ff"))
PORTAL = glow(hexc("#5aa8ff"), 0.8)
PORTAL_CORE = glow(hexc("#c8ecff"))
EMBERS = glow(hexc("#ff7a20"))
COAL = hexc("#2a2224")
BASALT = hexc("#3a3236")
LINEN = hexc("#b8ab8c")
ROCKS = [hexc("#5a5249"), hexc("#665d52"), hexc("#4e4740")]


def waystone_model(path):
    """A standing stone, a rune cut in its face that glows: where the
    heroes come in, and the way home."""
    size = (10, 8, 22)
    f = Fig(size)
    rng = random.Random(41)
    f.rbox((1, 1, 0), (8, 6, 3), WALL[2])                # a footing of stone
    f.rbox((2, 2, 4), (7, 5, 20), MARK)
    masonry(f, blocks_by_courses(rng, (2, 2, 4), (7, 5, 20), (5, 8), (6, 9)), WALL, rng, sink=0, chip=0.3)
    drop_none(f)
    f.put((4, 2, 21), WALL[0])
    f.put((5, 2, 21), WALL[0])
    for z in range(8, 17):                                # the rune down its face (+y)
        f.put((4 if z % 4 else 5, 6, z), RUNE)
    f.put((5, 6, 12), RUNE)
    f.put((3, 6, 14), RUNE)
    save(path, size, [f])


def waygate_model(path):
    """An arch of stone the size of a doorway; the second frame its
    opening alight: the way back to the camp, open once the mission's
    lord has fallen."""
    size = (36, 6, 40)
    rng = random.Random(43)
    arch = Fig(size)
    for x0 in (0, 29):                                   # the two posts
        arch.box((x0, 0, 0), (x0 + 6, 5, 33), MARK)
    arch.box((0, 0, 34), (35, 5, 39), MARK)              # the lintel
    masonry(arch, blocks_by_courses(rng, (0, 0, 0), (35, 5, 39), (4, 7), (4, 8)), WALL, rng, sink=0.05, chip=0.4)
    drop_none(arch)
    for x in range(10, 26, 5):                           # runes along the lintel
        arch.put((x, 5, 36), RUNE)
        arch.put((x + 1, 5, 37), RUNE)
    lit = Fig(size)
    lit.v = dict(arch.v)
    for x in range(7, 29):
        for z in range(0, 34):
            edge = x in (7, 28) or z in (0, 33)
            lit.put((x, 3, z), PORTAL if edge or rng.random() < 0.8 else PORTAL_CORE)
    save(path, size, [arch, lit])


def coffin_model(path):
    """A stone coffin, its lid askew, linen showing in the gap."""
    size = (14, 24, 9)
    f = Fig(size)
    rng = random.Random(47)
    f.box((1, 1, 0), (12, 22, 6), MARK)
    masonry(f, blocks_by_courses(rng, (1, 1, 0), (12, 22, 6), (3, 4), (5, 9)), WALL, rng, sink=0, chip=0.3)
    drop_none(f)
    f.box((3, 3, 6), (10, 20, 6), LINEN)                 # what lies in it
    f.rbox((0, 4, 7), (11, 23, 8), WALL[1], axes=2)      # the lid pushed aside
    save(path, size, [f])


def brazier_model(path):
    """An iron bowl on three legs, coals glowing in it: a light of the
    ruin's."""
    size = (11, 11, 14)
    f = Fig(size)
    for x, y in ((1, 1), (9, 1), (5, 9)):
        f.box((x, y, 0), (x, y, 8), IRON)                # the legs
    f.box((1, 1, 9), (9, 9, 9), IRON)                    # the bowl
    for x in range(1, 10):
        for y in range(1, 10):
            if x in (1, 9) or y in (1, 9):
                f.put((x, y, 10), IRON)
                f.put((x, y, 11), IRON)
    for (x, y), c in ((p, COAL) for p in ((2, 2), (5, 3), (7, 7), (3, 6))):
        f.put((x, y, 10), c)
    f.box((2, 2, 10), (8, 8, 10), EMBERS, under=True)
    for p in ((4, 4, 11), (5, 5, 11), (6, 4, 11), (5, 6, 12), (4, 5, 12)):
        f.put(p, FLAME)
    f.put((5, 5, 13), FLAME_TIP)
    save(path, size, [f])


def campfire_model(path):
    """The camp's fire, to the heroes' measure (they stand 32 tall): a ring
    of fieldstones 23 across, logs stood together over the embers, flames
    as high as a hero's chest. Four frames: the flames flicker, the rest
    stands."""
    size = (23, 23, 20)
    c = 11
    base = Fig(size)
    rng = random.Random(71)
    # The ring: a dozen stones of uneven size round the pit.
    for i in range(12):
        a = i / 12 * math.tau + rng.uniform(-0.08, 0.08)
        x, y = c + 9.0 * math.cos(a), c + 9.0 * math.sin(a)
        w, h, tone = rng.choice((1, 1, 2)), rng.choice((2, 3, 3)), rng.choice(WALL)
        for px in range(int(x) - 1, int(x) + w + 1):
            for py in range(int(y) - 1, int(y) + w + 1):
                for z in range(h - (1 if (px + py) % 3 == 0 else 0)):
                    base.put((px, py, z), grain(tone, (px, py, z)))
    # The pit: ash, coals, embers glowing between them.
    for x in range(size[0]):
        for y in range(size[1]):
            d = math.hypot(x - c, y - c)
            if d <= 6.5:
                base.put((x, y, 0), EMBERS if rng.random() < 0.45 and d < 5 else COAL, under=True)
    # Logs stood together: from the pit's edge up to the middle.
    for i in range(5):
        a = i / 5 * math.tau + 0.3
        for s in range(0, 11):
            k = s / 10
            r, z = 6.5 * (1 - k) + 0.8 * k, 1 + 9 * k
            x, y = c + r * math.cos(a), c + r * math.sin(a)
            tone = COAL if k > 0.55 else WOODS[i % 3]
            for dx in (0, 1):
                for dz in (0, 1):
                    base.put((int(x) + dx, int(y), int(z) + dz), tone)
    frames = []
    for k in range(4):
        f = Fig(size)
        f.v = dict(base.v)
        fr = random.Random(73 + k)
        # Tongues of flame: each a column leaning a little, of its own height.
        for _ in range(9):
            a, r = fr.uniform(0, math.tau), fr.uniform(0, 3.5)
            x, y = c + r * math.cos(a), c + r * math.sin(a)
            high = int(15 - r * 2 + fr.uniform(-2, 3))
            lean = (fr.uniform(-0.12, 0.12), fr.uniform(-0.12, 0.12))
            for z in range(2, max(4, high)):
                px, py = int(x + lean[0] * z), int(y + lean[1] * z)
                tip = z >= high - 3
                f.put((px, py, z), FLAME_TIP if tip else FLAME)
                if not tip and z < high - 5:
                    f.put((px + 1, py, z), FLAME)
        frames.append(f)
    save(path, size, frames)


def rubble_model(path):
    """Stones fallen from the walls, three or four, lying on each other."""
    size = (14, 12, 6)
    f = Fig(size)
    rng = random.Random(53)
    for x0, y0, w, d, h in ((1, 2, 5, 4, 3), (6, 1, 4, 3, 2), (4, 6, 6, 4, 3), (7, 4, 3, 3, 5)):
        c = rng.choice(WALL)
        f.box((x0, y0, 0 if h < 5 else 2), (x0 + w - 1, y0 + d - 1, h - 1), c)
        f.v.pop((x0, y0, h - 1), None)
    save(path, size, [f])


GRASS_BLADES = [hexc("#5d8c3b"), hexc("#6a9a42"), hexc("#4f7a34")]


def tuft_model(path, seed):
    """Longer grass where the lawn meets a path: a handful of blades one
    or two voxels tall, no two tufts alike."""
    rng = random.Random(seed)
    size = (5, 5, 2)
    f = Fig(size)
    for _ in range(rng.randint(4, 6)):
        x, y = rng.randint(0, 4), rng.randint(0, 4)
        c = rng.choice(GRASS_BLADES)
        f.put((x, y, 0), c)
        if rng.random() < 0.45:
            f.put((x, y, 1), c)
    save(path, size, [f])


def fieldstone_model(path, seed):
    """A stone lying at a path's edge: a low lump, a smaller one on it or
    beside it, of the walls' stone."""
    rng = random.Random(seed)
    size = (5, 4, 2)
    f = Fig(size)
    c = rng.choice(WALL)
    w, d = rng.randint(3, 4), rng.randint(2, 3)
    for x in range(w):
        for y in range(d):
            if (x, y) not in ((0, 0), (w - 1, d - 1)) or rng.random() < 0.4:
                f.put((x, y, 0), grain(c, (x, y, seed)))
    for x in range(1, w - 1):
        f.put((x, rng.randint(0, d - 1), 1), grain(c, (x, 1, seed + 1)))
    if rng.random() < 0.6:
        f.put((4, 3, 0), grain(rng.choice(WALL), (4, 3, seed)))
    save(path, size, [f])


def lava_rock_model(path):
    """Basalt standing out of the lava: three or four square columns of
    uneven height close together, flat on top as basalt breaks, the rock
    glowing where it meets the lava. (A cone of it read as a heap.)"""
    size = (13, 13, 14)
    f = Fig(size)
    rng = random.Random(59)
    for x0, y0, w, d, h in ((1, 2, 5, 5, 11), (6, 1, 4, 5, 7), (5, 6, 5, 5, 14), (1, 7, 4, 4, 5), (10, 5, 3, 4, 4)):
        tone = BASALT if rng.random() < 0.7 else ROCKS[2]
        for x in range(x0, x0 + w):
            for y in range(y0, y0 + d):
                for z in range(h):
                    f.put((x, y, z), grain(tone, (x, y, z), 0.09, 0.02))
        # Its foot in the lava glows, and a crack up one side.
        for x in range(x0, x0 + w):
            for y in range(y0, y0 + d):
                if (x in (x0, x0 + w - 1) or y in (y0, y0 + d - 1)) and rng.random() < 0.6:
                    f.put((x, y, 0), EMBERS)
        cx = rng.randint(x0, x0 + w - 1)
        for z in range(1, rng.randint(2, max(3, h // 2))):
            f.put((cx, y0, z), EMBERS)
    save(path, size, [f])


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    barrel_model(OUT / "barrel.vvx")
    barrels_model(OUT / "barrels.vvx")
    crate_model(OUT / "crate.vvx")
    crates_model(OUT / "crates.vvx")
    banner_model(OUT / "banner.vvx")
    sconce_model(OUT / "sconce.vvx")
    chains_model(OUT / "chains.vvx")
    cobweb_model(OUT / "cobweb.vvx")
    bones_model(OUT / "bones.vvx")
    candles_model(OUT / "candles.vvx")
    pillar_model(OUT / "pillar.vvx")
    pillar_broken_model(OUT / "pillar_broken.vvx")
    gate_model(OUT / "gate.vvx", OUT / "gate_arch.vvx")
    chest_model(OUT / "chest.vvx")
    waystone_model(OUT / "waystone.vvx")
    waygate_model(OUT / "waygate.vvx")
    coffin_model(OUT / "coffin.vvx")
    brazier_model(OUT / "brazier.vvx")
    campfire_model(OUT / "campfire.vvx")
    rubble_model(OUT / "rubble.vvx")
    for k in range(3):
        tuft_model(OUT / f"tuft_{k + 1}.vvx", 61 + k)
    for k in range(2):
        fieldstone_model(OUT / f"fieldstone_{k + 1}.vvx", 67 + k)
    lava_rock_model(OUT / "lava_rock.vvx")


if __name__ == "__main__":
    main()
