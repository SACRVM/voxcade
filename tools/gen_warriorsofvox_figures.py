#!/usr/bin/env python3
"""Warriors of Vox's figures as figures of parts: the four heroes, the goblin, the
slinger and the warden, blocky humanoids of box limbs turned about their
joints (the dungeon-crawler way the owner named: a head, a body, two arms
and two legs, no walk frames; the kinds' `swing` and the script's poses
turn them). Built on the proportions of a blocky player model (the heroes
32 voxels tall: head 8 by 8 by 8, body 8 wide, 12 high, 4 deep, arms and
legs 4 by 12 by 4), everything else Warriors of Vox's own: faces, clothes, the
goblins, the warden.

Every figure faces +y. Its parts are the engine's humanoid rig's: `body`
(the root), `head`, `arm_left`, `arm_right`, `leg_left`, `leg_right`, and
the empty parts `hand_left` and `hand_right` hanging on the arms, which
hold the weapons' models (`c.weapons.NAME.model`); each joint is stated in
the file (from the pivot): the neck at the body's top middle, a shoulder a
voxel below its arm's top in the arm's middle, a hip at its leg's top
middle, a hand in the fist's middle, pitched -90 so what it holds points
forward while the arm hangs. The model's box is laid symmetric about the
body's middle, so the figure stands on its pivot.

The weapons are models of their own in `weapons/`, each standing on its
grip: the pivot (the middle of its bottom) is where the hand holds it, its
length up +z.

One colour a material (the engine lights and shades); the game draws no
outline, so the forms read by colour and light alone.

    python3 tools/gen_warriorsofvox_figures.py [GAME]

Writes over GAME/{hero,hero2,hero3,hero4,goblin,slinger,warden,ghoul,imp,
ember_lord}.vvx and
GAME/weapons/*.vvx, GAME games/warriorsofvox unless given (it makes them anew:
they are placeholders; once the owner has shaped one in the editor, run it
no more over that file)."""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import vvx  # noqa: E402
from figures import RigPart as Part, rig_hand as hand, save_rig  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
GAME = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "games" / "warriorsofvox"

MATERIALS = {}


def metal(rgb, shine=0.8, rough=0.3):
    MATERIALS[rgb] = {"_type": "_metal", "_metal": str(shine), "_rough": str(rough)}
    return rgb


def glow(rgb, strength=1.0):
    MATERIALS[rgb] = {"_type": "_emit", "_emit": str(strength)}
    return rgb


# ---------------------------------------------------------------- colours

SKIN = (236, 186, 146)
SKIN_DARK = (176, 122, 88)        # a second skin, the monk's (another person, not a shade)
EYE = (34, 28, 40)
EYE_WHITE = (244, 240, 232)
MOUTH = (150, 70, 66)
BLUSH = (238, 146, 132)
HAIR_BROWN = (104, 66, 38)
HAIR_RED = (176, 84, 40)
BEARD = (206, 200, 190)
BOOT = (74, 48, 32)
TROUSERS = (62, 60, 76)
BELT = (66, 44, 30)
LEATHER = (138, 96, 58)
ROPE = (222, 204, 160)
BUCKLE = metal((226, 196, 90))
STEEL = metal((200, 206, 216), 1.0, 0.3)
HOOD = (64, 84, 58)
TUNICS = {"hero": (176, 54, 46), "hero2": (50, 96, 184), "hero3": (58, 142, 72), "hero4": (214, 164, 44)}

GOBLIN_SKIN = (98, 158, 62)
GOBLIN_EAR = (98, 158, 62)
GOBLIN_EYE = (236, 210, 64)
GOBLIN_CLOTH = (112, 74, 42)
GOBLIN_PANTS = (78, 66, 52)
FANG = (236, 230, 206)
BROW = (44, 58, 30)
CLUB = (86, 56, 32)
CLUB_HEAD = (120, 84, 50)
SPIKE = metal((170, 174, 180), 0.9, 0.4)
SLINGER_SKIN = (150, 156, 70)
SLINGER_HOOD = (112, 52, 108)
STRAP = (128, 96, 62)
PEBBLE = (128, 126, 122)

IRON = metal((78, 82, 94), 1.0, 0.5)
IRON_TRIM = metal((150, 132, 96), 0.9, 0.4)
HORN = (226, 214, 184)
SLIT = glow((255, 110, 30), 1.0)
TABARD = (110, 30, 36)
MAIL = metal((120, 124, 132), 0.8, 0.6)
HAFT = (80, 52, 30)
GHOUL_SKIN = (150, 164, 160)
GHOUL_RAG = (70, 62, 74)
GHOUL_EYE = glow((190, 236, 220), 1.0)
GHOUL_CLAW = (226, 220, 196)
IMP_SKIN = (176, 62, 38)
IMP_HORN = (52, 40, 40)
IMP_EYE = glow((255, 214, 90), 1.0)
IMP_LOIN = (58, 44, 40)
EMBER = glow((255, 120, 32), 1.0)
EMBER_HOT = glow((255, 206, 96), 1.0)
OBSIDIAN = (46, 40, 48)
BASALT = (84, 70, 70)
STAFF = (70, 46, 32)


# ------------------------------------------------------------------ heroes
# The figure 16 across (arms x 0..3 and 12..15, body x 4..11), the body 4
# deep (y 2..5), the head 8 (y 0..7), the middle (8, 4). Legs z 0..11,
# body and arms z 12..23, head z 24..31.

def hero_rig():
    body = Part("body")
    head = Part("head", "body", (8, 4, 24))
    arm_l = Part("arm_left", "body", (2, 4, 23))
    arm_r = Part("arm_right", "body", (14, 4, 23))
    leg_l = Part("leg_left", "body", (6, 4, 12))
    leg_r = Part("leg_right", "body", (10, 4, 12))
    hand_l = hand("hand_left", "arm_left", (2, 4, 14))
    hand_r = hand("hand_right", "arm_right", (14, 4, 14))
    return body, head, arm_l, arm_r, leg_l, leg_r, hand_l, hand_r


def hero_body(body, tunic, belt=BELT, buckle=BUCKLE, neck=SKIN):
    body.box((4, 2, 12), (11, 5, 23), tunic)
    body.paint((4, 2, 13), (11, 5, 14), belt)                 # the belt, two high
    body.paint((7, 5, 13), (8, 5, 14), buckle)                # its buckle in front
    body.paint((7, 5, 22), (8, 5, 23), neck)                  # the collar's opening
    body.paint((6, 5, 23), (9, 5, 23), neck)


def hero_arm(arm, x0, tunic, skin=SKIN, cuff=LEATHER):
    arm.box((x0, 2, 12), (x0 + 3, 5, 23), tunic)
    arm.paint((x0, 2, 12), (x0 + 3, 5, 15), skin)             # the hand and wrist
    arm.paint((x0, 2, 16), (x0 + 3, 5, 17), cuff)             # a bracer
    return arm


def hero_leg(leg, x0, cloth=TROUSERS, boot=BOOT):
    leg.box((x0, 2, 0), (x0 + 3, 5, 11), cloth)
    leg.paint((x0, 2, 0), (x0 + 3, 5, 3), boot)               # boots up the shin
    leg.paint((x0, 2, 4), (x0 + 3, 5, 4), LEATHER)            # their cuff


def hero_face(head, skin=SKIN, eye_z=27):
    head.box((4, 0, 24), (11, 7, 31), skin)
    for x in (5, 6, 9, 10):                                   # two eyes, each two across
        head.paint((x, 7, eye_z), (x, 7, eye_z), EYE_WHITE if x in (5, 10) else EYE)
    head.paint((7, 7, 25), (8, 7, 25), MOUTH)


def squire(path):
    """Red: a squire, short brown hair with a fringe, a steel pauldron."""
    tunic = TUNICS["hero"]
    body, head, arm_l, arm_r, leg_l, leg_r, hand_l, hand_r = hero_rig()
    hero_body(body, tunic)
    hero_face(head)
    head.paint((4, 0, 29), (11, 7, 31), HAIR_BROWN)           # the crown
    head.paint((4, 0, 24), (11, 1, 31), HAIR_BROWN)           # the back of the head
    head.paint((4, 0, 26), (4, 7, 31), HAIR_BROWN)            # the sides to the ears
    head.paint((11, 0, 26), (11, 7, 31), HAIR_BROWN)
    head.paint((4, 4, 26), (4, 5, 27), SKIN)                  # the ears showing
    head.paint((11, 4, 26), (11, 5, 27), SKIN)
    head.paint((5, 7, 29), (10, 7, 29), SKIN)                 # the brow under the fringe
    head.paint((7, 7, 29), (8, 7, 29), HAIR_BROWN)            # the fringe's middle lock
    hero_arm(arm_l, 0, tunic)
    hero_arm(arm_r, 12, tunic)
    arm_l.paint((0, 2, 21), (3, 5, 23), STEEL)                # a pauldron on the shield side
    hero_leg(leg_l, 4)
    hero_leg(leg_r, 8)
    save_rig(path, MATERIALS, [body, head, arm_l, arm_r, leg_l, leg_r, hand_l, hand_r], (8, 4))


def ranger(path):
    """Blue: a ranger, a green hood open at the face, a cape over the shoulders."""
    tunic = TUNICS["hero2"]
    body, head, arm_l, arm_r, leg_l, leg_r, hand_l, hand_r = hero_rig()
    hero_body(body, tunic, belt=LEATHER)
    body.paint((4, 2, 21), (11, 5, 23), HOOD)                 # the hood's mantle
    body.paint((4, 2, 12), (11, 2, 23), HOOD)                 # the cape down the back
    body.paint((7, 5, 21), (8, 5, 21), BUCKLE)                # its clasp
    hero_face(head, eye_z=27)
    head.paint((4, 0, 24), (11, 7, 31), HOOD)
    head.paint((5, 7, 24), (10, 7, 29), SKIN)                 # the face in the hood's opening
    for x in (5, 6, 9, 10):
        head.paint((x, 7, 27), (x, 7, 27), EYE_WHITE if x in (5, 10) else EYE)
    head.paint((7, 7, 25), (8, 7, 25), MOUTH)
    head.paint((5, 7, 29), (10, 7, 29), HAIR_RED)             # a red fringe under the hood
    head.box((7, 0, 30), (8, 0, 30), HOOD)                    # the hood's peak at the back
    head.box((7, -1, 29), (8, -1, 30), HOOD)
    hero_arm(arm_l, 0, tunic, cuff=HOOD)
    hero_arm(arm_r, 12, tunic, cuff=HOOD)
    arm_l.paint((0, 2, 22), (3, 5, 23), HOOD)                 # the mantle over the shoulders
    arm_r.paint((12, 2, 22), (15, 5, 23), HOOD)
    hero_leg(leg_l, 4, boot=LEATHER)
    hero_leg(leg_r, 8, boot=LEATHER)
    leg_l.paint((4, 2, 4), (7, 5, 4), BOOT)
    leg_r.paint((8, 2, 4), (11, 5, 4), BOOT)
    save_rig(path, MATERIALS, [body, head, arm_l, arm_r, leg_l, leg_r, hand_l, hand_r], (8, 4))


def monk(path):
    """Green: a bald monk, a white beard, a rope belt, sandals."""
    tunic = TUNICS["hero3"]
    skin = SKIN_DARK
    body, head, arm_l, arm_r, leg_l, leg_r, hand_l, hand_r = hero_rig()
    hero_body(body, tunic, belt=ROPE, buckle=ROPE, neck=skin)
    body.paint((6, 5, 12), (6, 5, 12), ROPE)                  # the rope's ends hanging
    body.paint((9, 5, 12), (9, 5, 12), ROPE)
    body.paint((4, 5, 22), (11, 5, 23), BEARD)                # the beard falls on the chest
    body.paint((5, 5, 21), (10, 5, 21), BEARD)
    body.paint((6, 5, 20), (9, 5, 20), BEARD)
    hero_face(head, skin=skin, eye_z=28)
    head.paint((4, 0, 26), (4, 5, 28), BEARD)                 # a white fringe of hair round the back
    head.paint((11, 0, 26), (11, 5, 28), BEARD)
    head.paint((4, 0, 26), (11, 0, 28), BEARD)
    head.paint((5, 7, 29), (6, 7, 29), BEARD)                 # bushy brows
    head.paint((9, 7, 29), (10, 7, 29), BEARD)
    head.paint((4, 4, 26), (11, 7, 26), BEARD)                # the beard from ear to ear
    head.paint((4, 7, 24), (11, 7, 25), BEARD)
    head.paint((5, 6, 24), (10, 6, 25), BEARD)
    head.paint((7, 7, 25), (8, 7, 25), MOUTH)
    head.paint((7, 7, 26), (8, 7, 26), skin)                  # the nose's place over the mouth
    hero_arm(arm_l, 0, tunic, skin=skin, cuff=tunic)
    hero_arm(arm_r, 12, tunic, skin=skin, cuff=tunic)
    hero_leg(leg_l, 4, cloth=tunic, boot=skin)                # the robe to the shins, bare feet
    hero_leg(leg_r, 8, cloth=tunic, boot=skin)
    leg_l.paint((4, 2, 0), (7, 5, 0), LEATHER)                # sandals' soles and straps
    leg_r.paint((8, 2, 0), (11, 5, 0), LEATHER)
    leg_l.paint((4, 5, 2), (7, 5, 2), LEATHER)
    leg_r.paint((8, 5, 2), (11, 5, 2), LEATHER)
    leg_l.paint((4, 2, 4), (7, 5, 4), tunic)
    leg_r.paint((8, 2, 4), (11, 5, 4), tunic)
    save_rig(path, MATERIALS, [body, head, arm_l, arm_r, leg_l, leg_r, hand_l, hand_r], (8, 4))


def braid_girl(path):
    """Gold: a girl with red hair in a braid down her back, a blue band."""
    tunic = TUNICS["hero4"]
    band = (60, 110, 190)
    body, head, arm_l, arm_r, leg_l, leg_r, hand_l, hand_r = hero_rig()
    hero_body(body, tunic, belt=BELT)
    hero_face(head, eye_z=27)
    head.paint((4, 0, 29), (11, 7, 31), HAIR_RED)
    head.paint((4, 0, 24), (11, 1, 31), HAIR_RED)
    head.paint((4, 0, 24), (4, 7, 31), HAIR_RED)              # long at the sides, past the ears
    head.paint((11, 0, 24), (11, 7, 31), HAIR_RED)
    head.paint((5, 7, 29), (10, 7, 29), SKIN)
    head.paint((5, 7, 30), (6, 7, 30), SKIN)                  # a parting to the side
    head.paint((4, 0, 30), (11, 7, 30), HAIR_RED)
    head.paint((4, 1, 30), (11, 6, 30), band)                 # a band round the head
    head.paint((4, 0, 30), (11, 0, 30), band)
    head.paint((5, 7, 30), (10, 7, 30), band)
    head.paint((4, 7, 26), (4, 7, 26), BLUSH)                 # blush under the eyes
    head.paint((11, 7, 26), (11, 7, 26), BLUSH)
    head.paint((7, 7, 25), (8, 7, 25), MOUTH)
    head.box((7, -1, 18), (8, -1, 28), HAIR_RED)              # the braid down the back
    head.box((7, -1, 19), (8, -1, 19), band)                  # tied at its end
    head.box((7, -1, 18), (8, -1, 18), HAIR_RED)
    hero_arm(arm_l, 0, tunic)
    hero_arm(arm_r, 12, tunic)
    hero_leg(leg_l, 4)
    hero_leg(leg_r, 8)
    save_rig(path, MATERIALS, [body, head, arm_l, arm_r, leg_l, leg_r, hand_l, hand_r], (8, 4))


# ----------------------------------------------------------------- goblins
# 22 tall: legs z 0..6, body z 7..13, head z 14..21 (8 by 8 by 8, big on a
# small body), ears out to the sides. Across: arms x 0..2 and 9..11, body
# x 3..8, head x 2..9, the middle (6, 4).

def goblin_rig():
    body = Part("body")
    head = Part("head", "body", (6, 4, 14))
    arm_l = Part("arm_left", "body", (1.5, 4, 13))
    arm_r = Part("arm_right", "body", (10.5, 4, 13))
    leg_l = Part("leg_left", "body", (4.5, 4, 7))
    leg_r = Part("leg_right", "body", (7.5, 4, 7))
    hand_l = hand("hand_left", "arm_left", (1.5, 4.5, 7))
    hand_r = hand("hand_right", "arm_right", (10.5, 4.5, 7))
    return body, head, arm_l, arm_r, leg_l, leg_r, hand_l, hand_r


def goblin_figure(path, skin, hood=None):
    body, head, arm_l, arm_r, leg_l, leg_r, hand_l, hand_r = goblin_rig()
    body.box((3, 2, 7), (8, 5, 13), GOBLIN_CLOTH)
    body.paint((3, 2, 8), (8, 5, 8), BELT)
    body.paint((5, 5, 8), (6, 5, 8), BUCKLE)
    body.paint((5, 5, 12), (6, 5, 13), skin)                  # the neck's opening
    body.box((3, 5, 9), (3, 5, 13), STRAP)                    # a strap across the chest
    body.paint((4, 5, 11), (4, 5, 12), STRAP)
    body.paint((5, 5, 10), (5, 5, 10), STRAP)
    # The head: big, a long nose, fangs, ears out and up.
    head.box((2, 0, 14), (9, 7, 21), skin)
    head.paint((3, 7, 18), (3, 7, 18), GOBLIN_EYE)            # eyes, yellow with a pupil
    head.paint((4, 7, 18), (4, 7, 18), EYE)
    head.paint((7, 7, 18), (7, 7, 18), EYE)
    head.paint((8, 7, 18), (8, 7, 18), GOBLIN_EYE)
    head.paint((3, 7, 19), (4, 7, 19), BROW)                  # a frown
    head.paint((7, 7, 19), (8, 7, 19), BROW)
    head.box((5, 8, 16), (6, 8, 17), skin)                    # the nose stands out
    head.box((5, 9, 16), (6, 9, 16), skin)
    head.paint((3, 7, 15), (8, 7, 15), EYE)                   # a wide mouth
    head.paint((4, 7, 15), (4, 7, 15), FANG)
    head.paint((7, 7, 15), (7, 7, 15), FANG)
    for x0, step in ((1, -1), (10, 1)):                       # the ears
        head.box((x0, 3, 17), (x0, 4, 19), skin)
        head.box((x0 + step, 3, 19), (x0 + step, 4, 20), skin)
    if hood:
        head.paint((2, 0, 20), (9, 7, 21), hood)              # the hood over the crown
        head.paint((2, 0, 14), (9, 1, 21), hood)              # and the back
        head.paint((2, 0, 14), (2, 5, 21), hood)              # its sides to the cheeks
        head.paint((9, 0, 14), (9, 5, 21), hood)
        head.paint((2, 6, 20), (9, 7, 20), hood)              # its rim over the brow
        head.paint((2, 3, 17), (2, 4, 19), skin)              # the ears through slits
        head.paint((9, 3, 17), (9, 4, 19), skin)
        head.box((5, -1, 18), (6, -1, 21), hood)              # its point hanging behind
        head.box((5, -2, 17), (6, -2, 18), hood)
        body.paint((3, 2, 12), (8, 5, 13), hood)              # the hood's cowl on the shoulders
        body.paint((5, 5, 12), (6, 5, 13), hood)
    else:
        head.paint((2, 0, 21), (9, 6, 21), BROW)              # a dark scalp, bristly, to the brow
        head.paint((2, 0, 18), (9, 0, 21), BROW)              # down the back of the head
    for arm, x0 in ((arm_l, 0), (arm_r, 9)):
        arm.box((x0, 3, 6), (x0 + 2, 5, 13), skin)           # thin long arms, bare
        arm.paint((x0, 3, 11), (x0 + 2, 5, 13), GOBLIN_CLOTH if not hood else hood)
        arm.paint((x0, 3, 8), (x0 + 2, 5, 8), LEATHER)        # a wrist wrap
    for leg, x0 in ((leg_l, 3), (leg_r, 6)):
        leg.box((x0, 2, 0), (x0 + 2, 5, 6), GOBLIN_PANTS)
        leg.paint((x0, 2, 0), (x0 + 2, 5, 1), skin)           # bare feet
        leg.box((x0, 6, 0), (x0 + 2, 6, 0), skin)             # their toes forward
    return body, head, arm_l, arm_r, leg_l, leg_r, hand_l, hand_r


def goblin(path):
    save_rig(path, MATERIALS, list(goblin_figure(path, GOBLIN_SKIN)), (6, 4))


def slinger(path):
    save_rig(path, MATERIALS, list(goblin_figure(path, SLINGER_SKIN, hood=SLINGER_HOOD)), (6, 4))


# ------------------------------------------------------------------ warden
# 44 tall without the horns: legs z 0..15, body z 16..33, head z 34..43.
# Across: arms x 0..5 and 20..25, body x 6..19, head x 8..17, the middle
# (13, 5); the body 8 deep (y 1..8), the limbs 6 (y 2..7), the head 10.

def warden(path):
    body = Part("body")
    head = Part("head", "body", (13, 5, 34))
    arm_l = Part("arm_left", "body", (3, 5, 32))
    arm_r = Part("arm_right", "body", (23, 5, 32))
    leg_l = Part("leg_left", "body", (9.5, 5, 16))
    leg_r = Part("leg_right", "body", (16.5, 5, 16))
    hand_l = hand("hand_left", "arm_left", (3, 5, 18))
    hand_r = hand("hand_right", "arm_right", (23, 5, 18))
    # The body: a breastplate over mail, a red tabard down the front.
    body.box((6, 1, 16), (19, 8, 33), IRON)
    body.paint((6, 1, 16), (19, 8, 19), MAIL)                 # mail below the plate
    body.paint((6, 1, 20), (19, 8, 21), BELT)
    body.paint((12, 8, 20), (13, 8, 21), IRON_TRIM)
    body.paint((10, 8, 16), (15, 8, 19), TABARD)              # the tabard hanging below the belt
    body.paint((10, 8, 22), (15, 8, 31), TABARD)              # and over the plate
    body.paint((12, 8, 26), (13, 8, 28), IRON_TRIM)           # a sign on it
    body.paint((11, 8, 27), (14, 8, 27), IRON_TRIM)
    body.paint((6, 1, 33), (19, 8, 33), IRON_TRIM)            # the plate's rim at the neck
    body.paint((8, 2, 33), (17, 7, 33), IRON)
    # The head: a helmet, a glowing slit, horns.
    head.box((8, 0, 34), (17, 9, 43), IRON)
    head.paint((8, 0, 43), (17, 9, 43), IRON_TRIM)            # a band at the crown
    head.paint((9, 1, 43), (16, 8, 43), IRON)
    head.paint((8, 9, 34), (17, 9, 34), IRON_TRIM)            # the rim at the chin
    head.paint((10, 9, 38), (15, 9, 38), SLIT)                # the visor's slit
    head.paint((12, 9, 35), (13, 9, 37), IRON_TRIM)           # a nose guard below it
    head.paint((10, 9, 40), (10, 9, 41), IRON_TRIM)           # rivets
    head.paint((15, 9, 40), (15, 9, 41), IRON_TRIM)
    for x0, step in ((7, -1), (18, 1)):                       # the horns, out then up
        head.box((x0, 4, 39), (x0, 6, 41), HORN)
        head.box((x0 + step, 4, 40), (x0 + step, 6, 43), HORN)
        head.box((x0 + 2 * step, 4, 42), (x0 + 2 * step, 5, 46), HORN)
        head.box((x0 + 2 * step, 5, 47), (x0 + 2 * step, 5, 48), HORN)
    # The arms: plate with great pauldrons, gauntlets.
    for arm, x0 in ((arm_l, 0), (arm_r, 20)):
        arm.box((x0, 2, 16), (x0 + 5, 7, 33), MAIL)
        arm.paint((x0, 2, 16), (x0 + 5, 7, 21), IRON)         # the gauntlet
        arm.paint((x0, 2, 22), (x0 + 5, 7, 22), IRON_TRIM)    # its cuff
        arm.box((x0 - 1, 1, 29), (x0 + 6, 8, 34), IRON)       # the pauldron
        arm.paint((x0 - 1, 1, 29), (x0 + 6, 8, 29), IRON_TRIM)
    arm_l.cut((5, 1, 29), (6, 8, 34))                         # the pauldrons stop at the body
    arm_r.cut((19, 1, 29), (20, 8, 34))
    arm_l.box((5, 2, 31), (5, 7, 33), MAIL)
    arm_r.box((20, 2, 31), (20, 7, 33), MAIL)
    # The legs: greaves over mail, iron boots.
    for leg, x0 in ((leg_l, 7), (leg_r, 14)):
        leg.box((x0, 2, 0), (x0 + 5, 7, 15), MAIL)
        leg.paint((x0, 2, 0), (x0 + 5, 7, 3), IRON)
        leg.box((x0, 8, 0), (x0 + 5, 8, 1), IRON)             # the boots' toes
        leg.paint((x0, 7, 4), (x0 + 5, 7, 10), IRON)          # greaves in front
        leg.paint((x0, 7, 8), (x0 + 5, 7, 8), IRON_TRIM)      # the knee
    save_rig(path, MATERIALS, [body, head, arm_l, arm_r, leg_l, leg_r, hand_l, hand_r], (13, 5))


# ------------------------------------------------------------------ ghoul
# The crypt's dead: 30 tall, gaunt and long-armed, in rags, eyes that
# glow pale. The hero's rig made thinner: legs z 0..10, body z 11..21,
# head z 22..29, arms 3 thick hanging to the knees.

def ghoul(path):
    body = Part("body")
    head = Part("head", "body", (8, 4, 22))
    arm_l = Part("arm_left", "body", (2.5, 4, 20))
    arm_r = Part("arm_right", "body", (13.5, 4, 20))
    leg_l = Part("leg_left", "body", (6, 4, 11))
    leg_r = Part("leg_right", "body", (10, 4, 11))
    hand_l = hand("hand_left", "arm_left", (2.5, 4.5, 8))
    hand_r = hand("hand_right", "arm_right", (13.5, 4.5, 8))
    body.box((5, 2, 11), (10, 5, 21), GHOUL_SKIN)             # a narrow chest
    body.paint((5, 2, 11), (10, 5, 15), GHOUL_RAG)            # rags round the hips
    body.box((5, 6, 11), (6, 6, 13), GHOUL_RAG)               # their torn ends hanging
    body.box((9, 6, 11), (9, 6, 12), GHOUL_RAG)
    body.box((7, 1, 11), (8, 1, 12), GHOUL_RAG)
    for z in (17, 19):                                         # ribs standing out
        body.box((6, 6, z), (9, 6, z), GHOUL_SKIN)
    head.box((5, 1, 22), (10, 7, 29), GHOUL_SKIN)             # a long skull
    head.paint((6, 7, 26), (6, 7, 26), GHOUL_EYE)
    head.paint((9, 7, 26), (9, 7, 26), GHOUL_EYE)
    head.paint((6, 7, 23), (9, 7, 23), EYE)                   # a gaping mouth
    head.paint((7, 7, 23), (7, 7, 23), GHOUL_CLAW)
    head.box((7, 8, 24), (8, 8, 25), GHOUL_SKIN)              # the nose's ridge
    head.paint((5, 1, 28), (10, 5, 29), GHOUL_RAG)            # a cowl's rag on the crown
    for arm, x0 in ((arm_l, 1), (arm_r, 12)):
        arm.box((x0, 3, 8), (x0 + 2, 5, 21), GHOUL_SKIN)
        arm.paint((x0, 3, 18), (x0 + 2, 5, 21), GHOUL_RAG)
        arm.box((x0, 6, 8), (x0, 6, 9), GHOUL_CLAW)           # claws forward
        arm.box((x0 + 2, 6, 8), (x0 + 2, 6, 9), GHOUL_CLAW)
    for leg, x0 in ((leg_l, 5), (leg_r, 9)):
        leg.box((x0, 3, 0), (x0 + 1, 4, 10), GHOUL_SKIN)
        leg.paint((x0, 3, 7), (x0 + 1, 4, 10), GHOUL_RAG)
        leg.box((x0, 5, 0), (x0 + 1, 5, 0), GHOUL_SKIN)       # toes
    save_rig(path, MATERIALS, [body, head, arm_l, arm_r, leg_l, leg_r, hand_l, hand_r], (8, 4))


# --------------------------------------------------------------------- imp
# The ruin's cinder imp: the goblins' size (22), red, horned, its eyes
# and the cracks on its back glowing.

def imp(path):
    body, head, arm_l, arm_r, leg_l, leg_r, hand_l, hand_r = goblin_rig()
    body.box((3, 2, 7), (8, 5, 13), IMP_SKIN)
    body.paint((3, 2, 7), (8, 5, 8), IMP_LOIN)
    body.paint((4, 2, 10), (4, 2, 12), EMBER)                 # glowing cracks down the back
    body.paint((7, 2, 9), (7, 2, 11), EMBER)
    body.box((5, 0, 7), (6, 1, 7), IMP_SKIN)                  # a tail
    body.box((5, -1, 6), (6, -1, 6), IMP_SKIN)
    body.box((5, -2, 6), (6, -2, 7), EMBER)
    head.box((3, 1, 14), (8, 7, 20), IMP_SKIN)
    head.paint((4, 7, 17), (4, 7, 17), IMP_EYE)
    head.paint((7, 7, 17), (7, 7, 17), IMP_EYE)
    head.paint((4, 7, 18), (7, 7, 18), IMP_HORN)              # a dark brow
    head.paint((4, 7, 15), (7, 7, 15), EYE)                   # a grin
    head.paint((5, 7, 15), (5, 7, 15), FANG)
    head.paint((6, 7, 15), (6, 7, 15), FANG)
    for x0, step in ((3, -1), (8, 1)):                        # horns, out then up
        head.box((x0 + step, 3, 19), (x0 + step, 4, 20), IMP_HORN)
        head.box((x0 + 2 * step, 3, 20), (x0 + 2 * step, 4, 22), IMP_HORN)
        head.box((x0 + 2 * step, 3, 23), (x0 + 2 * step, 3, 23), IMP_HORN)
    for arm, x0 in ((arm_l, 0), (arm_r, 9)):
        arm.box((x0, 3, 6), (x0 + 2, 5, 13), IMP_SKIN)
        arm.paint((x0, 3, 6), (x0 + 2, 5, 7), IMP_HORN)       # black claws
    for leg, x0 in ((leg_l, 3), (leg_r, 6)):
        leg.box((x0, 2, 0), (x0 + 2, 5, 6), IMP_SKIN)
        leg.paint((x0, 2, 0), (x0 + 2, 5, 0), IMP_HORN)       # hooves
    save_rig(path, MATERIALS, [body, head, arm_l, arm_r, leg_l, leg_r, hand_l, hand_r], (6, 4))


# -------------------------------------------------------------- ember lord
# The ruin's lord: the warden's frame (44 tall), basalt and obsidian
# plates with lava glowing in the seams, a crown of glowing spikes.

def ember_lord(path):
    body = Part("body")
    head = Part("head", "body", (13, 5, 34))
    arm_l = Part("arm_left", "body", (3, 5, 32))
    arm_r = Part("arm_right", "body", (23, 5, 32))
    leg_l = Part("leg_left", "body", (9.5, 5, 16))
    leg_r = Part("leg_right", "body", (16.5, 5, 16))
    hand_l = hand("hand_left", "arm_left", (3, 5, 18))
    hand_r = hand("hand_right", "arm_right", (23, 5, 18))
    body.box((6, 1, 16), (19, 8, 33), OBSIDIAN)
    for (x0, z0, x1, z1) in ((7, 22, 11, 28), (14, 24, 18, 31), (8, 30, 12, 33), (13, 17, 17, 21)):
        body.paint((x0, 8, z0), (x1, 8, z1), BASALT)          # plates of basalt over it
        body.paint((x0, 1, z0), (x1, 1, z1), BASALT)
    for x, z0, z1 in ((12, 18, 26), (13, 26, 31), (9, 18, 21), (16, 27, 29)):
        body.paint((x, 8, z0), (x, 8, z1), EMBER)              # the seams glowing between them
    body.paint((12, 1, 20), (12, 1, 30), EMBER)
    body.paint((10, 8, 24), (15, 8, 24), EMBER_HOT)           # the heart's line
    head.box((9, 1, 34), (16, 8, 42), OBSIDIAN)
    head.paint((10, 8, 38), (11, 8, 38), EMBER_HOT)           # eyes of fire
    head.paint((14, 8, 38), (15, 8, 38), EMBER_HOT)
    head.paint((11, 8, 35), (14, 8, 35), EMBER)               # a mouth of embers
    head.paint((9, 1, 41), (16, 8, 42), BASALT)
    for x, h in ((9, 3), (11, 5), (13, 6), (15, 4), (16, 2)):  # the crown's spikes, uneven
        head.box((x, 4, 43), (x, 5, 42 + h), EMBER)
        head.box((x, 4, 42 + h), (x, 5, 42 + h), EMBER_HOT)
    for arm, x0 in ((arm_l, 0), (arm_r, 20)):
        arm.box((x0, 2, 16), (x0 + 5, 7, 33), OBSIDIAN)
        arm.paint((x0, 2, 16), (x0 + 5, 7, 20), BASALT)       # great fists
        arm.paint((x0 + 2, 7, 22), (x0 + 3, 7, 30), EMBER)    # a seam down each arm
        arm.box((x0 - 1, 1, 29), (x0 + 6, 8, 34), BASALT)     # shoulders of rock
        arm.paint((x0 + 1, 4, 34), (x0 + 4, 5, 34), EMBER)     # a crack across the shoulder
    arm_l.cut((5, 1, 29), (6, 8, 34))
    arm_r.cut((19, 1, 29), (20, 8, 34))
    for leg, x0 in ((leg_l, 7), (leg_r, 14)):
        leg.box((x0, 2, 0), (x0 + 5, 7, 15), OBSIDIAN)
        leg.paint((x0, 2, 0), (x0 + 5, 7, 4), BASALT)
        leg.box((x0, 8, 0), (x0 + 5, 8, 2), BASALT)
        leg.paint((x0 + 2, 7, 6), (x0 + 3, 7, 12), EMBER)
    save_rig(path, MATERIALS, [body, head, arm_l, arm_r, leg_l, leg_r, hand_l, hand_r], (13, 5))


# ----------------------------------------------------------------- weapons
# Each stands on its grip: (x, y) from the pivot cell, z up; the hand holds
# the middle of its bottom, so the grip's two voxels lie in the fist and
# what it is reaches out forward.

def held(path, cells):
    """A weapon's voxels by (x, y, z) from its pivot cell, into `path`: a
    model of one frame, its box symmetric about the pivot."""
    rx = max(abs(x) for x, _, _ in cells)
    ry = max(abs(y) for _, y, _ in cells)
    size = (2 * rx + 1, 2 * ry + 1, max(z for _, _, z in cells) + 1)
    frame = {(x + rx, y + ry, z): vvx._material(c, MATERIALS.get(c)) for (x, y, z), c in cells.items()}
    vvx._write(path, size, [(None, frame)])
    print(f"{path.parent.name}/{path.name}: size {list(size)}")


def box(cells, lo, hi, c):
    for x in range(lo[0], hi[0] + 1):
        for y in range(lo[1], hi[1] + 1):
            for z in range(lo[2], hi[2] + 1):
                cells[(x, y, z)] = c


def weapons(folder):
    folder.mkdir(exist_ok=True)
    axe = {}
    box(axe, (0, 0, 0), (0, 0, 13), HAFT)                     # the haft
    box(axe, (0, 0, 0), (0, 0, 0), LEATHER)                   # its butt wrapped
    box(axe, (0, 1, 9), (0, 2, 13), STEEL)                    # the head, its edge widening
    box(axe, (0, 3, 8), (0, 3, 14), STEEL)
    box(axe, (0, 4, 7), (0, 4, 15), STEEL)
    box(axe, (0, -1, 11), (0, -1, 12), STEEL)                 # the poll behind
    held(folder / "axe.vvx", axe)
    club = {}
    box(club, (0, 0, 0), (0, 0, 5), CLUB)                     # the haft
    box(club, (-1, -1, 6), (1, 1, 9), CLUB_HEAD)              # the knob
    box(club, (0, 0, 10), (0, 0, 10), SPIKE)                  # nails through it
    box(club, (-2, 0, 8), (-2, 0, 8), SPIKE)
    box(club, (2, 0, 7), (2, 0, 7), SPIKE)
    box(club, (0, 2, 8), (0, 2, 8), SPIKE)
    held(folder / "club.vvx", club)
    sling = {}
    box(sling, (0, 0, 0), (0, 4, 0), STRAP)                   # the strap hanging from the fist
    box(sling, (-1, 5, 0), (1, 6, 1), LEATHER)                # its pouch
    box(sling, (0, 5, 1), (0, 6, 1), PEBBLE)                  # a stone in it
    held(folder / "sling.vvx", sling)
    hammer = {}
    box(hammer, (-1, -1, 0), (1, 1, 15), HAFT)                # the haft, three thick
    box(hammer, (-1, -1, 2), (1, 1, 3), LEATHER)              # the grip's wrap
    box(hammer, (-3, -4, 16), (3, 4, 21), IRON)               # the head, long fore and aft
    box(hammer, (-3, -4, 16), (3, -4, 21), IRON_TRIM)         # its striking faces
    box(hammer, (-3, 4, 16), (3, 4, 21), IRON_TRIM)
    held(folder / "hammer.vvx", hammer)
    staff = {}
    box(staff, (0, 0, 0), (0, 0, 14), STAFF)                  # a crooked staff
    box(staff, (0, 1, 14), (0, 1, 15), STAFF)
    box(staff, (-1, 0, 16), (1, 2, 18), BASALT)               # a lump of rock at its head
    box(staff, (0, 1, 17), (0, 1, 17), EMBER_HOT)             # an ember in it
    box(staff, (0, 1, 19), (0, 1, 19), EMBER)
    held(folder / "cinder_staff.vvx", staff)
    blade = {}
    box(blade, (0, 0, 0), (0, 0, 3), OBSIDIAN)                # the grip
    box(blade, (0, -3, 4), (0, 3, 5), BASALT)                 # a guard of rock
    box(blade, (0, -2, 6), (0, 2, 24), OBSIDIAN)              # a broad black blade
    box(blade, (0, 0, 6), (0, 0, 23), EMBER)                  # glowing down its middle
    box(blade, (0, -1, 25), (0, 1, 25), OBSIDIAN)
    box(blade, (0, 0, 26), (0, 0, 26), EMBER_HOT)
    held(folder / "magma_blade.vvx", blade)


def main():
    squire(GAME / "hero.vvx")
    ranger(GAME / "hero2.vvx")
    monk(GAME / "hero3.vvx")
    braid_girl(GAME / "hero4.vvx")
    goblin(GAME / "goblin.vvx")
    slinger(GAME / "slinger.vvx")
    warden(GAME / "warden.vvx")
    ghoul(GAME / "ghoul.vvx")
    imp(GAME / "imp.vvx")
    ember_lord(GAME / "ember_lord.vvx")
    weapons(GAME / "weapons")


if __name__ == "__main__":
    main()
