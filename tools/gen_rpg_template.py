#!/usr/bin/env python3
"""The RPG template's models (templates/rpg): the heroes, the two foes
(the mossback, a hunched creature of stone and moss that slams with its
fists, and the hexer, a hooded caster who throws embers), the merchant,
the gear (weapons standing on their grip, armour, artifacts), the camp
(a fire, the merchant's stall) and the small things (a chest, coins,
arrows, the ember, loot's glint).

The figures are humanoid rigs 32 voxels tall made with `figures.humanoid`
(u = 4: the parts body, head, arm_left, arm_right, leg_left, leg_right
and the empty hand_left, hand_right), then reshaped: hair, clothes, a
face, edges cut back. They are placeholders for the owner to reshape in
the voxel editor.

A weapon stands on its grip: the pivot (the middle of its bottom) is
where the hand holds it, its length up +z; the rig's hands point that
way forward. Blades and bows lie wide across x, so they read from above
in the game and from the front in an inventory's slot. Items that are
not held (armour, artifacts) face +y, as a slot shows them.

One colour a material (the engine lights and shades), no outline.

    python3 tools/gen_rpg_template.py [--force]

Writes only the files that are missing in templates/rpg (they are the
owner's once there); --force writes every one anew."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import vvx  # noqa: E402
from figures import humanoid, save_rig  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
GAME = ROOT / "templates" / "rpg"
FORCE = "--force" in sys.argv

MATERIALS = {}


def metal(rgb, shine=0.9, rough=0.4):
    MATERIALS[rgb] = {"_type": "_metal", "_metal": str(shine), "_rough": str(rough)}
    return rgb


def glow(rgb, strength=1.0):
    MATERIALS[rgb] = {"_type": "_emit", "_emit": str(strength)}
    return rgb


def glass(rgb, see=0.5):
    MATERIALS[rgb] = {"_type": "_glass", "_trans": str(see), "_rough": "0.1"}
    return rgb


def wanted(path):
    if path.exists() and not FORCE:
        print(f"{path.relative_to(GAME)}: kept (there already)")
        return False
    path.parent.mkdir(parents=True, exist_ok=True)
    return True


# ---------------------------------------------------------------- colours

SKIN = (232, 184, 140)
SKIN_DEEP = (168, 112, 78)
EYE = (30, 26, 36)
MOUTH = (150, 72, 66)
BOOT = (78, 52, 36)
LEATHER = (132, 92, 56)
BELT = (70, 48, 32)
BUCKLE = metal((222, 190, 92))
TROUSERS = (64, 62, 78)
STEEL = metal((206, 212, 222), 1.0, 0.3)
DARK_STEEL = metal((96, 102, 116), 1.0, 0.4)
GOLD = metal((232, 186, 72), 1.0, 0.3)
WOOD = (122, 82, 48)
WOOD_DARK = (84, 56, 34)
STRING = (230, 220, 190)

# Each hero: hair, scarf, tunic.
HEROES = {
    "hero": ((98, 60, 34), (190, 52, 44), (58, 92, 150)),
    "hero2": ((222, 186, 98), (60, 140, 84), (128, 86, 54)),
    "hero3": ((40, 34, 40), (122, 70, 160), (72, 112, 96)),
    "hero4": ((178, 76, 36), (224, 176, 52), (150, 52, 58)),
}


# ------------------------------------------------------------------ figures
# humanoid(u=4): body x 4..11, y 0..3, z 12..23; head x 4..11, y -2..5,
# z 24..31; arms x 0..3 and 12..15; legs x 4..7 and 8..11, z 0..11. The
# front is +y, the middle (8, 2).

def parts_of(figure):
    names = ("body", "head", "arm_left", "arm_right", "leg_left", "leg_right", "hand_left", "hand_right")
    return dict(zip(names, figure))


def bevel_head(head, lo, hi):
    """The head's four upright edges cut back: no cube."""
    for x in (lo[0], hi[0]):
        for y in (lo[1], hi[1]):
            head.cut((x, y, lo[2]), (x, y, hi[2]))
    for x in (lo[0], hi[0]):                                  # and its crown's edges
        head.cut((x, lo[1], hi[2]), (x, hi[1], hi[2]))
    for y in (lo[1], hi[1]):
        head.cut((lo[0], y, hi[2]), (hi[0], y, hi[2]))


def wanderer(path, hair, scarf, tunic):
    """A wanderer: side-swept hair, a scarf with its end blowing behind, a
    tunic to the thighs, gloves, boots."""
    if not wanted(path):
        return
    p = parts_of(humanoid(4, SKIN, tunic, TROUSERS))
    head, body = p["head"], p["body"]
    bevel_head(head, (4, -2, 24), (11, 5, 31))
    head.box((5, -1, 32), (10, 4, 32), hair)                  # hair with some volume on top
    head.cut((5, -1, 32), (5, -1, 32))
    head.cut((10, -1, 32), (10, -1, 32))
    head.paint((4, -2, 29), (11, 5, 31), hair)                # the crown
    head.paint((4, -2, 25), (11, -1, 31), hair)               # the back of the head
    head.paint((4, -2, 27), (4, 4, 31), hair)                 # the sides over the ears
    head.paint((11, -2, 27), (11, 4, 31), hair)
    head.paint((5, 5, 29), (10, 5, 29), SKIN)                 # the brow
    head.paint((4, 5, 30), (8, 5, 30), hair)                  # the fringe swept to one side
    head.paint((5, 5, 29), (6, 5, 29), hair)
    head.paint((6, 5, 27), (6, 5, 27), EYE)                   # the eyes
    head.paint((9, 5, 27), (9, 5, 27), EYE)
    head.box((7, 6, 26), (8, 6, 26), SKIN)                    # a nose that stands out
    head.paint((7, 5, 25), (8, 5, 25), MOUTH)
    # The tunic: a hem over the thighs, a belt, the scarf.
    body.box((4, 0, 9), (11, 3, 11), tunic)
    body.cut((4, 0, 9), (4, 0, 9))
    body.cut((11, 0, 9), (11, 0, 9))
    body.cut((4, 3, 9), (4, 3, 9))
    body.cut((11, 3, 9), (11, 3, 9))
    body.paint((4, 0, 13), (11, 3, 13), BELT)
    body.paint((7, 3, 13), (8, 3, 13), BUCKLE)
    body.box((10, 4, 11), (10, 4, 12), LEATHER)               # a pouch on the belt
    body.paint((4, 0, 22), (11, 3, 23), scarf)                # the scarf round the neck
    body.box((5, -1, 22), (10, 4, 23), scarf)
    body.box((8, -2, 16), (9, -1, 22), scarf)                 # its end down the back
    for arm, x0 in ((p["arm_left"], 0), (p["arm_right"], 12)):
        arm.paint((x0, 0, 12), (x0 + 3, 3, 14), LEATHER)      # gloves
        arm.paint((x0, 0, 15), (x0 + 3, 3, 15), SKIN)         # the wrist
        arm.cut((x0, 0, 23), (x0, 0, 23))                     # shoulders cut back
        arm.cut((x0 + 3, 0, 23), (x0 + 3, 0, 23))
        arm.cut((x0, 3, 23), (x0, 3, 23))
        arm.cut((x0 + 3, 3, 23), (x0 + 3, 3, 23))
    for leg, x0 in ((p["leg_left"], 4), (p["leg_right"], 8)):
        leg.paint((x0, 0, 0), (x0 + 3, 3, 4), BOOT)
        leg.paint((x0, 0, 5), (x0 + 3, 3, 5), LEATHER)        # the boots' cuffs
        leg.box((x0, 4, 0), (x0 + 3, 4, 1), BOOT)             # toes forward
    save_rig(path, MATERIALS, list(p.values()), (8, 2))


MOSS = (82, 128, 58)
STONE = (128, 124, 116)
STONE_DARK = (92, 88, 84)
CAP = (196, 120, 70)
CAP_SPOT = (240, 226, 196)
MOSS_EYE = glow((150, 236, 120), 1.0)


def mossback(path):
    """The mossback: a hunched creature of stone, moss over its back, a
    shelf of mushrooms on its head, great fists, glowing eyes."""
    if not wanted(path):
        return
    p = parts_of(humanoid(4, STONE, STONE, STONE_DARK))
    head, body = p["head"], p["body"]
    bevel_head(head, (4, -2, 24), (11, 5, 31))
    head.cut((4, -2, 30), (11, 5, 31))                        # a low, wide head
    head.box((3, -1, 24), (12, 4, 28), STONE)
    head.cut((3, -1, 24), (3, -1, 28))
    head.cut((12, -1, 24), (12, -1, 28))
    head.cut((3, 4, 24), (3, 4, 28))
    head.cut((12, 4, 24), (12, 4, 28))
    head.paint((5, 5, 27), (6, 5, 27), MOSS_EYE)              # glowing eyes under a brow
    head.paint((9, 5, 27), (10, 5, 27), MOSS_EYE)
    head.box((4, 6, 28), (11, 6, 28), STONE_DARK)             # the brow juts out
    head.paint((6, 5, 25), (9, 5, 25), STONE_DARK)            # a grim mouth
    head.box((4, -2, 29), (9, 3, 29), MOSS)                   # moss on the crown
    head.box((5, -1, 30), (7, 1, 31), CAP)                    # mushrooms
    head.box((4, -2, 32), (8, 2, 32), CAP)
    head.paint((5, -1, 32), (5, -1, 32), CAP_SPOT)
    head.paint((7, 1, 32), (7, 1, 32), CAP_SPOT)
    head.box((9, 0, 30), (9, 0, 30), CAP)
    head.box((8, -1, 31), (10, 1, 31), CAP)
    body.box((3, -3, 14), (12, -1, 24), MOSS)                 # the hump of moss on its back
    body.cut((3, -3, 24), (12, -3, 24))
    body.cut((3, -3, 14), (3, -3, 24))
    body.cut((12, -3, 14), (12, -3, 24))
    body.box((5, -4, 17), (10, -4, 22), MOSS)
    body.paint((4, 0, 12), (11, 3, 13), STONE_DARK)
    for arm, x0, out in ((p["arm_left"], 0, -1), (p["arm_right"], 12, 1)):
        xs = (x0 - 1, x0 + 3) if out < 0 else (x0, x0 + 4)
        arm.box((xs[0], -1, 10), (xs[1], 4, 15), STONE_DARK)  # great fists hanging low
        arm.paint((xs[0], -1, 10), (xs[1], 4, 10), STONE_DARK)
        arm.box((x0, 0, 20), (x0 + 3, 3, 23), MOSS)           # moss on the shoulders
    for leg, x0 in ((p["leg_left"], 4), (p["leg_right"], 8)):
        leg.box((x0, 4, 0), (x0 + 3, 4, 1), STONE_DARK)       # blunt toes
    save_rig(path, MATERIALS, list(p.values()), (8, 2))


ROBE = (66, 46, 92)
ROBE_TRIM = (160, 120, 60)
SHADOW = (24, 20, 30)
HEX_EYE = glow((255, 150, 60), 1.0)


def hexer(path):
    """The hexer: a robe to the ground, a pointed hood, a face in its
    shadow with two embers for eyes."""
    if not wanted(path):
        return
    p = parts_of(humanoid(4, SHADOW, ROBE, ROBE))
    head, body = p["head"], p["body"]
    bevel_head(head, (4, -2, 24), (11, 5, 31))
    head.paint((4, -2, 24), (11, 5, 31), ROBE)                # the hood
    head.paint((5, 5, 25), (10, 5, 29), SHADOW)               # the face in its shadow
    head.paint((6, 5, 27), (6, 5, 27), HEX_EYE)
    head.paint((9, 5, 27), (9, 5, 27), HEX_EYE)
    head.box((5, -1, 32), (10, 3, 32), ROBE)                  # its point, leaning back
    head.box((6, -2, 33), (9, 1, 33), ROBE)
    head.box((7, -3, 34), (8, -1, 34), ROBE)
    head.box((7, -4, 35), (8, -3, 35), ROBE)
    body.box((3, -1, 1), (12, 4, 11), ROBE)                   # the robe to the ground
    for x in (3, 12):
        for y in (-1, 4):
            body.cut((x, y, 1), (x, y, 11))
    body.paint((3, -1, 1), (12, 4, 1), ROBE_TRIM)             # its hem
    body.paint((7, 3, 12), (8, 4, 23), ROBE_TRIM)             # a band down the front
    body.paint((4, 0, 13), (11, 3, 13), BELT)
    for arm, x0 in ((p["arm_left"], 0), (p["arm_right"], 12)):
        arm.paint((x0, 0, 12), (x0 + 3, 3, 13), SKIN_DEEP)    # thin hands
        arm.paint((x0, 0, 14), (x0 + 3, 3, 14), ROBE_TRIM)    # the sleeves' trim
    save_rig(path, MATERIALS, list(p.values()), (8, 2))


HAT = (96, 70, 46)
APRON = (186, 160, 120)
BEARD = (214, 210, 200)
PACK = (126, 98, 66)


def merchant(path):
    """The merchant: a wide hat, a white beard, an apron, a big pack."""
    if not wanted(path):
        return
    p = parts_of(humanoid(4, SKIN, (70, 104, 90), TROUSERS))
    head, body = p["head"], p["body"]
    bevel_head(head, (4, -2, 24), (11, 5, 31))
    head.paint((6, 5, 28), (6, 5, 28), EYE)
    head.paint((9, 5, 28), (9, 5, 28), EYE)
    head.box((7, 6, 27), (8, 6, 27), SKIN)                    # the nose
    head.paint((4, 3, 24), (11, 5, 26), BEARD)                # the beard
    head.box((5, 6, 24), (10, 6, 25), BEARD)
    head.box((6, 6, 22), (9, 6, 23), BEARD)
    head.paint((7, 5, 26), (8, 5, 26), MOUTH)
    head.box((2, -4, 31), (13, 7, 31), HAT)                   # the brim
    for x in (2, 13):
        for y in (-4, 7):
            head.cut((x, y, 31), (x, y, 31))
    head.box((5, -1, 32), (10, 4, 34), HAT)                   # the crown
    head.paint((5, -1, 32), (10, 4, 32), ROBE_TRIM)           # its band
    body.paint((5, 3, 12), (10, 3, 21), APRON)
    body.box((5, 4, 9), (10, 4, 13), APRON)
    body.box((4, -5, 13), (11, -1, 24), PACK)                 # the pack on his back
    body.paint((4, -5, 24), (11, -1, 24), LEATHER)
    body.box((5, -6, 15), (10, -6, 19), LEATHER)              # its pocket
    body.box((3, 0, 21), (3, 3, 23), LEATHER)                 # its straps
    body.box((12, 0, 21), (12, 3, 23), LEATHER)
    save_rig(path, MATERIALS, list(p.values()), (8, 2))


# ----------------------------------------------------------------- weapons

def held(path, cells):
    """Voxels by (x, y, z) from the pivot cell: a model of one frame, its
    box symmetric about the pivot across and deep."""
    if not wanted(path):
        return
    rx = max(abs(x) for x, _, _ in cells)
    ry = max(abs(y) for _, y, _ in cells)
    size = (2 * rx + 1, 2 * ry + 1, max(z for _, _, z in cells) + 1)
    frame = {(x + rx, y + ry, z): vvx._material(c, MATERIALS.get(c)) for (x, y, z), c in cells.items()}
    vvx._write(path, size, [(None, frame)])
    print(f"{path.relative_to(GAME)}: size {list(size)}")


def frames(path, size, pivot, many):
    """Several frames of voxels by (x, y, z) from the pivot (x, y)."""
    if not wanted(path):
        return
    blocks = []
    for cells in many:
        blocks.append((None, {(x + pivot[0], y + pivot[1], z): vvx._material(c, MATERIALS.get(c)) for (x, y, z), c in cells.items()}))
    vvx._write(path, size, blocks)
    print(f"{path.relative_to(GAME)}: size {list(size)}, {len(many)} frames")


def box(cells, lo, hi, c):
    for x in range(lo[0], hi[0] + 1):
        for y in range(lo[1], hi[1] + 1):
            for z in range(lo[2], hi[2] + 1):
                cells[(x, y, z)] = c


def cut(cells, lo, hi):
    for p in [p for p in cells if all(lo[a] <= p[a] <= hi[a] for a in range(3))]:
        del cells[p]


EMBER = glow((255, 138, 52), 1.0)
EMBER_CORE = glow((255, 222, 140), 1.0)
MOON = glow((170, 210, 255), 0.8)
STAR = glow((255, 236, 150), 0.9)
GRIP = (90, 58, 34)


def blades():
    sword = {}
    box(sword, (0, 0, 0), (0, 0, 2), GRIP)                    # the grip in the fist
    box(sword, (-3, 0, 3), (3, 0, 3), STEEL)                  # the cross-guard
    box(sword, (-1, 0, 4), (1, 0, 15), STEEL)                 # the blade, wide across
    box(sword, (0, 0, 16), (0, 0, 16), STEEL)                 # its point
    held(GAME / "weapons" / "short_sword.vvx", sword)

    ember = {}
    box(ember, (0, 0, 0), (0, 0, 2), WOOD_DARK)
    box(ember, (-3, 0, 3), (3, 0, 3), GOLD)
    box(ember, (-2, 0, 4), (2, 0, 16), DARK_STEEL)            # a broad dark blade ...
    box(ember, (0, 0, 5), (0, 0, 15), EMBER)                  # ... a glowing seam down it
    box(ember, (-1, 0, 17), (1, 0, 17), DARK_STEEL)
    box(ember, (0, 0, 18), (0, 0, 18), DARK_STEEL)
    held(GAME / "weapons" / "ember_blade.vvx", ember)

    glaive = {}
    box(glaive, (0, 0, 0), (0, 0, 12), WOOD)                  # a long haft
    box(glaive, (0, 0, 4), (0, 0, 5), LEATHER)
    box(glaive, (-1, 0, 13), (1, 0, 13), GOLD)
    box(glaive, (-1, 0, 14), (1, 0, 21), MOON)                # a moon-pale blade ...
    for z, x in ((15, 2), (16, 3), (17, 3), (18, 3), (19, 2)):
        box(glaive, (2, 0, z), (x, 0, z), MOON)               # ... curved out to one side
    box(glaive, (0, 0, 22), (0, 0, 22), MOON)
    held(GAME / "weapons" / "moon_glaive.vvx", glaive)


def bows():
    def bow(path, limb, string, reach, grip=GRIP, tips=None):
        cells = {}
        box(cells, (0, 0, 0), (0, 0, 1), grip)                # the grip
        for i in range(1, reach + 1):                         # the limbs bend back to the tips
            z = 2 if i < reach // 2 else 1
            box(cells, (i, 0, z), (i, 0, z), limb)
            box(cells, (-i, 0, z), (-i, 0, z), limb)
        box(cells, (-1, 0, 2), (1, 0, 2), limb)
        box(cells, (-reach, 0, 0), (reach, 0, 0), string)     # the string
        box(cells, (0, 0, 0), (0, 0, 1), grip)
        if tips:
            box(cells, (reach, 0, 1), (reach, 0, 1), tips)
            box(cells, (-reach, 0, 1), (-reach, 0, 1), tips)
        held(GAME / "weapons" / path, cells)

    bow("hunting_bow.vvx", WOOD, STRING, 7)
    bow("recurve_bow.vvx", WOOD_DARK, STRING, 8, LEATHER, GOLD)
    bow("star_bow.vvx", (60, 66, 110), STAR, 9, GOLD, STAR)


def shield():
    cells = {}
    box(cells, (-4, -5, 1), (4, 5, 2), WOOD)                  # oak boards, facing forward
    for x in (-4, 4):
        for y in (-5, 5):
            cut(cells, (x, y, 1), (x, y, 2))
    box(cells, (-4, -1, 3), (4, 1, 3), DARK_STEEL)            # an iron band across
    box(cells, (-1, -1, 3), (1, 1, 4), STEEL)                 # the boss
    held(GAME / "weapons" / "shield.vvx", cells)


def staff():
    cells = {}
    box(cells, (0, 0, 0), (0, 0, 16), WOOD_DARK)
    box(cells, (-1, 0, 16), (1, 0, 16), WOOD_DARK)            # a fork holding ...
    box(cells, (-1, 0, 17), (-1, 0, 19), WOOD_DARK)
    box(cells, (1, 0, 17), (1, 0, 19), WOOD_DARK)
    box(cells, (0, 0, 17), (0, 0, 18), EMBER_CORE)            # ... a coal
    held(GAME / "weapons" / "hex_staff.vvx", cells)


# ------------------------------------------------- items not held (front +y)

def flat(path, rows, colours, depth=2):
    """A picture of rows (top first) drawn `depth` voxels deep, facing +y:
    an item for the bag's slots."""
    if not wanted(path):
        return
    h, w = len(rows), max(len(r) for r in rows)
    cells = {}
    for i, row in enumerate(rows):
        for x, ch in enumerate(row):
            if ch == ".":
                continue
            for y in range(depth):
                cells[(x, y, h - 1 - i)] = vvx._material(colours[ch], MATERIALS.get(colours[ch]))
    size = (w + (w % 2 == 0), depth, h)
    vvx._write(path, size, [(None, cells)])
    print(f"{path.relative_to(GAME)}: size {list(size)}")


def armours():
    flat(GAME / "items" / "coat.vvx", [
        "...nnnnnn...",
        ".ccccnncccc.",
        "cccccnnccccc",
        "cccccbbccccc",
        "ccc.cccc.ccc",
        "cc..cccc..cc",
        "cc..cccc..cc",
        "....bbbb....",
        "....cccc....",
        "...cccccc...",
        "...cc..cc...",
    ], {"c": (120, 92, 60), "n": (190, 52, 44), "b": BELT}, depth=3)
    flat(GAME / "items" / "plate.vvx", [
        "..ssss..ssss..",
        ".sssssssssssss",
        "sssddssssddsss",
        "ss.ddddddd..ss",
        "ss.ddddddd..ss",
        "...dddgdddd...",
        "...ddddddd....",
        "...bbbbbbb....",
        "...ddd.ddd....",
    ], {"s": STEEL, "d": DARK_STEEL, "b": BELT, "g": GOLD}, depth=3)
    flat(GAME / "items" / "thornmail.vvx", [
        "t...........t",
        ".mmmm...mmmm.",
        "mmmmmmmmmmmmm",
        "mm.mmmtmmm.mm",
        "mm.mmmmmmm.mm",
        "t..mmtmmmm..t",
        "...mmmmmtm...",
        "...bbbbbbb...",
        "...mmm.mmm...",
    ], {"m": (52, 86, 58), "t": (214, 200, 150), "b": BELT}, depth=3)


def artifacts():
    flat(GAME / "items" / "charm.vvx", [
        "..g...g..",
        "...g.g...",
        "....g....",
        ".hh...hh.",
        "hhhh.hhhh",
        "hhhhhhhhh",
        ".hhhhhhh.",
        "..hhhhh..",
        "...hhh...",
        "....h....",
    ], {"g": GOLD, "h": glow((230, 70, 84), 0.6)})
    flat(GAME / "items" / "orb.vvx", [
        "..ooo..",
        ".ooeoo.",
        "ooeeeoo",
        "oeeeeeo",
        "ooeeeoo",
        ".ooooo.",
        "..ggg..",
        ".ggggg.",
    ], {"o": EMBER, "e": EMBER_CORE, "g": GOLD}, depth=3)
    flat(GAME / "items" / "feather.vvx", [
        "........ww",
        ".......www",
        "......www.",
        ".....wwq..",
        "....wwq...",
        "...wwq....",
        "..wwq.....",
        ".wq.......",
        "q.........",
    ], {"w": (170, 220, 236), "q": (90, 120, 150)}, depth=1)
    flat(GAME / "items" / "bell.vvx", [
        "...h...",
        "..bbb..",
        ".bbbbb.",
        ".bbbbb.",
        ".bbbbb.",
        "bbbbbbb",
        "bbbbbbb",
        "...c...",
    ], {"h": DARK_STEEL, "b": metal((120, 170, 220), 1.0, 0.3), "c": DARK_STEEL}, depth=3)


# ----------------------------------------------------------- small things

def small():
    coin = {}
    box(coin, (-2, 0, 0), (2, 0, 4), GOLD)
    for x in (-2, 2):
        for z in (0, 4):
            cut(coin, (x, 0, z), (x, 0, z))
    held(GAME / "coin.vvx", coin)

    potion = {}
    red = (204, 40, 56)                                        # opaque: the HUD shows it too
    box(potion, (-2, -2, 0), (2, 2, 4), red)                  # the bottle's belly
    for x in (-2, 2):
        for y in (-2, 2):
            cut(potion, (x, y, 0), (x, y, 4))
    box(potion, (0, 0, 5), (0, 0, 6), (220, 214, 200))       # its neck
    box(potion, (0, 0, 7), (0, 0, 7), WOOD)                   # the cork
    held(GAME / "potion.vvx", potion)

    quiver = {}
    box(quiver, (-1, -1, 0), (1, 1, 6), LEATHER)
    box(quiver, (-1, 0, 7), (-1, 0, 8), STRING)
    box(quiver, (0, 0, 7), (0, 0, 9), STRING)
    box(quiver, (1, 0, 7), (1, 0, 8), STRING)
    held(GAME / "quiver.vvx", quiver)

    arrow = {}
    box(arrow, (0, -4, 0), (0, 4, 0), WOOD)                   # flies along +y
    box(arrow, (0, 5, 0), (0, 5, 0), STEEL)
    box(arrow, (-1, -4, 0), (1, -3, 0), STRING)
    held(GAME / "arrow.vvx", arrow)

    ember = {}
    box(ember, (-1, -1, 0), (1, 1, 2), EMBER)
    box(ember, (0, 0, 1), (0, 0, 1), EMBER_CORE)
    for x, y in ((-1, -1), (1, -1), (-1, 1), (1, 1)):
        cut(ember, (x, y, 0), (x, y, 0))
        cut(ember, (x, y, 2), (x, y, 2))
    held(GAME / "ember.vvx", ember)

    glint = {}
    light = glow((255, 244, 200), 0.5)
    for x, y in ((-3, 0), (3, 0), (0, -3), (0, 3), (-2, -2), (2, 2), (-2, 2), (2, -2)):
        box(glint, (x, y, 0), (x, y, 0), light)
    held(GAME / "glint.vvx", glint)

    # The chest: shut, then open with its lid thrown back.
    shut, open_ = {}, {}
    for c in (shut, open_):
        box(c, (-8, -5, 0), (8, 5, 8), WOOD)
        box(c, (-7, -4, 1), (7, 4, 8), WOOD_DARK)
        for x in (-6, 6):
            box(c, (x, -5, 0), (x, 5, 8), DARK_STEEL)          # iron bands
    cut(open_, (-7, -4, 2), (7, 4, 8))                         # hollow
    box(open_, (-6, -3, 2), (6, 3, 5), GOLD)                   # what it holds
    box(shut, (-8, -5, 9), (8, 5, 11), WOOD)                   # the lid
    for x in (-6, 6):
        box(shut, (x, -5, 9), (x, 5, 11), DARK_STEEL)
    box(shut, (-1, 6, 6), (1, 6, 8), GOLD)                     # the lock
    box(open_, (-8, -8, 9), (8, -6, 19), WOOD)                 # the lid up behind
    for x in (-6, 6):
        box(open_, (x, -8, 9), (x, -6, 19), DARK_STEEL)
    frames(GAME / "chest.vvx", (17, 17, 20), (8, 8), [shut, open_])


def camp():
    fire = {}
    rock = (120, 116, 110)
    for x, y in ((-5, -1), (-5, 1), (5, -1), (5, 1), (-1, -5), (1, -5), (-1, 5), (1, 5), (-4, -3), (4, 3), (-4, 3), (4, -3), (-3, -4), (3, 4), (-3, 4), (3, -4)):
        box(fire, (x, y, 0), (x, y, 1), rock)                  # a ring of stones
    box(fire, (-3, 0, 0), (3, 0, 1), WOOD_DARK)                # logs crossed
    box(fire, (0, -3, 0), (0, 3, 1), WOOD)
    box(fire, (-1, -1, 2), (1, 1, 3), EMBER)                   # the flames
    box(fire, (0, 0, 4), (0, 0, 6), EMBER_CORE)
    box(fire, (-1, 0, 4), (-1, 0, 4), EMBER)
    box(fire, (1, 0, 5), (1, 0, 5), EMBER)
    held(GAME / "camp" / "campfire.vvx", fire)

    stall = {}
    cloth = (176, 92, 54)
    for x in (-16, 16):
        for y in (-8, 8):
            box(stall, (x, y, 0), (x, y, 26), WOOD_DARK)        # four posts
    box(stall, (-15, 6, 0), (15, 8, 11), WOOD)                 # the counter in front
    box(stall, (-15, 6, 12), (15, 9, 12), WOOD_DARK)
    box(stall, (-17, -9, 27), (17, 10, 27), cloth)             # the awning
    box(stall, (-17, 10, 24), (17, 10, 26), cloth)
    box(stall, (-15, -8, 0), (15, -7, 16), WOOD)               # shelves behind
    box(stall, (-15, -8, 8), (15, -5, 8), WOOD_DARK)
    box(stall, (-15, -8, 16), (15, -5, 16), WOOD_DARK)
    for i, x in enumerate(range(-13, 14, 4)):                  # wares on the shelves
        c = [glass((214, 40, 56), 0.35), glass((70, 120, 220), 0.35), GOLD][i % 3]
        box(stall, (x, -6, 9), (x + 1, -5, 11), c)
    box(stall, (-12, 7, 13), (-9, 8, 14), LEATHER)             # a bundle on the counter
    box(stall, (8, 7, 13), (11, 8, 13), GOLD)
    held(GAME / "camp" / "stall.vvx", stall)


def main():
    for name, (hair, scarf, tunic) in HEROES.items():
        wanderer(GAME / f"{name}.vvx", hair, scarf, tunic)
    mossback(GAME / "mossback.vvx")
    hexer(GAME / "hexer.vvx")
    merchant(GAME / "merchant.vvx")
    blades()
    bows()
    shield()
    staff()
    armours()
    artifacts()
    small()
    camp()


if __name__ == "__main__":
    main()
