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

# Old walls of warm stone from more than one bed: sand, brown, a grey, an
# olive; the floors are cool slate, so wall and floor part.
STONE = [hexc("#857a68"), hexc("#93866f"), hexc("#74695a"), hexc("#7d7767"), hexc("#8a7660")]
MORTAR = hexc("#403d45")
CORE = hexc("#4b4953")
PLINTH = [hexc("#5f574b"), hexc("#685f51")]
WALL_MORTAR = hexc("#4a4238")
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
    for k, b in enumerate(frames):
        grain(b, sum(map(ord, name)) * 131 + k)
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


# -------------------------------------------------------------------- grain
# No stone, earth or lawn is of one colour: its face has a grain, a little
# lighter here and darker there in small irregular clouds, and a pit now
# and then. That is the material's own look, as a texture has it, not
# light painted on (the engine lights every voxel). Laid over every voxel
# of the colours named in GRAINED as a block is saved: how strong, and how
# often a pit.

GRAINED = {}


def grained(colours, strength=0.07, pits=0.025):
    for c in colours:
        GRAINED[c] = (strength, pits)


def mix(a, b, c, seed):
    h = (a * 73856093) ^ (b * 19349663) ^ (c * 83492791) ^ (seed * 2654435761)
    h = (h ^ (h >> 13)) * 1274126177 & 0xffffffff
    return ((h ^ (h >> 16)) & 0xffff) / 65536.0


def shade(c, k):
    return tuple(max(0, min(255, int(v * k + 0.5))) for v in c)


def grain(b, seed):
    for (x, y, z), c in list(b.v.items()):
        if c not in GRAINED:
            continue
        strength, pits = GRAINED[c]
        # Two clouds of unlike size laid over each other: no grid shows.
        cloud = (mix((x + 1) // 2, (y + z) // 2, (z + 3 * x) // 3, seed) + mix((x + y) // 3, (y + 2) // 2, z // 2, seed + 7)) / 2
        k = 1.0
        if cloud < 0.34:
            k = 1 - strength
        elif cloud > 0.66:
            k = 1 + strength
        if mix(x, y, z, seed + 13) < pits:
            k = 1 - 2.2 * strength
        if k != 1.0:
            b.v[(x, y, z)] = shade(c, k)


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
        # Its corners worn round, each by chance.
        for cx, cy in ((x0 + 1, y0 + 1), (x1, y0 + 1), (x0 + 1, y1), (x1, y1)):
            if rng.random() < 0.5:
                b.v.pop((cx, cy, 15), None)
                b.v[(cx, cy, 14)] = joint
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
    """The ruin's floor: the same flagstones, older: moss in the joints,
    little in most cells and much in a few, creeping over a stone's edge
    in a patch there (never the same in every cell: that reads as a grid)."""
    frames = []
    for k, bond in enumerate(BONDS[:4]):
        rng = random.Random(1700 + k)
        b = Block()
        flagstones(b, rng, bond, chipped=0.5)
        # Moss fills stretches of the joints.
        for (x, y, z), c in list(b.v.items()):
            if z == 14 and c == JOINT and (x, y, 15) not in b.v and rng.random() < (0.1, 0.15, 0.5, 0.3)[k]:
                b.v[(x, y, z)] = MOSS
        # A patch or two over the stones, from a joint outwards.
        for _ in range((0, 1, 2, 1)[k]):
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
    save("moss", frames, weights=[4, 3, 1, 2])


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


PATH_TOP = 14


def path():
    """A trodden path: flat earth-coloured gravel in two close tones in
    soft patches, a few pebbles lying in it. Trodden down: a voxel lower
    than the lawn, which stands over its edge (PATH_TOP)."""
    frames = []
    for k in range(3):
        rng = random.Random(1900 + k)
        b = Block()
        b.fill((0, 0, 0), (15, 15, PATH_TOP - 1), DIRT)
        b.fill((0, 0, PATH_TOP), (15, 15, PATH_TOP), GRAVEL[0])
        patches(b, rng, PATH_TOP, GRAVEL[2], rng.randint(1, 2), 1.5, 3.0)
        for _ in range(rng.randint(2, 4)):
            b.v[(rng.randint(1, 14), rng.randint(1, 14), PATH_TOP)] = GRAVEL[1]
        frames.append(b)
    save("path", frames)


RING = 4 * N

def path_edge():
    """A path's cell beside the lawn: the grass grows in over its edge, a
    ragged line and no block's straight one. A frame for every way the
    lawn can lie round the cell, the lawn a voxel higher than the trodden
    gravel, as grass grows over a path's edge (north 1, east 2, south 4, west 8, added:
    frame 5 has it north and south), which the level pins (`variant`): the
    levels' generator does, a level drawn by hand picks them one by one.
    The grass comes in 3 voxels at a cell's corners, so the line runs on
    from cell to cell, and wanders between; two sides with grass round
    their corner off."""
    frames = []
    for mask in range(1, 16):
        rng = random.Random(1950 + mask)
        b = Block()
        b.fill((0, 0, 0), (15, 15, PATH_TOP - 1), DIRT)
        b.fill((0, 0, PATH_TOP), (15, 15, PATH_TOP), GRAVEL[0])
        patches(b, rng, PATH_TOP, GRAVEL[2], 1, 1.5, 3.0)

        def wander():
            """How far the grass comes in along a side: 3 at both ends."""
            deep, d = [3.0] * 16, 3.0
            for i in range(1, 15):
                d = min(6.0, max(1.5, d + rng.uniform(-1.0, 1.0)))
                ends = min(i, 15 - i) / 4.0
                deep[i] = 3.0 + (d - 3.0) * min(1.0, ends)
            return deep
        north, east, south, west = (wander() if mask & bit else None for bit in (1, 2, 4, 8))
        for x in range(N):
            for y in range(N):
                grass = (north and 15 - y < north[x]) or (south and y < south[x]) or (east and 15 - x < east[y]) or (west and x < west[y])
                # A corner of two grassy sides rounded off.
                for a, c, da, dc in ((north, east, 15 - y, 15 - x), (north, west, 15 - y, x), (south, east, y, 15 - x), (south, west, y, x)):
                    if a and c and da < 7 and dc < 7 and (7 - da) ** 2 + (7 - dc) ** 2 > 20:
                        grass = True
                if grass:
                    # The lawn a voxel over the path, its earth under it.
                    b.v[(x, y, PATH_TOP)] = DIRT
                    b.v[(x, y, 15)] = GRASS
        # The lawn's lighter patches reach into its rim.
        for (x, y, z), c in list(b.v.items()):
            if c == GRASS and mix(x // 3, y // 3, 0, 1950 + mask) < 0.3:
                b.v[(x, y, z)] = GRASS_TALL
        frames.append(b)
    save("path_edge", frames)


# ------------------------------------------------------------------- walls
# The courses' heights, shared by the wall, its crown and its foot.

COURSES = [(0, 4), (5, 9), (10, 15)]


def ring(x, y):
    """Where a voxel on the block's outside lies along its four sides."""
    if y == 0:
        return x
    if x == N - 1:
        return N + y
    if y == N - 1:
        return 2 * N + (N - 1 - x)
    return 3 * N + (N - 1 - y)


def masonry(b, rng, courses, tones, mortar=None):
    """The block's four sides as an old wall is built: courses of hewn
    stones of uneven length, a short one set in now and then, each of one
    of the stone's tones; mortar under every course and between two
    stones, level with them (no joint sunk: relief on a wall turns
    restless at this size); a stone's upper corners worn round, the mortar
    wider there. The courses lie at the same heights in every block, so
    they run on along a wall. The grain comes as the block is saved."""
    mortar = mortar or WALL_MORTAR
    for z0, z1 in courses:
        stones, at = [], rng.randint(-3, 0)
        while at < RING:
            long = rng.randint(3, 4) if rng.random() < 0.15 else rng.randint(6, 11)
            stones.append((at, at + long - 1))
            at += long
        stone_of, first, last = {}, set(), set()
        for i, (s0, s1) in enumerate(stones):
            for s in range(s0, s1 + 1):
                stone_of[s % RING] = i
            first.add(s0 % RING)
            last.add((s1 - 1) % RING)
        tone = {i: rng.choice(tones) for i in range(len(stones))}
        worn = {s: rng.random() < 0.55 for s in range(RING)}
        for x in range(N):
            for y in range(N):
                outer = x in (0, N - 1) or y in (0, N - 1)
                for z in range(z0, z1 + 1):
                    if not outer:
                        b.v[(x, y, z)] = CORE
                        continue
                    s = ring(x, y)
                    joint = z == z0 or stone_of[(s + 1) % RING] != stone_of[s]
                    corner = z == z1 and (s in first or s in last) and worn[s]
                    b.v[(x, y, z)] = mortar if joint or corner else tone[stone_of[s]]


# What age does to a wall, all of it flush but a stone fallen out: damp
# that darkens the stones in a patch and runs down from it, lichen low
# down, ivy climbing up or hanging from the crown, a crack, a stone gone.
# A wall's variants carry them, so an old wall differs from cell to cell.

DAMP = {c: tuple(int(v * 0.74) for v in c) for c in STONE + PLINTH}   # each stone wet: darker
LICHEN = hexc("#a39a52")
RUSTY = hexc("#9a6f52")                # a stone of red sandstone, now and then
VINE = hexc("#3b3226")
IVY = [hexc("#3f6a2e"), hexc("#4f7f36")]
GAP = hexc("#2f2d33")                  # the dark behind a stone fallen out
CRACK = hexc("#3d3b42")
def side(s):
    """The voxel column on the block's outside at `s` along its four sides."""
    s %= RING
    if s < N:
        return s, 0
    if s < 2 * N:
        return N - 1, s - N
    if s < 3 * N:
        return N - 1 - (s - 2 * N), N - 1
    return 0, N - 1 - (s - 3 * N)


def face(b, s, z):
    x, y = side(s)
    return (x, y, z) if 0 <= z < N and (x, y, z) in b.v else None


def damp(b, rng, tall=(4, 9)):
    """A patch of damp: the stones darker in a rough round, and in a few
    streaks down from it."""
    s0, z0, r = rng.randrange(RING), rng.randint(6, 13), rng.uniform(2.5, 4.5)
    for ds in range(-6, 7):
        for z in range(N):
            d = (ds / 1.3) ** 2 + (z - z0) ** 2
            p = face(b, s0 + ds, z)
            if p and d <= r * r and (d <= (r - 1) ** 2 or rng.random() < 0.6):
                b.v[p] = DAMP.get(b.v[p], b.v[p])
    for _ in range(rng.randint(1, 3)):
        s = s0 + rng.randint(-3, 3)
        for z in range(z0, max(-1, z0 - rng.randint(*tall)), -1):
            p = face(b, s, z)
            if p:
                b.v[p] = DAMP.get(b.v[p], b.v[p])


def lichen(b, rng, low=0, high=5, patches_=3):
    for _ in range(patches_):
        s0, z0, r = rng.randrange(RING), rng.randint(low, high), rng.uniform(1.2, 2.4)
        for ds in range(-3, 4):
            for z in range(low, high + 2):
                p = face(b, s0 + ds, z)
                if p and ds * ds + (z - z0) ** 2 <= r * r and rng.random() < 0.75:
                    b.v[p] = LICHEN


def ivy(b, rng, start, z_from, z_to, leaves=0.7):
    """A vine along the wall's face from z_from to z_to (up or down),
    wandering a column now and then, leaves beside it in twos and threes;
    it forks once."""
    step = 1 if z_to >= z_from else -1
    todo = [(start, z_from, True)]
    while todo:
        s, z, may_fork = todo.pop()
        while z != z_to + step:
            p = face(b, s, z)
            if p:
                b.v[p] = VINE
            if rng.random() < leaves:
                for _ in range(rng.randint(1, 3)):
                    q = face(b, s + rng.choice((-2, -1, 1, 2)), z + rng.choice((-1, 0, 0, 1)))
                    if q and b.v[q] != VINE:
                        b.v[q] = IVY[1] if rng.random() < 0.25 else IVY[0]
            if may_fork and rng.random() < 0.12:
                todo.append((s + rng.choice((-2, 2)), z, False))
                may_fork = False
            z += step
            s += rng.choice((-1, 0, 0, 0, 1))


def crack(b, rng):
    """A crack from the top down, a voxel wide, stepping aside as it goes."""
    s, z = rng.randrange(RING), 15
    for _ in range(rng.randint(7, 12)):
        p = face(b, s, z)
        if p:
            b.v[p] = CRACK
        z -= 1
        if rng.random() < 0.45:
            s += rng.choice((-1, 1))
            p = face(b, s, z + 1)
            if p:
                b.v[p] = CRACK


def stone_gone(b, rng, courses):
    """One stone fallen out of a course: its place a voxel deep and dark."""
    z0, z1 = rng.choice(courses[1:])
    s0, long = rng.randrange(RING), rng.randint(3, 5)
    for s in range(s0, s0 + long):
        x, y = side(s)
        for z in range(z0, z1 + 1):
            if (x, y, z) in b.v:
                del b.v[(x, y, z)]
                b.v[(min(max(x, 1), N - 2), min(max(y, 1), N - 2), z)] = GAP


def odd_stones(b, rng, courses, count):
    """A stone or two of another quarry: warmer than the rest."""
    for _ in range(count):
        z0, z1 = rng.choice(courses)
        s0 = rng.randrange(RING)
        first = face(b, s0, z0)
        if not first:
            continue
        tone = b.v[first]
        for ds in range(0, 9):
            if any((p := face(b, s0 + ds, z)) is None or b.v[p] != tone for z in (z0, z1)):
                break
            for z in range(z0, z1 + 1):
                b.v[face(b, s0 + ds, z)] = RUSTY


def wall():
    """Plain twice, then damp, ivy climbing, a crack and a stone gone,
    lichen: the plain ones the most, so the others stand out."""
    frames = []
    for k in range(6):
        rng = random.Random(2000 + k)
        b = Block()
        masonry(b, rng, COURSES, STONE)
        if k in (1, 4):
            odd_stones(b, rng, COURSES, 1)
        if k == 2:
            damp(b, rng)
            damp(b, rng)
        if k == 3:
            for _ in range(3):
                ivy(b, rng, rng.randrange(RING), 0, 15)
        if k == 4:
            crack(b, rng)
            stone_gone(b, rng, COURSES)
        if k == 5:
            lichen(b, rng, 0, 12, 4)
            damp(b, rng)
        frames.append(b)
    save("wall", frames, weights=[4, 3, 2, 2, 1, 2], cap="wall_crown", foot="wall_foot")


COPING = [hexc("#9a917f"), hexc("#a39a86"), hexc("#8f8674")]


def wall_crown():
    """The wall's top: the courses as the wall's, then coping stones laid
    flush over it, a joint between them as a floor's. Plain twice; ivy
    grown over the coping and hanging down the wall; a corner broken out,
    its stones gone down to the course below, damp under it."""
    frames = []
    for k in range(5):
        rng = random.Random(2100 + k)
        b = Block()
        masonry(b, rng, COURSES[:2] + [(10, 13)], STONE)
        b.fill((0, 0, 14), (15, 15, 14), JOINT)
        for (x0, y0, x1, y1) in BONDS[k % 3]:
            tone = COPING[0] if rng.random() < 0.6 else rng.choice(COPING[1:])
            b.fill((x0 + 1, y0 + 1, 14), (x1, y1, 15), tone)
        if k == 1:
            damp(b, rng, tall=(6, 12))
        if k in (2, 4):
            # Ivy over the top from one edge, vines hanging from it.
            cx, cy, r = rng.choice(((0, rng.randint(3, 12)), (15, rng.randint(3, 12)), (rng.randint(3, 12), 0), (rng.randint(3, 12), 15))) + (rng.uniform(4.0, 7.0),)
            for x in range(N):
                for y in range(N):
                    d = (x - cx) ** 2 + (y - cy) ** 2
                    if d <= r * r and (d <= (r - 2) ** 2 or rng.random() < 0.6):
                        top = max(z for z in range(N) if (x, y, z) in b.v)
                        b.v[(x, y, top)] = IVY[1] if rng.random() < 0.2 else IVY[0]
            for _ in range(3):
                ivy(b, rng, rng.randrange(RING), 15, rng.randint(2, 9), leaves=0.8)
        if k == 3:
            # A corner broken out: three steps down, rubble's dark inside.
            for depth, reach in ((15, 7), (14, 6), (13, 4), (12, 4), (11, 2)):
                for x in range(reach + rng.randint(0, 1)):
                    for y in range(reach + rng.randint(0, 1)):
                        if x + y <= reach + 1:
                            b.v.pop((x, y, depth), None)
            for (x, y, z) in list(b.v):
                if z >= 10 and (x, y, z + 1) not in b.v and x < 8 and y < 8 and z < 15:
                    b.v[(x, y, z)] = rng.choice(STONE)
            damp(b, rng)
        frames.append(b)
    save("wall_crown", frames, weights=[6, 3, 1, 1, 1])


def wall_foot():
    """The wall's foot: its lowest course big dark plinth stones. Plain
    twice; lichen along the ground; ivy starting up the wall."""
    frames = []
    for k in range(4):
        rng = random.Random(2200 + k)
        b = Block()
        masonry(b, rng, COURSES[1:], STONE)
        masonry(b, rng, [COURSES[0]], PLINTH)
        if k == 1:
            damp(b, rng)
        if k == 2:
            lichen(b, rng, 0, 4, 5)
        if k == 3:
            for _ in range(3):
                ivy(b, rng, rng.randrange(RING), 0, 15)
        frames.append(b)
    save("wall_foot", frames, weights=[4, 2, 2, 2])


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


grained(STONE + PLINTH + COPING + list(DAMP.values()) + [RUSTY])
grained(FLAG, 0.06, 0.02)
grained(ROCK, 0.07, 0.03)
grained([GRASS, GRASS_TALL, MOSS], 0.06, 0.0)
grained(GRAVEL, 0.05, 0.03)
grained([WALL_MORTAR, JOINT], 0.08, 0.0)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    floor()
    moss_floor()
    grass()
    path()
    path_edge()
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
