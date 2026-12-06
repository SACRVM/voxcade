#!/usr/bin/env python3
"""Makes the models of Voxdeep (games/voxdeep), a dungeon crawl seen from
above for one to four, and of the RPG template (templates/rpg): the
heroes, the goblins, the warden, the crypt, the pickups and props, and
three blocks of the dungeon (blocks/), all as .vvx.

It makes what is missing and keeps every file there: once made, the
models are the user's, shaped in the voxel editor (a file deleted is
made again). The figures are small and plain on purpose, built from
clean boxes (tools/figures.py): the hero 16 voxels tall in blocks of 10,
facing +y, one colour a material (the engine lights them). A first
result: placeholders for the owner to reshape. Plain Python, no numpy.

    python3 tools/gen_voxdeep.py"""

import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import figures  # noqa: E402
from figures import Fig, face, metal, save  # noqa: E402
from vvx import write_level  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
GAME = ROOT / "games" / "voxdeep"
TEMPLATE = ROOT / "templates" / "rpg"
figures.KEEP_EXISTING = True


def glow(rgb, strength=1.0):
    """`rgb` glowing in its own colour (a flame, eyes in the dark)."""
    figures.METALS[rgb] = {"_type": "_emit", "_emit": str(strength)}
    return rgb


def glass(rgb, see_through=0.5, rough=0.3):
    """`rgb` as glass: a flask."""
    figures.METALS[rgb] = {"_type": "_glass", "_trans": str(see_through), "_rough": str(rough)}
    return rgb


# ---------------------------------------------------------------- colours

SKIN = (236, 186, 146)
HAIR = (104, 66, 38)
BOOT = (74, 48, 32)
TROUSERS = (62, 60, 76)
BELT = (66, 44, 30)
BUCKLE = metal((226, 196, 90))
STEEL = metal((200, 206, 216), 1.0, 0.3)
GUARD = metal((176, 140, 64))
GRIP = (96, 62, 36)
TUNICS = {"hero": (176, 54, 46), "hero2": (50, 96, 184), "hero3": (58, 142, 72), "hero4": (214, 164, 44)}

GOBLIN_SKIN = (98, 158, 62)
GOBLIN_CLOTH = (112, 74, 42)
SLINGER_SKIN = (150, 156, 70)
SLINGER_HOOD = (112, 52, 108)
CLUB = (86, 56, 32)
STRAP = (128, 96, 62)
PEBBLE = (128, 126, 122)
TOOTH = (236, 230, 206)
BROW = (44, 58, 30)

STONE = (150, 142, 124)
IRON = metal((92, 96, 108), 1.0, 0.4)
EMBER = glow((255, 132, 36))
SLIT = (24, 20, 26)


# ------------------------------------------------------------------ heroes
# 13 across, 17 deep, 17 high, the pivot (6, 8): the body's middle column
# x 6, its middle y 8; the sword's room before, behind and beside it.

HERO_SIZE = (13, 17, 17)


def head(f, y0, z0, hood, skin=SKIN):
    """The hero's head, 7 across, 6 deep, 6 high, its back at y0 and its
    chin at z0; a hood of the cape's colour a shell over the top and the
    back, open over the ears, the hair a fringe under its front edge;
    ears standing out; a face."""
    f.rbox((3, y0, z0), (9, y0 + 5, z0 + 5), skin)

    def shell(p, n):
        x, y, z = p
        if z == z0 + 6 or y == y0 - 1 or (y <= y0 + 1 and z >= z0 + 1):
            return hood
        if z == z0 + 5 and x in (3, 9):
            return hood
        if z == z0 + 5 and y == y0 + 5:
            return HAIR
        return None
    f.rbox((3, y0 - 1, z0 + 1), (9, y0 + 5, z0 + 6), shell)
    f.put((2, y0 + 3, z0 + 2), skin)
    f.put((10, y0 + 3, z0 + 2), skin)
    face(f, skin, (z0 + 2, 4, 8), z0 + 1, z0 + 2)


def arm(f, x, hand, shoulder=(8, 8), cloth=None, skin=SKIN):
    """An arm of square section a voxel across from the shoulder to the
    hand (y, z), the hand skin."""
    f.limb([x], (shoulder[0] + 0.5, shoulder[1] + 0.5), (hand[0] + 0.5, hand[1] + 0.5), 1.0, cloth)
    f.put((x, hand[0], hand[1]), skin)


def sword(f, hand, tip):
    """A sword from the hand (x, y, z) to its tip: a grip in the hand, a
    guard across, a blade of steel."""
    import math
    d = [tip[i] - hand[i] for i in range(3)]
    n = math.sqrt(sum(k * k for k in d))
    u = [k / n for k in d]
    g = [round(hand[i] + u[i] * 1.0) for i in range(3)]
    start = [hand[i] + u[i] * 2.0 + 0.5 for i in range(3)]
    f.beam(start, [tip[i] + 0.5 for i in range(3)], 1.0, STEEL)
    # The guard across the blade, level: square to it in the floor's plane.
    side = (1, 0) if abs(u[1]) >= abs(u[0]) else (0, 1)
    for k in (-1, 0, 1):
        f.put((g[0] + k * side[0], g[1] + k * side[1], g[2]), GUARD)
    back = [round(hand[i] - u[i]) for i in range(3)]
    f.put(tuple(back), GRIP)


def legs(f, stride=0, cloth=TROUSERS, boot=BOOT):
    """Two legs 2 by 2 under the hips (x 4..5 and 7..8), the boots a voxel
    longer forward; `stride` puts the left foot forward, the right back."""
    for xs, s in (((4, 5), stride), ((7, 8), -stride)):
        f.box((xs[0], 7, 3), (xs[1], 8, 3), cloth)
        f.box((xs[0], 7 + s, 2), (xs[1], 8 + s, 2), cloth)
        f.box((xs[0], 7 + s, 0), (xs[1], 9 + s, 1), boot)


def torso(f, tunic, z0=4, y0=6):
    """The tunic 7 across and 4 deep, its upright edges cut, the belt and
    its buckle at its foot, the cape down the back, the shoulders."""
    f.rbox((3, y0, z0), (9, y0 + 3, z0 + 4), tunic, axes=2)
    f.recolour(lambda p: p[2] == z0 and y0 <= p[1] <= y0 + 3 and 3 <= p[0] <= 9, BELT)
    f.put((6, y0 + 4, z0), BUCKLE)
    f.box((3, y0 - 1, z0 - 2), (9, y0 - 1, z0 + 4), tunic)
    f.box((2, y0, z0 + 3), (2, y0 + 3, z0 + 4), tunic)    # the shoulders
    f.box((10, y0, z0 + 3), (10, y0 + 3, z0 + 4), tunic)


def hero_standing(tunic, stride=0, left=(8, 5), right=(8, 5), blade=None):
    """Standing or walking: legs, tunic, head, the arms to their hands
    (y, z), the sword from the right hand (x 10) to `blade` (x, y, z)."""
    f = Fig(HERO_SIZE)
    legs(f, stride)
    torso(f, tunic)
    head(f, 5, 9, tunic)
    arm(f, 2, left, cloth=tunic)
    arm(f, 10, right, cloth=tunic)
    if blade:
        sword(f, (10, right[0], right[1]), blade)
    f.tidy()
    return f


def hero_dodge(tunic):
    """Crouched low and rolled forward: knees up, the back bent over them,
    the head down in front, the sword held back along the side."""
    f = Fig(HERO_SIZE)
    for xs in ((4, 5), (7, 8)):
        f.box((xs[0], 8, 0), (xs[1], 11, 1), BOOT)
        f.box((xs[0], 9, 2), (xs[1], 11, 3), TROUSERS)
    f.rbox((3, 6, 2), (9, 10, 6), tunic, axes=2)
    f.recolour(lambda p: p[2] == 2 and 3 <= p[0] <= 9 and 6 <= p[1] <= 10, BELT)
    f.box((3, 5, 2), (9, 5, 7), tunic)
    head(f, 9, 4, tunic)
    arm(f, 2, (12, 3), shoulder=(9, 6), cloth=tunic)
    arm(f, 10, (12, 3), shoulder=(9, 6), cloth=tunic)
    sword(f, (10, 12, 3), (11, 4, 2))
    f.tidy()
    return f


def hero_downed(tunic):
    """Lying flat on its back, face up, the feet behind (-y), the sword
    dropped beside the right hand."""
    up = hero_standing(tunic)
    f = Fig(HERO_SIZE)
    low = min(p[1] for p in up.v)
    for (x, y, z), c in up.v.items():
        f.put((x, z, y - low), c)
    for y in range(4, 11):
        f.put((12, y, 0), STEEL)
    for x in (11, 12):
        f.put((x, 11, 0), GUARD)
    f.put((12, 12, 0), GRIP)
    return f


def hero(path, tunic):
    frames = [
        hero_standing(tunic, 0, (9, 5), (9, 5), (10, 15, 6)),                   # 0 idle
        hero_standing(tunic, 1, (7, 5), (10, 5), (10, 15, 7)),                  # 1 walk
        hero_standing(tunic, -1, (11, 5), (8, 5), (10, 14, 5)),                 # 2 walk
        hero_standing(tunic, 0, (11, 6), (5, 11), (10, 1, 15)),                 # 3 windup
        hero_standing(tunic, 1, (10, 6), (12, 8), (2, 16, 7)),                  # 4 strike
        hero_dodge(tunic),                                                      # 5 dodge
        hero_downed(tunic),                                                     # 6 downed
    ]
    save(path, HERO_SIZE, frames)


# ----------------------------------------------------------------- goblins
# 13 across, 17 deep, 14 high, the pivot (6, 8): hunched, a big head
# forward, ears out to the sides; a club or a sling in the right hand.

GOBLIN_SIZE = (13, 17, 14)


def goblin_body(f, skin, cloth, stride=0, lean=0, hood=None):
    """Bare feet, short bowed legs, a ragged vest, the head forward of the
    body; `lean` moves the upper body and head (back: negative)."""
    for xs, s in (((4, 5), stride), ((7, 8), -stride)):
        f.box((xs[0], 7 + s, 0), (xs[1], 9 + s, 0), skin)
        f.box((xs[0], 7 + s // 2 if s else 7, 1), (xs[1], 8, 2), skin)
    f.rbox((4, 6, 2), (8, 9, 4), cloth, axes=2)
    f.rbox((4, 7 + lean, 5), (8, 10 + lean, 7), cloth, axes=2)
    y0, z0 = 8 + lean * 2, 7
    f.rbox((3, y0, z0), (9, y0 + 4, z0 + 4), skin)
    # The ears: out to the sides and up, two voxels long.
    for x, out in ((2, 1), (10, 11)):
        f.put((x, y0 + 2, z0 + 2), skin)
        f.put((x, y0 + 2, z0 + 3), skin)
        f.put((out, y0 + 2, z0 + 3), skin)
    if hood:
        def shell(p, n):
            x, y, z = p
            if z == z0 + 5 or y == y0 - 1 or (y <= y0 + 1 and z >= z0 + 1):
                return hood
            if z == z0 + 4 and y == y0 + 4:
                return hood
            return None
        f.rbox((3, y0 - 1, z0 + 1), (9, y0 + 4, z0 + 5), shell)
    else:
        f.box((6, y0 + 1, z0 + 5), (6, y0 + 2, z0 + 5), BROW)    # a tuft
    face(f, skin, (z0 + 2, 5, 7), z0 + 1, z0 + 2, blush=None)
    # A long nose, a tooth at the lip.
    f.put((6, y0 + 6, z0 + 2), skin)
    f.put((7, y0 + 4, z0 + 1), TOOTH)
    return y0


def club(f, hand, tip):
    """A club from the hand to its head, a knob 2 by 2 by 2 at the end."""
    f.beam([hand[i] + 0.5 for i in range(3)], [tip[i] + 0.5 for i in range(3)], 1.0, CLUB)
    sy = 1 if tip[1] >= hand[1] else -1
    sz = 1 if tip[2] >= hand[2] else -1
    for x in (tip[0], tip[0] + 1):
        for y in (tip[1], tip[1] - sy):
            for z in (tip[2], tip[2] - sz):
                f.put((x, y, z), CLUB)


def goblin_frame(skin, cloth, stride=0, lean=0, left=(9, 3), right=(10, 3), hood=None, weapon=None):
    f = Fig(GOBLIN_SIZE)
    goblin_body(f, skin, cloth, stride, lean, hood)
    shoulder = (8 + lean, 6)
    arm(f, 3, left, shoulder, cloth=skin, skin=skin)
    arm(f, 9, right, shoulder, cloth=skin, skin=skin)
    if weapon:
        weapon(f, (9, right[0], right[1]))
    f.tidy()
    return f


def goblin(path):
    s, c = GOBLIN_SKIN, GOBLIN_CLOTH

    def held(tip):
        return lambda f, hand: club(f, hand, tip)
    frames = [
        goblin_frame(s, c, 0, 0, (10, 3), (10, 3), weapon=held((9, 13, 5))),            # 0 idle
        goblin_frame(s, c, 1, 0, (8, 3), (11, 3), weapon=held((9, 14, 4))),             # 1 walk
        goblin_frame(s, c, -1, 0, (12, 3), (9, 3), weapon=held((9, 12, 6))),            # 2 walk
        goblin_frame(s, c, 0, -1, (10, 4), (6, 11), weapon=held((9, 3, 13))),           # 3 windup
        goblin_frame(s, c, 1, 1, (11, 4), (13, 4), weapon=held((9, 14, 1))),            # 4 strike
        goblin_frame(s, c, -1, -1, (5, 9), (5, 9), weapon=held((9, 2, 12))),            # 5 stagger
    ]
    save(path, GOBLIN_SIZE, frames)


def sling(f, hand, way):
    """A sling from the hand: a strap of `way` (a list of steps from the
    hand) with its stone in the pouch at the end."""
    x, y, z = hand
    for dx, dy, dz in way[:-1]:
        x, y, z = x + dx, y + dy, z + dz
        f.put((x, y, z), STRAP)
    dx, dy, dz = way[-1]
    f.put((x + dx, y + dy, z + dz), PEBBLE)


def slinger(path):
    s, c, h = SLINGER_SKIN, GOBLIN_CLOTH, SLINGER_HOOD

    def held(way):
        return lambda f, hand: sling(f, hand, way)
    down = [(0, 0, -1), (0, 0, -1), (0, 1, 0)]
    frames = [
        goblin_frame(s, c, 0, 0, (10, 3), (10, 4), h, held(down)),                                  # 0 idle
        goblin_frame(s, c, 1, 0, (8, 3), (11, 4), h, held(down)),                                   # 1 walk
        goblin_frame(s, c, -1, 0, (12, 3), (9, 4), h, held(down)),                                  # 2 walk
        goblin_frame(s, c, 0, -1, (10, 4), (8, 12), h, held([(0, 0, 1), (1, 0, 0), (1, 0, 0), (1, 0, 0)])),  # 3 whirl
        goblin_frame(s, c, 1, 1, (11, 4), (13, 7), h, held([(0, 1, 0), (0, 0, -1), (0, 0, -1)])),  # 4 throw
        goblin_frame(s, c, -1, -1, (5, 9), (5, 9), h, held([(0, -1, 0), (0, -1, 0), (0, -1, 0)])),  # 5 stagger
    ]
    save(path, GOBLIN_SIZE, frames)


# ------------------------------------------------------------------ warden
# The boss: a guardian of stone in iron, 26 high, 15 across its shoulders;
# eyes glowing through the helmet's slit, a great hammer. 21 across, 23
# deep, 30 high (the hammer raised), the pivot (10, 11).

WARDEN_SIZE = (21, 23, 30)


def warden_frame(stride=0, lean=0, right=(14, 10), left=(13, 10), hammer=None):
    f = Fig(WARDEN_SIZE)
    # Legs: pillars of stone in iron boots.
    for xs, s in (((6, 8), stride), ((12, 14), -stride)):
        f.rbox((xs[0], 10 + s, 0), (xs[1], 13 + s, 3), IRON, axes=2)
        f.box((xs[0], 10 + s // 2 if s else 10, 4), (xs[1], 12, 8), STONE)
    f.rbox((5, 9, 9), (15, 13, 10), IRON, axes=2)               # the belt
    y = 9 + lean
    f.rbox((5, y - 1, 11), (15, y + 4, 19), STONE, axes=2)       # the chest
    f.rbox((7, y + 5, 12), (13, y + 5, 18), IRON, axes=2)         # the breastplate
    for xs in ((3, 6), (14, 17)):                                  # the shoulders
        f.rbox((xs[0], y, 17), (xs[1], y + 4, 20), IRON)
    hy = y + 1 + lean
    f.rbox((7, hy, 20), (13, hy + 5, 25), STONE)                   # the head
    def helmet(p, n):
        x, yy, z = p
        if z == 22 and yy == hy + 5 and 8 <= x <= 12:
            return None
        return IRON
    f.rbox((7, hy - 1, 22), (13, hy + 5, 26), helmet)
    for x in (8, 9, 11, 12):
        f.put((x, hy + 5, 22), SLIT)
    f.put((8, hy + 5, 22), EMBER)
    f.put((12, hy + 5, 22), EMBER)
    f.put((10, hy + 6, 23), IRON)                                  # the visor's nose
    # Arms of stone 3 across, iron fists.
    for xs, hand in (((2, 4), left), ((16, 18), right)):
        f.limb(range(xs[0], xs[1] + 1), (y + 2.5, 17.5), (hand[0] + 0.5, hand[1] + 0.5), 3.0, STONE)
        f.box((xs[0], hand[0] - 1, hand[1] - 1), (xs[1], hand[0] + 1, hand[1] + 1), IRON)
    if hammer:
        # The haft from the fist to the head; the head of iron 7 long and 3
        # by 3, square to the haft.
        ty, tz = hammer
        f.beam((17.5, right[0] + 0.5, right[1] + 0.5), (17.5, ty + 0.5, tz + 0.5), 1.0, CLUB)
        dy, dz = ty - right[0], tz - right[1]
        n = (dy * dy + dz * dz) ** 0.5
        ay, az = -dz / n * 3, dy / n * 3
        f.beam((17.5, ty + 0.5 - ay, tz + 0.5 - az), (17.5, ty + 0.5 + ay, tz + 0.5 + az), 3.0, IRON)
    f.tidy()
    return f


def warden(path):
    frames = [
        warden_frame(0, 0, (14, 10), (13, 10), (19, 4)),         # 0 idle: the hammer's head down before it
        warden_frame(1, 0, (15, 10), (11, 10), (20, 5)),         # 1 walk
        warden_frame(-1, 0, (12, 10), (15, 10), (18, 4)),        # 2 walk
        warden_frame(0, -1, (8, 24), (13, 12), (5, 26)),         # 3 windup: raised high
        warden_frame(1, 1, (17, 12), (15, 11), (20, 3)),         # 4 strike: down before it
        warden_frame(-1, -1, (6, 15), (6, 15), (3, 20)),         # 5 stagger
    ]
    save(path, WARDEN_SIZE, frames)


# ------------------------------------------------------------- the crypt

MOSS = (78, 108, 52)
DARK = (22, 20, 26)
SOUL = glow((120, 230, 110), 0.6)


def crypt(path):
    """A small crypt of stone, 14 across, 10 deep, 12 high: a plinth, its
    walls, a roof in steps with moss on it, a dark doorway (+y) between
    two posts, sunk in, a green glow inside."""
    f = Fig((14, 10, 12))
    f.box((0, 0, 0), (13, 9, 0), STONE)
    f.box((1, 1, 1), (12, 7, 7), STONE)
    for z, (x0, y0, y1) in ((8, (0, 0, 8)), (9, (1, 1, 7)), (10, (3, 2, 6)), (11, (5, 3, 5))):
        f.box((x0, y0, z), (13 - x0, y1, z), STONE)
    f.box((4, 8, 1), (4, 8, 7), STONE)    # the doorway's posts
    f.box((9, 8, 1), (9, 8, 7), STONE)
    # The doorway: sunk two voxels, dark, a glow at its back.
    for p in [p for p in f.v if 5 <= p[0] <= 8 and p[1] >= 6 and 1 <= p[2] <= 6]:
        del f.v[p]
    f.box((5, 5, 1), (8, 5, 6), DARK)
    f.put((6, 5, 3), SOUL)
    f.put((7, 5, 3), SOUL)
    for p in ((2, 1, 9), (3, 1, 9), (10, 7, 9), (4, 2, 10), (9, 6, 10), (11, 8, 8), (0, 8, 8)):
        if p in f.v:
            f.v[p] = MOSS
    save(path, (14, 10, 12), [f])


# --------------------------------------------------------- pickups, props

GOLD = metal((232, 186, 64), 1.0, 0.3)
LIQUID = (204, 34, 48)
FLASK = glass((210, 230, 240), 0.6, 0.2)
CORK = (150, 110, 70)
LEATHER = (120, 76, 44)
SHAFT = (176, 136, 84)
FEATHER = (236, 232, 222)
WOOD = (122, 80, 46)


def coin(path):
    """A gold coin on its edge, 6 across, 2 thick, a square stamped out on
    each face."""
    f = Fig((6, 4, 6))
    f.rbox((0, 1, 0), (5, 2, 5), GOLD, bevel=1, axes=1)
    for x, z in ((0, 0), (0, 5), (5, 0), (5, 5)):
        f.v.pop((x, 1, z), None)
        f.v.pop((x, 2, z), None)
    for y in (0, 3):
        f.box((2, y, 2), (3, y, 3), GOLD)
    save(path, (6, 4, 6), [f])


def potion(path):
    """A flask of red: a bulb of glass round the liquid, its neck, a cork."""
    f = Fig((5, 5, 7))
    f.rbox((0, 0, 0), (4, 4, 4), FLASK)
    f.box((1, 1, 0), (3, 3, 3), LIQUID)
    f.box((2, 2, 4), (2, 2, 5), FLASK)
    f.put((2, 2, 4), LIQUID)
    f.put((2, 2, 6), CORK)
    save(path, (5, 5, 7), [f])


def quiver(path):
    """A leather quiver standing, arrows out of its top, their feathers."""
    f = Fig((5, 5, 8))
    f.rbox((1, 1, 0), (3, 3, 5), LEATHER, axes=2)
    f.box((1, 3, 3), (3, 3, 3), BELT)
    for x, y in ((1, 2), (2, 1), (3, 3)):
        f.put((x, y, 6), SHAFT)
        f.put((x, y, 7), FEATHER)
    f.put((2, 2, 6), SHAFT)
    save(path, (5, 5, 8), [f])


def axe(path):
    """An axe standing on its haft, the blade of steel to one side, a spike
    to the other."""
    f = Fig((7, 3, 10))
    f.box((3, 1, 0), (3, 1, 9), WOOD)
    f.rbox((4, 1, 5), (6, 1, 9), STEEL, axes=1)
    f.box((4, 1, 6), (6, 1, 8), STEEL)
    f.box((1, 1, 7), (2, 1, 7), STEEL)
    f.box((3, 0, 6), (3, 2, 8), IRON)
    save(path, (7, 3, 10), [f])


def chest(path):
    """A chest of wood bound in iron, 12 across: shut (0) and open (1),
    its lid stood up behind and gold inside."""
    size = (12, 10, 14)

    def body(f):
        f.box((0, 2, 0), (11, 8, 5), WOOD)
        f.box((1, 3, 3), (10, 7, 5), None)
        for p in [p for p in f.v if f.v[p] is None]:
            del f.v[p]
        for x in (2, 9):
            f.box((x, 2, 0), (x, 8, 0), IRON)
            f.box((x, 8, 0), (x, 8, 5), IRON)
            f.box((x, 2, 0), (x, 2, 5), IRON)

    shut = Fig(size)
    body(shut)
    shut.rbox((0, 2, 6), (11, 8, 8), WOOD, axes=1)
    for x in (2, 9):
        shut.box((x, 2, 6), (x, 8, 6), IRON)
        shut.rbox((x, 2, 6), (x, 8, 8), IRON, axes=1)
    shut.box((5, 9, 4), (6, 9, 6), GOLD)          # the lock

    open_ = Fig(size)
    body(open_)
    open_.box((1, 3, 3), (10, 7, 3), GOLD)        # the gold inside
    open_.box((3, 4, 4), (5, 5, 4), GOLD)
    open_.box((7, 5, 4), (8, 6, 4), GOLD)
    open_.rbox((0, 0, 6), (11, 2, 12), WOOD, axes=1)
    for x in (2, 9):
        open_.box((x, 0, 6), (x, 0, 12), IRON)
        open_.box((x, 2, 12), (x, 0, 12), IRON)
    for (x, y, z) in [p for p in open_.v if p[1] <= 2 and p[2] >= 6]:
        if x in (2, 9) and (y == 0 or z == 12):
            open_.v[(x, y, z)] = IRON
    save(path, size, [shut, open_])


def gate(path):
    """The way out: an arch of stone 21 across with a portcullis of iron
    bars, shut (0) and raised into the arch (1), only its spikes showing."""
    size = (21, 4, 20)

    def arch(f):
        f.box((0, 0, 0), (3, 3, 19), STONE)
        f.box((17, 0, 0), (20, 3, 19), STONE)
        f.box((4, 0, 15), (16, 3, 19), STONE)
        for x, z in ((4, 14), (16, 14), (4, 13), (16, 13), (5, 14), (15, 14)):
            f.box((x, 0, z), (x, 3, z), STONE)
        f.box((9, 0, 19), (11, 0, 19), None)    # the keystone stands out
        for p in [p for p in f.v if f.v[p] is None]:
            del f.v[p]
        for z in range(0, 20, 5):               # courses of the pillars, a groove
            for x in (0, 20):
                f.v.pop((x, 0, z), None)

    bars = (5, 7, 9, 11, 13, 15)
    shut = Fig(size)
    arch(shut)
    for x in bars:
        shut.box((x, 1, 0), (x, 2, 14), IRON)
    for z in (4, 10):
        shut.box((5, 1, z), (15, 1, z), IRON)
    raised = Fig(size)
    arch(raised)
    for x in bars:
        raised.box((x, 1, 12), (x, 2, 14), IRON)
    save(path, size, [shut, raised])


FLAME = glow((255, 140, 30))
FLAME_TIP = glow((255, 228, 140))


def torch(path):
    """A brazier: an iron post, a bowl, a flame that glows."""
    f = Fig((4, 4, 9))
    f.box((1, 1, 0), (2, 2, 4), IRON)
    f.box((0, 0, 0), (3, 3, 0), IRON)
    f.rbox((0, 0, 5), (3, 3, 6), IRON, axes=2)
    f.box((1, 1, 6), (2, 2, 7), FLAME)
    f.put((1, 2, 8), FLAME_TIP)
    f.put((2, 1, 8), FLAME_TIP)
    save(path, (4, 4, 9), [f])


def arrow(path):
    """An arrow flying +y: feathers, the shaft, a head of steel."""
    f = Fig((1, 7, 1))
    f.put((0, 0, 0), FEATHER)
    f.box((0, 1, 0), (0, 5, 0), SHAFT)
    f.put((0, 6, 0), STEEL)
    save(path, (1, 7, 1), [f])


def sling_stone(path):
    f = Fig((2, 2, 2))
    f.box((0, 0, 0), (1, 1, 1), PEBBLE)
    save(path, (2, 2, 2), [f])


# ------------------------------------------------------------------ blocks
# 10 each way, plain colours (a block takes no material). Stones a little
# apart in colour as stones are; seams sunk a voxel, never painted.

N = 10
FLAGS = [(92, 90, 96), (102, 99, 104), (86, 84, 92)]
FLOOR_CORE = (70, 68, 76)
BRICKS = [(78, 74, 86), (88, 84, 94), (70, 67, 79)]
WALL_CORE = (54, 52, 62)


def floor(path):
    """Flagstones: the top layer cut into stones by grooves a voxel deep,
    the rows shifted by half a stone."""
    f = Fig((N, N, N))
    f.box((0, 0, 0), (N - 1, N - 1, N - 2), FLOOR_CORE)
    for x in range(N):
        for y in range(N):
            row = y // 5
            u = (x + 3 * row) % N
            if y % 5 == 0 or u % 5 == 0:
                continue
            f.put((x, y, N - 1), FLAGS[(u // 5 + 2 * row) % 3])
    save(path, (N, N, N), [f])


def wall(path):
    """Dungeon stone: courses of blocks 5 high and 5 long, each course
    shifted, mortar sunk a voxel on every side and on top; each stone a
    shade of stone by where it lies."""
    f = Fig((N, N, N))
    for x in range(N):
        for y in range(N):
            for z in range(N):
                outer = [x == 0, x == N - 1, y == 0, y == N - 1, z == N - 1]
                if not any(outer):
                    f.put((x, y, z), WALL_CORE)
                    continue
                if z == N - 1:
                    u, v = x, (y + 2 * (x // 5)) % N
                    seam = u % 5 == 0 or v % 5 == 0
                    stone = u // 5 + v // 5 * 2 + 1
                else:
                    u = y if x in (0, N - 1) else x
                    course = z // 5
                    w = (u + 2 + 3 * course) % N
                    seam = z % 5 == 0 or w % 5 == 0
                    stone = w // 5 + 2 * course + (x + y) % 2
                if seam:
                    continue
                f.put((x, y, z), BRICKS[stone % 3])
    save(path, (N, N, N), [f])


def rubble(path):
    """A low heap of fallen stones: a few blocks of stone, bevelled, the
    biggest in the middle."""
    f = Fig((N, N, N))
    rng = random.Random(7)
    f.rbox((2, 3, 0), (6, 6, 2), BRICKS[1], axes=2)
    for lo, hi in (((6, 1, 0), (8, 3, 1)), ((1, 6, 0), (3, 8, 1)), ((5, 6, 0), (7, 8, 0)),
                   ((3, 4, 3), (5, 5, 3)), ((7, 5, 0), (8, 6, 2))):
        f.rbox(lo, hi, BRICKS[rng.randrange(3)], axes=2)
    for p in ((1, 1, 0), (8, 8, 0), (4, 1, 0)):
        f.put(p, FLAGS[rng.randrange(3)])
    save(path, (N, N, N), [f])


# --------------------------------------------------------------------- main

# --- the rooms ---------------------------------------------------------------
# Each room a map seen from above, the far (north) row first: # a wall two
# blocks high, . floor, r rubble on the floor, and the things standing on a
# floor cell: H the heroes' start, g a goblin, s a slinger, c a chest
# (its props give), C a crypt, W the warden, G the gate (two cells, the
# left one marked), t a torch, p a potion, q arrows.

ROOMS = {
    "01_gate": [
        "##############GG##############",
        "#.....t.............t........#",
        "#............................#",
        "#....g...........#####.......#",
        "#................#####...g...#",
        "#..rr........................#",
        "#............................#",
        "#..........s.................#",
        "#.t......................c.t.#",
        "#####....................#####",
        "#####..........H.........#####",
        "##############################",
    ],
    "02_hall": [
        "##################################GG##",
        "#........t...........t...........#..##",
        "#....................................#",
        "#..##....##....##....##....##........#",
        "#..##....##....##....##....##....g...#",
        "#...........g.................s......#",
        "#..s.................g...............#",
        "#..##....##....##....##....##........#",
        "#..##....##....##....##....##...rr...#",
        "#....................................#",
        "#.H......t..............c....t.......#",
        "######################################",
    ],
    "03_crypt": [
        "##############GG##############",
        "#....t.......#..#......t.....#",
        "#............#..#............#",
        "#..C......................C..#",
        "#............................#",
        "#.....####..........####.....#",
        "#.....####....s.....####.....#",
        "#............................#",
        "#..rr.....................q..#",
        "#.t.........................t#",
        "#.c...........H..............#",
        "##############################",
    ],
    "04_warden": [
        "##############################",
        "#.....t......#####.....t.....#",
        "#............................#",
        "#..##....................##..#",
        "#..##.........W..........##..#",
        "#............................#",
        "#............................#",
        "#..##....................##..#",
        "#..##....................##..#",
        "#.t..........................#",
        "#.p...........H............q.#",
        "##############################",
    ],
}

NEXT = {"01_gate": "02_hall", "02_hall": "03_crypt", "03_crypt": "04_warden"}
GIVES = {"01_gate": "potion", "02_hall": "axe_drop", "03_crypt": "quiver"}
TORCH_LIGHT = 'light = { at = [0, 0, 8], radius = 60, color = "#ff9a40" }'


def level(name, rows):
    """A room as a level of blocks 10 each way, three layers: the floor,
    and the walls two blocks high on it."""
    path = GAME / "levels" / f"{name}.toml"
    if path.exists():
        print("kept", path)
        return
    w, d = len(rows[0]), len(rows)
    assert all(len(r) == w for r in rows), f"{name}: rows of other widths"
    blocks = [("floor", "solid"), ("wall", "solid"), ("rubble", "decor")]
    cells, things, places, pieces = {}, [], [], []
    for row_i, row in enumerate(rows):
        y = d - 1 - row_i
        for x, ch in enumerate(row):
            cells[(x, y, 0)] = (1, 0)
            if ch == "#":
                cells[(x, y, 1)] = (2, 0)
                cells[(x, y, 2)] = (2, 0)
                continue
            if ch == "r":
                cells[(x, y, 1)] = (3, 0)
            at = (x * 10 + 5, y * 10 + 5, 10)
            if ch == "H":
                things.append({"kind": "hero", "at": at})
                places.append({"name": "start", "at": at, "facing": (0, 1)})
            elif ch == "g":
                things.append({"kind": "goblin", "at": at})
            elif ch == "s":
                things.append({"kind": "slinger", "at": at})
            elif ch == "C":
                things.append({"kind": "crypt", "at": at})
            elif ch == "W":
                things.append({"kind": "warden", "at": at})
            elif ch == "c":
                things.append({"kind": "chest", "at": at, "props": {"gives": GIVES.get(name, "potion")}})
            elif ch == "p":
                things.append({"kind": "potion", "at": at})
            elif ch == "q":
                things.append({"kind": "quiver", "at": at})
            elif ch == "t":
                pieces.append(at)
            elif ch == "G" and row[x - 1] != "G":
                things.append({"kind": "gate", "at": (x * 10 + 10, y * 10 + 5, 10), "props": {"to": NEXT.get(name, "")}})
    write_level(path, 10, (w, d, 3), blocks, cells, things, places, view="above")
    with open(path, "a") as f:
        for at in pieces:
            f.write('\n[[thing]]\nmodel = "torch.vvx"\nat = [%d, %d, %d]\n%s\n' % (*at, TORCH_LIGHT))
    print("wrote", path)


def levels():
    (GAME / "levels").mkdir(parents=True, exist_ok=True)
    for name, rows in ROOMS.items():
        level(name, rows)


def main():
    (GAME / "blocks").mkdir(parents=True, exist_ok=True)
    TEMPLATE.mkdir(parents=True, exist_ok=True)
    for name, tunic in TUNICS.items():
        hero(GAME / f"{name}.vvx", tunic)
    goblin(GAME / "goblin.vvx")
    slinger(GAME / "slinger.vvx")
    warden(GAME / "warden.vvx")
    crypt(GAME / "crypt.vvx")
    coin(GAME / "coin.vvx")
    potion(GAME / "potion.vvx")
    quiver(GAME / "quiver.vvx")
    axe(GAME / "axe.vvx")
    chest(GAME / "chest.vvx")
    gate(GAME / "gate.vvx")
    torch(GAME / "torch.vvx")
    arrow(GAME / "arrow.vvx")
    sling_stone(GAME / "stone.vvx")
    floor(GAME / "blocks" / "floor.vvx")
    wall(GAME / "blocks" / "wall.vvx")
    rubble(GAME / "blocks" / "rubble.vvx")
    # The RPG template: the same figures and props.
    hero(TEMPLATE / "hero.vvx", TUNICS["hero"])
    hero(TEMPLATE / "hero2.vvx", TUNICS["hero2"])
    goblin(TEMPLATE / "goblin.vvx")
    slinger(TEMPLATE / "slinger.vvx")
    chest(TEMPLATE / "chest.vvx")
    potion(TEMPLATE / "potion.vvx")
    coin(TEMPLATE / "coin.vvx")
    arrow(TEMPLATE / "arrow.vvx")
    sling_stone(TEMPLATE / "stone.vvx")
    levels()


if __name__ == "__main__":
    main()
