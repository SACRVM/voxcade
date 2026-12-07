#!/usr/bin/env python3
"""Makes Warriors of Vox's small props (games/warriorsofvox: the coin, the potion, the
quiver, the arrow, the sling's stone) and the older figures and props of
the RPG template (templates/rpg), all as .vvx. Warriors of Vox's figures, blocks,
levels and decor have generators of their own (tools/gen_warriorsofvox_*.py).

It makes what is missing and keeps every file there: once made, the
models are the user's, shaped in the voxel editor (a file deleted is
made again). The figures are small and plain on purpose, built from
clean boxes (tools/figures.py): the hero 16 voxels tall in blocks of 10,
facing +y, one colour a material (the engine lights them). A first
result: placeholders for the owner to reshape. Plain Python, no numpy.

    python3 tools/gen_warriorsofvox.py"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import figures  # noqa: E402
from figures import Fig, face, metal, save  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
GAME = ROOT / "games" / "warriorsofvox"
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


# ------------------------------------------------------------- the crypt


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


# --------------------------------------------------------------------- main

def main():
    # Warriors of Vox's small props. Its figures are tools/gen_warriorsofvox_figures.py's,
    # its blocks, camp and missions tools/gen_warriorsofvox_blocks.py's and
    # tools/gen_warriorsofvox_levels.py's, its decor tools/gen_warriorsofvox_decor.py's.
    TEMPLATE.mkdir(parents=True, exist_ok=True)
    coin(GAME / "coin.vvx")
    potion(GAME / "potion.vvx")
    quiver(GAME / "quiver.vvx")
    arrow(GAME / "arrow.vvx")
    sling_stone(GAME / "stone.vvx")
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


if __name__ == "__main__":
    main()
