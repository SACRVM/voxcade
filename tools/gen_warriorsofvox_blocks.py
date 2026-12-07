#!/usr/bin/env python3
"""Warriors of Vox's blocks (games/warriorsofvox/blocks/), 16 voxels each way: the
crypt's floor slabs, its wall with a crown and a foot of their own (the
wall's `cap` and `foot`), a pillar with its top and base, stairs, the
ruin's mossy floor, rock, lava that glows, the camp's grass and its
gravel path.

Every block has several variants (its frames; the level shows them by
chance, `weights`), so a floor or a wall never repeats where one looks.
Stones are cut by chance: slabs of uneven size, courses of stones of
uneven length, each stone one of a few tones of its stone (stones differ,
as stones do; no light or shade painted: the engine lights them), its
joints sunk a voxel with the mortar at their foot. Walkable tops stay
within a voxel or two, under the step a body climbs (c.physics.step).

The courses of the wall, its crown and its foot lie at the same heights
in every variant, so a wall's courses run on from cell to cell while its
upright joints fall anywhere. Seeded: the same files every run.

Placeholders, a first result: the owner shapes blocks by hand in the
level editor; once one is reshaped, run this no more over that file.

    python3 tools/gen_warriorsofvox_blocks.py [GAME]"""

import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import vvx  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
GAME = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "games" / "warriorsofvox"
OUT = GAME / "blocks"
N = 16


def hexc(s):
    return tuple(int(s[i:i + 2], 16) for i in (1, 3, 5))


# ---------------------------------------------------------------- colours
# One colour a material; a stone's few tones are stones that differ.

STONE = [hexc("#6f6c72"), hexc("#7b7779"), hexc("#64616a"), hexc("#736b6a")]
MORTAR = hexc("#403d45")
CORE = hexc("#4b4953")
PLINTH = [hexc("#55535d"), hexc("#5d5a64")]
MOSS = hexc("#4f6e35")
MOSS_LIGHT = hexc("#62833d")
DIRT = hexc("#4a3b2d")
ROCK = [hexc("#5a5249"), hexc("#665d52"), hexc("#4e4740")]
LAVA = hexc("#ff6a1a")
LAVA_HOT = hexc("#ffb43c")
CRUST = hexc("#2b2224")
GRASS = hexc("#4f7a34")
GRASS_TALL = hexc("#568238")
FLOWER = hexc("#e0c95c")
FLOWER_PALE = hexc("#c9d2e6")
GRAVEL = [hexc("#8a7d68"), hexc("#a39479"), hexc("#82765f")]
GLOWS = {LAVA, LAVA_HOT}


class Block:
    """A block's voxels, (x, y, z) in 0..15 (y 0 the front, z up)."""

    def __init__(self):
        self.v = {}

    def fill(self, lo, hi, c):
        for x in range(max(0, lo[0]), min(N - 1, hi[0]) + 1):
            for y in range(max(0, lo[1]), min(N - 1, hi[1]) + 1):
                for z in range(max(0, lo[2]), min(N - 1, hi[2]) + 1):
                    self.v[(x, y, z)] = c

    def cut(self, lo, hi):
        for x in range(lo[0], hi[0] + 1):
            for y in range(lo[1], hi[1] + 1):
                for z in range(lo[2], hi[2] + 1):
                    self.v.pop((x, y, z), None)


def save(name, frames, weights=None, cap=None, foot=None):
    """The frames (Blocks) as blocks/NAME.vvx, its words in its head."""
    colours, index = {}, {}
    for b in frames:
        for c in b.v.values():
            if c not in index:
                index[c] = len(index) + 1
                colours[index[c]] = c
    materials = {i: {"_type": "_emit", "_emit": "1"} for i, c in colours.items() if c in GLOWS}
    voxels = [[(x, y, z, index[c]) for (x, y, z), c in sorted(b.v.items(), key=lambda kv: (kv[0][2], kv[0][1], kv[0][0]))] for b in frames]
    head = {}
    if weights:
        head["weights"] = weights
    if cap:
        head["cap"] = cap
    if foot:
        head["foot"] = foot
    vvx.write_frames(OUT / f"{name}.vvx", (N, N, N), voxels, colours, materials, head)
    print(f"blocks/{name}.vvx: {len(frames)} variants, {len(colours)} colours")


# ------------------------------------------------------------ cut by chance

def split(rng, lo, hi, least, most):
    """Cuts lo..hi (inclusive) into pieces least..most long, by chance."""
    cuts, at = [], lo
    while at <= hi:
        size = rng.randint(least, most)
        if hi - (at + size) + 1 < least:
            size = hi - at + 1
        cuts.append((at, min(hi, at + size - 1)))
        at += size
    return cuts


# ------------------------------------------------------------------ floors
# Flagstones laid flush: a floor is flat, calm and reads as stone. Every
# cell has a joint along its west and its south edge, so the joints of a
# floor run on from cell to cell a voxel wide; inside, a cell is one big
# slab, two long ones or four, by its variant. The joint is a voxel lower
# than the stones (the engine shades it: no dark line painted). The stones
# are of three tones close to each other, most of them the first.

FLAG = [hexc("#6d6b73"), hexc("#727078"), hexc("#68666e")]
JOINT = hexc("#55535b")

# The stones of a cell, (x0, y0, x1, y1), by variant.
BONDS = [
    [(0, 0, 7, 7), (8, 0, 15, 7), (0, 8, 7, 15), (8, 8, 15, 15)],   # four
    [(0, 0, 15, 7), (0, 8, 15, 15)],                                 # two long, across
    [(0, 0, 7, 15), (8, 0, 15, 15)],                                 # two long, deep
    [(0, 0, 15, 7), (0, 8, 7, 15), (8, 8, 15, 15)],                  # one long, two small
    [(0, 0, 15, 15)],                                                # one great slab
]


def flagstones(b, rng, bond, tones=FLAG, joint=JOINT, chipped=0.25):
    """The cell's stones: each a tone (mostly the first), its joint along
    its west and south edge a voxel lower; now and then a corner chipped."""
    b.fill((0, 0, 0), (15, 15, 13), CORE)
    b.fill((0, 0, 14), (15, 15, 14), joint)
    for (x0, y0, x1, y1) in bond:
        tone = tones[0] if rng.random() < 0.6 else rng.choice(tones[1:])
        b.fill((x0 + 1, y0 + 1, 14), (x1, y1, 15), tone)
        if rng.random() < chipped:
            cx, cy = rng.choice(((x0 + 1, y0 + 1), (x1, y0 + 1), (x0 + 1, y1), (x1, y1)))
            b.v.pop((cx, cy, 15), None)
            b.v[(cx, cy, 14)] = joint


def floor():
    frames = []
    for k, bond in enumerate(BONDS):
        b = Block()
        flagstones(b, random.Random(1600 + k), bond)
        frames.append(b)
    save("floor", frames, weights=[4, 3, 3, 3, 1])


def moss_floor():
    """The ruin's floor: the same flagstones, older: moss along the joints
    and creeping over a stone's edge in a patch or two, a tuft on it."""
    frames = []
    for k, bond in enumerate(BONDS[:4]):
        rng = random.Random(1700 + k)
        b = Block()
        flagstones(b, rng, bond, chipped=0.5)
        # Moss fills stretches of the joints.
        for (x, y, z), c in list(b.v.items()):
            if z == 14 and c == JOINT and (x, y, 15) not in b.v and rng.random() < 0.55:
                b.v[(x, y, z)] = MOSS
        # A patch or two over the stones, from a joint outwards.
        for _ in range(rng.randint(1, 2)):
            x, y, r = rng.choice((0, 8)), rng.randint(2, 13), rng.uniform(2.0, 3.5)
            if rng.random() < 0.5:
                x, y = y, x
            for px in range(N):
                for py in range(N):
                    if (px - x) ** 2 + (py - y) ** 2 <= r * r and (px, py, 15) in b.v:
                        b.v[(px, py, 15)] = MOSS
            if rng.random() < 0.6:
                tx, ty = min(14, max(1, x + 1)), min(14, max(1, y))
                if b.v.get((tx, ty, 15)) == MOSS:
                    b.v[(tx, ty, 15)] = MOSS_LIGHT
        frames.append(b)
    save("moss", frames, weights=[3, 3, 2, 2])


def patches(b, rng, z, tone, count, least=2.0, most=3.5):
    """Soft patches of another tone on the flat top, each a rough round."""
    for _ in range(count):
        x, y, r = rng.uniform(0, 15), rng.uniform(0, 15), rng.uniform(least, most)
        for px in range(N):
            for py in range(N):
                d = (px - x) ** 2 + (py - y) ** 2
                if d <= r * r and (d <= (r - 1) ** 2 or rng.random() < 0.6):
                    b.v[(px, py, z)] = tone


def grass():
    """The camp's ground: a flat lawn of two greens in soft patches, a
    flower now and then. Nothing stands up from it: a field of single
    voxels standing read as specks, not as grass."""
    frames = []
    for k in range(4):
        rng = random.Random(1800 + k)
        b = Block()
        b.fill((0, 0, 0), (15, 15, 14), DIRT)
        b.fill((0, 0, 15), (15, 15, 15), GRASS)
        patches(b, rng, 15, GRASS_TALL, rng.randint(1, 2))
        if k == 3:
            x, y = rng.randint(3, 12), rng.randint(3, 12)
            b.v[(x, y, 15)] = FLOWER
            b.v[(x + 2, y + 1, 15)] = FLOWER_PALE
        frames.append(b)
    save("grass", frames, weights=[4, 3, 3, 1])


def path():
    """A trodden path: flat earth-coloured gravel in two close tones in
    soft patches, a few pebbles lying in it."""
    frames = []
    for k in range(3):
        rng = random.Random(1900 + k)
        b = Block()
        b.fill((0, 0, 0), (15, 15, 14), DIRT)
        b.fill((0, 0, 15), (15, 15, 15), GRAVEL[0])
        patches(b, rng, 15, GRAVEL[2], rng.randint(1, 2), 1.5, 3.0)
        for _ in range(rng.randint(2, 4)):
            b.v[(rng.randint(1, 14), rng.randint(1, 14), 15)] = GRAVEL[1]
        frames.append(b)
    save("path", frames)


# ------------------------------------------------------------------- walls
# The courses' heights, shared by the wall, its crown and its foot.

COURSES = [(0, 3), (4, 7), (8, 10), (11, 15)]


def ring(x, y):
    """Where a voxel on the block's outside lies along its four sides."""
    if y == 0:
        return x
    if x == N - 1:
        return N + y
    if y == N - 1:
        return 2 * N + (N - 1 - x)
    return 3 * N + (N - 1 - y)


def masonry(b, rng, courses, tones, inset=0.04):
    """The block's four sides in courses of stones of uneven length, each
    a tone by chance; joints sunk a voxel with mortar behind; now and then
    a stone set back."""
    for z0, z1 in courses:
        # Joints along the ring of the four sides, by chance.
        stones = split(rng, rng.randint(0, 3), 4 * N + 3, 3, 8)
        stone_of = {}
        for i, (s0, s1) in enumerate(stones):
            for s in range(s0, s1 + 1):
                stone_of[s % (4 * N)] = i
        tone = {i: rng.choice(tones) for i in range(len(stones))}
        back = {i: rng.random() < inset for i in range(len(stones))}
        for x in range(N):
            for y in range(N):
                outer = x in (0, N - 1) or y in (0, N - 1)
                for z in range(z0, z1 + 1):
                    if not outer:
                        b.v.setdefault((x, y, z), CORE)
                        continue
                    s = ring(x, y)
                    i = stone_of[s]
                    joint = z == z1 and z1 != N - 1 or stone_of[(s + 1) % (4 * N)] != i
                    if joint or back[i]:
                        # Set back: the voxel behind it shows (mortar in a joint).
                        inner = (min(max(x, 1), N - 2), min(max(y, 1), N - 2), z)
                        b.v[inner] = MORTAR if joint else tone[i]
                        continue
                    b.v[(x, y, z)] = tone[i]
        # The course's top inside, where nothing stands on it.
        for x in range(1, N - 1):
            for y in range(1, N - 1):
                b.v.setdefault((x, y, z1), CORE)


def wall():
    frames = []
    for k in range(4):
        rng = random.Random(2000 + k)
        b = Block()
        masonry(b, rng, COURSES, STONE)
        frames.append(b)
    save("wall", frames, weights=[3, 3, 2, 2], cap="wall_crown", foot="wall_foot")


COPING = [hexc("#807c80"), hexc("#858185"), hexc("#7a767b")]


def wall_crown():
    """The wall's top: the courses as the wall's, then coping stones laid
    flush over it, four a cell or two long ones, a joint between them as a
    floor's; a corner chipped now and then."""
    frames = []
    for k, bond in enumerate(BONDS[:3]):
        rng = random.Random(2100 + k)
        b = Block()
        masonry(b, rng, COURSES[:3] + [(11, 13)], STONE)
        b.fill((0, 0, 14), (15, 15, 14), JOINT)
        for (x0, y0, x1, y1) in bond:
            tone = COPING[0] if rng.random() < 0.6 else rng.choice(COPING[1:])
            b.fill((x0 + 1, y0 + 1, 14), (x1, y1, 15), tone)
            if rng.random() < 0.3:
                cx, cy = rng.choice(((x0 + 1, y0 + 1), (x1, y0 + 1), (x0 + 1, y1), (x1, y1)))
                b.v.pop((cx, cy, 15), None)
                b.v[(cx, cy, 14)] = JOINT
        frames.append(b)
    save("wall_crown", frames)


def wall_foot():
    """The wall's foot: its lowest course big dark plinth stones."""
    frames = []
    for k in range(3):
        rng = random.Random(2200 + k)
        b = Block()
        masonry(b, rng, COURSES[1:], STONE)
        masonry(b, rng, [COURSES[0]], PLINTH, inset=0)
        frames.append(b)
    save("wall_foot", frames)


# ----------------------------------------------------------------- pillars

def octagon(b, lo, hi, z0, z1, c):
    """A square column with its corners cut (a bevelled box)."""
    b.fill((lo, lo, z0), (hi, hi, z1), c)
    for x, y in ((lo, lo), (lo, hi), (hi, lo), (hi, hi)):
        b.cut((x, y, z0), (x, y, z1))


def drums(b, rng, lo, hi, z0, z1):
    """A shaft of drums of uneven height, each a tone by chance, a joint
    between them a voxel in."""
    for a, c in split(rng, z0, z1, 3, 6):
        octagon(b, lo, hi, a, c, rng.choice(STONE))
        if c < z1:
            for x in range(lo, hi + 1):
                for y in range(lo, hi + 1):
                    if x in (lo, hi) or y in (lo, hi):
                        b.v.pop((x, y, c), None)
            octagon(b, lo + 1, hi - 1, c, c, MORTAR)


def pillar():
    frames = []
    for k in range(2):
        rng = random.Random(2300 + k)
        b = Block()
        drums(b, rng, 3, 12, 0, 15)
        if k == 1:                                         # a chip out of one side
            x0 = rng.randint(4, 9)
            b.cut((x0, 3, rng.randint(4, 10)), (x0 + 2, 3, rng.randint(11, 14)))
        frames.append(b)
    save("pillar", frames, weights=[3, 1], cap="pillar_top", foot="pillar_base")


def pillar_top():
    rng = random.Random(2400)
    b = Block()
    drums(b, rng, 3, 12, 0, 10)
    octagon(b, 1, 14, 11, 12, rng.choice(STONE))           # the capital, wider
    octagon(b, 0, 15, 13, 15, rng.choice(STONE))
    save("pillar_top", [b])


def pillar_base():
    rng = random.Random(2500)
    b = Block()
    octagon(b, 0, 15, 0, 2, PLINTH[0])                     # the base, wide and dark
    octagon(b, 1, 14, 3, 4, rng.choice(STONE))
    drums(b, rng, 3, 12, 5, 15)
    save("pillar_base", [b])


# ------------------------------------------------------------------ stairs

def stairs():
    """Eight steps of two up towards the back (+y), each two deep, a step
    a slab of its own tone; the sides solid."""
    frames = []
    for k in range(2):
        rng = random.Random(2600 + k)
        b = Block()
        for i in range(8):
            y0, top = 2 * i, 2 * i + 1
            b.fill((0, y0, 0), (15, 15, top - 1), CORE)
            for x0, x1 in split(rng, 0, 15, 4, 9):
                tone = rng.choice(STONE)
                b.fill((x0, y0, top), (x1, y0 + 1, top), tone)
                b.v[(x1, y0, top)] = MORTAR if x1 < 15 else tone
        frames.append(b)
    save("stairs", frames)


# -------------------------------------------------------------------- rock

def rock():
    """Natural rock in beds: bands of three tones of uneven thickness that
    wander up and down a voxel; the sides broken in by chance, clumps of a
    voxel or two set back, the top edges knocked off, a little moss on
    the top."""
    frames = []
    for k in range(4):
        rng = random.Random(2700 + k)
        b = Block()
        beds = split(rng, -2, 18, 2, 5)
        tones = [rng.choice(ROCK) for _ in beds]
        wave = [[rng.choice((-1, 0, 0, 0, 1)) for _ in range(N)] for _ in range(N)]

        def tone(x, y, z):
            z2 = z + wave[x][y]
            for (z0, z1), t in zip(beds, tones):
                if z0 <= z2 <= z1:
                    return t
            return tones[-1]
        for x in range(N):
            for y in range(N):
                for z in range(N):
                    b.v[(x, y, z)] = tone(x, y, z)
        # Set back: clumps on the four sides, a voxel or two deep.
        for _ in range(rng.randint(10, 16)):
            side = rng.randrange(4)
            a, c = rng.randint(0, 15), rng.randint(0, 15)
            w, h, d = rng.randint(2, 5), rng.randint(1, 3), rng.choice((1, 1, 2))
            for i in range(a, a + w):
                for j in range(c, c + h):
                    for e in range(d):
                        p = ((e, i, j), (15 - e, i, j), (i, e, j), (i, 15 - e, j))[side]
                        b.v.pop(p, None)
        # The top's edges knocked off here and there, a few hollows in it.
        for _ in range(rng.randint(4, 8)):
            x, y = rng.choice(((rng.randint(0, 15), rng.choice((0, 15))), (rng.choice((0, 15)), rng.randint(0, 15))))
            r = rng.randint(1, 3)
            for i in range(-r, r + 1):
                for j in range(-r, r + 1):
                    if i * i + j * j <= r * r:
                        b.v.pop((x + i, y + j, 15), None)
                        if r > 1 and i * i + j * j <= 1:
                            b.v.pop((x + i, y + j, 14), None)
        for x in range(N):
            for y in range(N):
                top = 15 if (x, y, 15) in b.v else 14
                if (x, y, top) in b.v and rng.random() < 0.1:
                    b.v[(x, y, top)] = MOSS
        frames.append(b)
    save("rock", frames, weights=[3, 3, 2, 2])


# -------------------------------------------------------------------- lava

def lava():
    """Molten rock three voxels under the floor's top: glowing, hotter in
    spots, plates of crust drifting on it (by chance)."""
    frames = []
    for k in range(3):
        rng = random.Random(2800 + k)
        b = Block()
        b.fill((0, 0, 0), (15, 15, 12), LAVA)
        for _ in range(rng.randint(3, 6)):
            x, y, r = rng.randint(0, 15), rng.randint(0, 15), rng.uniform(1.0, 2.5)
            for px in range(N):
                for py in range(N):
                    if (px - x) ** 2 + (py - y) ** 2 <= r * r:
                        b.v[(px, py, 12)] = LAVA_HOT
        for _ in range(rng.randint(1, 3)):
            x0, y0 = rng.randint(0, 12), rng.randint(0, 12)
            w, d = rng.randint(2, 4), rng.randint(2, 4)
            b.fill((x0, y0, 12), (x0 + w, y0 + d, 12), CRUST)
            b.cut((x0, y0, 12), (x0, y0, 12))
        frames.append(b)
    save("lava", frames, weights=[3, 2, 2])


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    floor()
    moss_floor()
    grass()
    path()
    wall()
    wall_crown()
    wall_foot()
    pillar()
    pillar_top()
    pillar_base()
    stairs()
    rock()
    lava()


if __name__ == "__main__":
    main()
