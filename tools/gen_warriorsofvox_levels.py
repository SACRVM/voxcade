#!/usr/bin/env python3
"""Warriors of Vox's camp and its two missions as levels of blocks 16 each way
(games/warriorsofvox/levels/, games/warriorsofvox/rooms/; docs/tiles.md):

- levels/camp.toml, the heroes' camp in a hollow of rock at night: the
  merchant on his stone platform, the fire, two gates in the cliff, one to
  each mission;
- levels/crypt.toml and levels/ruin.toml, pool levels laid anew from the
  run's seed at every visit, from the rooms in rooms/crypt/ (the crypt
  under the hill, the warden in its vault) and rooms/ruin/ (a ruin over
  lava, the ember lord in his forge).

A room is drawn below as a plan seen from above, its far (north) row
first, one sign a cell:

    #  a wall two blocks high (its foot and its crown by themselves)
    w  a broken wall, one block
    R  rock two blocks high, r one block
    .  the room's floor        ~  lava        D  a doorway
    P  a pillar two high       p  a pillar's stump
    and things standing on the floor's cell:
    S  the heroes' start (a waystone beside it)
    L  the place before the lord's lair
    g  goblin   s  slinger   h  ghoul   i  cinder imp
    W  the warden   E  the ember lord   G  the waygate home
    c  a chest  b  a brazier  o  a coffin  x  rubble

Every doorway is three cells wide and two high, so any two rooms join;
the pool closes the ones it does not join with a wall. Lamps: wall
torches on the walls by chance, braziers where the plan says, under
about a dozen a room. Seeded: the same files every run. A first result:
the owner reshapes the rooms in the level editor; run this no more over
a room once it is reshaped.

    python3 tools/gen_warriorsofvox_levels.py [GAME]"""

import random
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GAME = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "games" / "warriorsofvox"
N = 16
SIGNS = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"

# Every room of a mission names the same blocks in the same order.
BLOCKS = [("floor", "solid"), ("moss", "solid"), ("wall", "solid"), ("rock", "solid"), ("pillar", "solid"),
          ("lava", "hazard"), ("grass", "solid"), ("path", "solid"), ("path_edge", "solid"), ("stairs", "solid")]

# A flame's sparks: a few a second, glowing, rising and gone (a piece's
# `particles`, sent by the engine as long as the piece stands).
SPARKS = 'colors = ["#ffd070", "#ff9a3a", "#ff6a24"], gravity = -0.03, glow = 1'
TORCH = ('light = { at = [0, -1, 10], radius = 72, color = "#ffa452", falloff = 2, fog = 0 }\n'
         'particles = { rate = 2, at = [0, -1, 11], speed = 3, rise = 9, life = 0.8, %s }' % SPARKS)
BRAZIER = ('light = { at = [0, 0, 13], radius = 90, color = "#ff8a3a", falloff = 2, fog = 0 }\n'
           'particles = { rate = 5, at = [0, 0, 13], speed = 5, rise = 14, spread = 2, life = 1.1, %s }' % SPARKS)
STONE_LIGHT = 'light = { at = [0, 1, 14], radius = 46, color = "#8fd4ff", falloff = 2, fog = 0 }'
GATE_LIGHT = 'light = { at = [0, 0, 30], radius = 60, color = "#ffb060", falloff = 2 }'


def num(v):
    return str(int(v)) if float(v).is_integer() else str(v)


class Level:
    """A level of blocks: cells by (x, y, z) a (block, orientation)."""

    def __init__(self, size):
        self.size = size
        self.cells = {}
        self.things = []           # text of [[thing]] tables
        self.places = []
        self.doorways = []

    def set(self, x, y, z, block, orientation=0, variant=0):
        """`variant` pins one of the block's frames (from 1; 0: by chance)."""
        self.cells[(x, y, z)] = (block, orientation) if not variant else (block, orientation, variant)

    def thing(self, **words):
        self.things.append(words)

    def text(self, head="", tags=None, scatter=(), light=None):
        sx, sy, sz = self.size
        pairs = []
        for z in range(sz):
            for y in reversed(range(sy)):
                for x in range(sx):
                    c = self.cells.get((x, y, z))
                    if c and c not in pairs:
                        pairs.append(c)
        sign, taken = {}, set()
        for c in pairs:
            name = c[0]
            s = next((ch for ch in (name[0], name[0].upper()) + tuple(SIGNS) if ch not in taken), None)
            taken.add(s)
            sign[c] = s
        out = 'format = "voxcade level 1"\nblock = 16            # a block is this many voxels each way\n'
        out += f"size = [{sx}, {sy}, {sz}]    # cells: across (x), deep (y, 0 in front), up (z)\n"
        out += 'view = "above"        # each layer the grid seen from above, the bottom layer first, its far row first\n'
        if tags is not None:
            out += "tags = [%s]\n" % ", ".join(f'"{t}"' for t in tags)
        out += head
        if light:
            out += "\n[light]\n" + light
        out += "\n[blocks]              # blocks/NAME.vvx, each what it is to the game\n"
        out += "".join(f'{n} = "{k}"\n' for n, k in BLOCKS)
        out += "\n[legend]              # a sign is a block as it lies: its name, or the name and an orientation (0 to 47)\n"
        for c in pairs:
            if len(c) == 3:
                out += f'{sign[c]} = {{ block = "{c[0]}", variant = {c[2]} }}\n'
                continue
            out += f'{sign[c]} = "{c[0]}"\n' if c[1] == 0 else f'{sign[c]} = {{ block = "{c[0]}", orientation = {c[1]} }}\n'
        out += '\n[cells]\nlayers = """\n'
        layers = []
        for z in range(sz):
            layers.append("\n".join("".join(sign.get(self.cells.get((x, y, z)), ".") for x in range(sx)) for y in reversed(range(sy))))
        out += "\n\n".join(layers) + '\n"""\n'
        for d in self.doorways:
            out += '\n[[doorway]]\nat = [%d, %d, %d]\nfacing = "%s"\nwidth = %d\nheight = %d\n' % (*d["at"], d["facing"], d["width"], d["height"])
        for t in self.things:
            out += "\n[[thing]]\n"
            for k in ("kind", "model", "at", "facing", "solid", "baked", "props", "light"):
                if k not in t:
                    continue
                v = t[k]
                if k == "at":
                    out += "at = [%s]\n" % ", ".join(num(a) for a in v)
                elif k == "light":
                    out += v + "\n"
                elif k == "props":
                    out += "props = { %s }\n" % ", ".join(f'{a} = "{b}"' for a, b in v.items())
                elif k in ("solid", "baked"):
                    out += f"{k} = true\n"
                else:
                    out += f'{k} = "{v}"\n'
        for p in self.places:
            out += '\n[[place]]\nname = "%s"\nat = [%d, %d, %d]\n' % (p["name"], *p["at"])
            if p.get("facing"):
                out += "facing = [%d, %d]\n" % tuple(p["facing"])
        for rule in scatter:
            out += "\n[[scatter]]           # models over the blocks: on their tops, sides or undersides\n" + rule
        return out


def middle(x, y, z=1):
    return [x * N + N // 2, y * N + N // 2, z * N]


# --------------------------------------------------------------- the rooms

FOES = {"g": "goblin", "s": "slinger", "h": "ghoul", "i": "imp", "W": "warden", "E": "ember_lord"}
WALLS = {"#": 2, "w": 1}
ROCKS = {"R": 2, "r": 1}


def room(plan, floor, seed, torches=6):
    """A room from its plan: the cells, the doorways on its edges, the
    things, torches on its walls by chance."""
    rows = [r for r in plan.strip("\n").split("\n")]
    d, w = len(rows), len(rows[0])
    assert all(len(r) == w for r in rows), f"rows of other widths: {[len(r) for r in rows]}"
    rng = random.Random(seed)
    lv = Level((w, d, 3))
    at = {}
    for i, row in enumerate(rows):
        y = d - 1 - i
        for x, ch in enumerate(row):
            at[(x, y)] = ch
            lv.set(x, y, 0, "lava" if ch == "~" else floor)
            if ch in WALLS:
                for z in range(1, 1 + WALLS[ch]):
                    lv.set(x, y, z, "wall")
            elif ch in ROCKS:
                for z in range(0, 1 + ROCKS[ch]):
                    lv.set(x, y, z, "rock")
            elif ch == "P":
                lv.set(x, y, 1, "pillar")
                lv.set(x, y, 2, "pillar")
            elif ch == "p":
                lv.set(x, y, 1, "pillar")
    # The doorways: the runs of D on each edge.
    edges = {"west": [(0, y) for y in range(d)], "east": [(w - 1, y) for y in range(d)],
             "south": [(x, 0) for x in range(w)], "north": [(x, d - 1) for x in range(w)]}
    for facing, cells in edges.items():
        run = [c for c in cells if at[c] == "D"]
        if run:
            assert len(run) == 3, f"a doorway is three cells: {facing} {run}"
            low = min(run)
            lv.doorways.append({"at": [low[0], low[1], 1], "facing": facing, "width": 3, "height": 2})
    # The things on the floor.
    gate_cells = []
    for (x, y), ch in sorted(at.items(), key=lambda kv: (-kv[0][1], kv[0][0])):
        if ch in FOES:
            lv.thing(kind=FOES[ch], at=middle(x, y))
        elif ch == "c":
            lv.thing(kind="chest", at=middle(x, y), facing="south")
        elif ch == "S":
            lv.places.append({"name": "start", "at": middle(x, y), "facing": (0, 1)})
            lv.thing(model="decor/waystone.vvx", at=[x * N + N // 2, y * N + N + 4, N], facing="south", light=STONE_LIGHT)
        elif ch == "L":
            lv.places.append({"name": "lair", "at": middle(x, y), "facing": (0, 1)})
        elif ch == "G":
            gate_cells.append((x, y))
        elif ch == "b":
            lv.thing(model="decor/brazier.vvx", at=middle(x, y), light=BRAZIER)
        elif ch == "o":
            lv.thing(model="decor/coffin.vvx", at=middle(x, y), facing=rng.choice(("south", "east")), solid=True)
        elif ch == "x":
            lv.thing(model="decor/rubble.vvx", at=middle(x, y), facing=rng.choice(("south", "east", "west")))
    if gate_cells:
        x = sum(c[0] for c in gate_cells) / len(gate_cells)
        y = gate_cells[0][1]
        lv.thing(kind="waygate", at=[x * N + N // 2, y * N + N // 2, N], facing="north")
    # Torches on the walls where a floor cell has a wall beside it.
    spots = []
    for (x, y), ch in at.items():
        if ch in "#RrwDPpG~":
            continue
        for dx, dy, facing in ((0, 1, "north"), (0, -1, "south"), (1, 0, "east"), (-1, 0, "west")):
            if at.get((x + dx, y + dy)) == "#":
                spots.append((x, y, dx, dy, facing))
    rng.shuffle(spots)
    used = []
    for x, y, dx, dy, facing in spots:
        if len(used) >= torches:
            break
        if any(abs(x - u[0]) + abs(y - u[1]) < 4 for u in used):
            continue
        used.append((x, y))
        cx, cy = x * N + N // 2, y * N + N // 2
        if dy == 1:
            cy = (y + 1) * N - 3
        elif dy == -1:
            cy = y * N + 2
        elif dx == 1:
            cx = (x + 1) * N - 3
        else:
            cx = x * N + 2
        lv.thing(model="decor/sconce.vvx", at=[cx, cy, N + 12], facing=facing, light=TORCH)
    return lv


CRYPT_SCATTER = [
    'model = "decor/candles.vvx"\ndensity = 4\non = "floor"\nnear = "wall"\napart = 40\nseed = 11\nas = "voxels"\n',
    'model = "decor/bones.vvx"\ndensity = 2\non = "floor"\napart = 48\nseed = 12\nas = "voxels"\n',
    'model = "decor/cobweb.vvx"\ndensity = 3\non = "wall"\nface = "side"\napart = 56\nseed = 13\nas = "voxels"\n',
    'model = "decor/rubble.vvx"\ndensity = 1.5\non = "floor"\nnear = ["wall", "pillar"]\napart = 64\nseed = 14\nas = "voxels"\n',
]
RUIN_SCATTER = [
    'model = "decor/rubble.vvx"\ndensity = 3\non = "moss"\napart = 48\nseed = 21\nas = "voxels"\n',
    'model = "decor/bones.vvx"\ndensity = 1\non = "moss"\napart = 64\nseed = 23\nas = "voxels"\n',
]

CRYPT = {
    "gate": (["start"], """
#####DDD####
#..........#
#..o....o..#
#..........#
#....S.....#
D..........D
D..........D
D...P..P...D
#..........#
#..x....c..#
#..........#
############
"""),
    "hall": ([], """
#################
#..o..o...o..o..#
#.P...P...P...P.#
D...........g...D
D....g......h...D
D...............D
#.P...P...P...P.#
#..o..o..x.o..o.#
#################
"""),
    "cross": ([], """
#####DDD#####
#####...#####
#####.s.#####
#####...#####
D...........D
D..h..P..g..D
D...........D
#####...#####
#####.g.#####
#####...#####
#####DDD#####
"""),
    "ossuary": ([], """
#####DDD####
#..........#
#.o.x....o.#
#..........#
#...h...g..#
D...PPP....#
D...PPP..c.#
D......g...#
#.x........#
#..........#
############
"""),
    "chapel": ([], """
#####DDD#####
#...........#
#.P.......P.#
#....o.o....#
#.....g.....#
#.P.......P.#
#...h...g...#
#...........#
#.P.......P.#
#...........#
#####DDD#####
"""),
    "well": ([], """
############
#..........#
#..g.......#
#...PPPP...D
#...P..P.h.D
#...P..P...D
#...PP.P...#
#...h......#
#.x......o.#
#####DDD####
"""),
    "vault": (["boss"], """
#####################
#########GGG#########
#...................#
#.P...P.......P...P.#
#...................#
#........o.o........#
#.P...............P.#
#.........W.........#
#...................#
#.P...............P.#
#...................#
#.....c.......c.....#
#.P...P...L...P...P.#
#...................#
#########DDD#########
"""),
}

RUIN = {
    "landing": (["start"], """
RRRRRRRRRRRR
R.....w....R
R..x.......R
R.....S....D
R..........D
R~~........D
R~~~......bR
R~~~~......R
R~~~~~.....R
R~~~~~..x..R
RRRRRDDDRRRR
"""),
    "causeway": ([], """
RRRRRRRRRRRRRRRR
R~~~~~~~~~~~~~~R
R~~~b~~~~~~b~~~R
D......i.......D
D.........g....D
D..............D
R~~~~~~~~~~~~~~R
R~~~~~~~~~~~~~~R
RRRRRRRRRRRRRRRR
"""),
    "islands": ([], """
RRRRRDDDRRRRR
R~~~~...~~~~R
R~~~...g.~~~R
R~~.....~~~~R
D...~~~....bR
D.g.~~~..h..R
D...~~~.....R
Rb...~~..x..R
R~~.....~~~~R
R~~~.....c~~R
RRRRRRRRRRRRR
"""),
    "court": ([], """
RRRRRRRRRRRRR
R.ww..ww..w.R
R.p.......p.R
D.....g.....D
D..x..p..g..D
D...........D
Rbp.......pbR
R..h......w.R
R~~.......~~R
R~~~.....~~~R
RRRRRDDDRRRRR
"""),
    "bridge": ([], """
RRRRDDDRRRR
R~~~...~~~R
R~~~...~~~R
R~~b...b~~R
R~~~.h.~~~R
R~~~...~~~R
R~~~...~~~R
R~~~.g.~~~R
R~~b...b~~R
R~~~...~~~R
RRRRDDDRRRR
"""),
    "forge": (["boss"], """
RRRRRRRRRRRRRRRRRRR
RRRRRRRRGGGRRRRRRRR
R~~~~~.......~~~~~R
R~~~b.........b~~~R
R~~...p.....p...~~R
R~.b...........b.~R
R~.......E.......~R
R~...............~R
R~..p.........p..~R
R~~.............~~R
R~~~b.........b~~~R
R~~~~~...L...~~~~~R
R~~~~~~.....~~~~~~R
RRRRRRRRDDDRRRRRRRR
"""),
}


def mission(name, rooms, floor, scatter, length, seed):
    folder = GAME / "rooms" / name
    folder.mkdir(parents=True, exist_ok=True)
    for old in folder.glob("*"):
        if old.name not in {f"{r}.toml" for r in rooms}:
            if old.is_dir():
                import shutil
                shutil.rmtree(old)
            else:
                old.unlink()
    for i, (rname, (tags, plan)) in enumerate(rooms.items()):
        lv = room(plan, floor, seed + i, torches=10 if "boss" in tags else 6)
        (folder / f"{rname}.toml").write_text(lv.text(tags=tags or None, scatter=scatter))
        print(f"rooms/{name}/{rname}.toml: {lv.size[0]} by {lv.size[1]}, {len(lv.doorways)} doorways, "
              f"{sum(1 for t in lv.things if 'light' in t)} lamps")
    pool = (f'format = "voxcade level 1"\nblock = 16\n\n[blocks]\nwall = "solid"\n\n[pool]\n'
            f'rooms = "rooms/{name}"\nlength = [{length[0]}, {length[1]}]\nfirst = "start"\nlast = "boss"\nclosed_by = "wall"\n')
    (GAME / "levels" / f"{name}.toml").write_text(pool)
    print(f"levels/{name}.toml: a pool of {len(rooms)} rooms")


# ----------------------------------------------------------------- the camp

def camp():
    """A hollow in the rock at night: grass and gravel paths, the
    merchant's platform up a few steps on the west, the fire in the
    middle, two gates in the cliff to the north (the crypt left, the ruin
    right), a torch on the wall either side of each."""
    W, D = 24, 18
    rng = random.Random(77)
    lv = Level((W, D, 4))
    rock = {}
    for x in range(W):
        for y in range(D):
            lv.set(x, y, 0, "grass")
            edge = min(x, W - 1 - x, y)
            if y >= D - 2 or edge < 2:
                high = 1 if y < 2 else 2 + (1 if rng.random() < 0.35 and y >= 2 else 0)
                rock[(x, y)] = high
            elif edge == 2 and rng.random() < 0.3:
                rock[(x, y)] = 1
    # The cliff's wall with its two gates.
    gates = {"crypt": range(6, 9), "ruin": range(15, 18)}
    for x in range(3, W - 3):
        rock.pop((x, D - 3), None)
        if not any(x in g for g in gates.values()):
            lv.set(x, D - 3, 1, "wall")
            lv.set(x, D - 3, 2, "wall")
    # Behind each gate the way goes on through the cliff (stone right behind
    # an arch is no passage).
    for g in gates.values():
        for x in g:
            for y in (D - 2, D - 1):
                rock.pop((x, y), None)
                lv.set(x, y, 0, "path")
    for (x, y), h in rock.items():
        for z in range(1, 1 + h):
            lv.set(x, y, z, "rock")
    # Paths from the gates to the fire, and from the fire to the steps.
    fire = (12, 7)

    def walk(a, b):
        x, y = a
        while (x, y) != b:
            for dx in (0, 1):
                for dy in (0, 1):
                    if (x + dx, y + dy) not in rock:
                        lv.set(x + dx, y + dy, 0, "path")
            if y != b[1] and (rng.random() < 0.6 or x == b[0]):
                y += 1 if b[1] > y else -1
            else:
                x += 1 if b[0] > x else -1
    walk((7, D - 3), fire)
    walk((16, D - 3), fire)
    walk((fire[0], 2), fire)
    walk((6, 4), fire)
    # Under each gate a threshold of stone slabs (the path lies a voxel
    # lower than the lawn; the gate stands on the slabs).
    for g in gates.values():
        for x in g:
            lv.set(x, D - 3, 0, "floor")
    # Where a path's cell has lawn beside it the grass grows in over its
    # edge (blocks/path_edge.vvx: a frame for every way the lawn lies round).
    def ground(x, y):
        c = lv.cells.get((x, y, 0))
        return c[0] if c else "path"                     # past the level's edge the path goes on
    for x in range(W):
        for y in range(D):
            if ground(x, y) != "path":
                continue
            mask = sum(bit for bit, (dx, dy) in ((1, (0, 1)), (2, (1, 0)), (4, (0, -1)), (8, (-1, 0))) if ground(x + dx, y + dy) == "grass")
            if mask:
                lv.set(x, y, 0, "path_edge", variant=mask)
    # The merchant's platform: floor slabs a block up, steps up from the south.
    for x in range(3, 8):
        for y in range(5, 10):
            lv.set(x, y, 1, "floor")
    for x in range(4, 7):
        lv.set(x, 4, 1, "stairs")
    # Two pillars by the platform, one fallen to a stump.
    for (x, y), h in (((3, 12), 2), ((9, 3), 1), ((18, 6), 2), ((19, 10), 1)):
        for z in range(1, 1 + h):
            lv.set(x, y, z, "pillar")
    # The things.
    lv.thing(kind="stall", at=[5 * N + 8, 8 * N + 4, 2 * N], facing="south")
    lv.thing(kind="merchant", at=[5 * N + 8, 6 * N + 12, 2 * N])
    lv.thing(kind="campfire", at=[fire[0] * N + 16, fire[1] * N + 16, N - 1])   # on the path, a voxel under the lawn
    for to, xs in gates.items():
        cx = (xs.start + 1) * N + 8
        # The arch is the level's own voxels (baked: lit and shaded as the
        # wall it stands in, which a model is not); the gate itself is the
        # portcullis in it.
        # (Facing north, as their models lie: a model of an even size
        # turned round lies a voxel off, and the courses would not meet.)
        lv.thing(model="decor/gate_arch.vvx", at=[cx, (D - 3) * N + 8, N], facing="north", baked=True)
        lv.thing(kind="gate", at=[cx, (D - 3) * N + 8, N], facing="north", props={"to": to})
        # A torch on the wall either side of it (never a lamp on the way).
        for bx in (xs.start - 1, xs.stop):
            lv.thing(model="decor/sconce.vvx", at=[bx * N + 8, (D - 3) * N - 3, N + 12], facing="north", light=TORCH)
    for model, x, y, facing in (("decor/barrels.vvx", 3, 9, "south"), ("decor/crates.vvx", 7, 9, "west"),
                                ("decor/barrel.vvx", 7, 6, "south"), ("decor/banner.vvx", 12, D - 3, "north")):
        at = [x * N + 8, y * N + 8, 2 * N if 3 <= x <= 7 and 5 <= y <= 9 else N]
        if model.endswith("banner.vvx"):
            at = [x * N + 8, y * N - 2, N + 4]
        lv.thing(model=model, at=at, facing=facing)
    lv.places.append({"name": "start", "at": middle(fire[0], 4), "facing": (0, 1)})
    lv.places.append({"name": "home", "at": middle(12, D - 6), "facing": (0, -1)})
    # Rubble under the cliff; where the lawn meets a path longer grass, and a stone now and then.
    scatter = ['model = "decor/rubble.vvx"\ndensity = 2\non = "grass"\nnear = "rock"\napart = 56\nseed = 31\nas = "voxels"\n',
               'models = ["decor/tuft_1.vvx", "decor/tuft_2.vvx", "decor/tuft_3.vvx"]\ndensity = 28\non = "grass"\nnear = "path_edge"\napart = 8\nseed = 32\nas = "voxels"\n',
               'models = ["decor/fieldstone_1.vvx", "decor/fieldstone_2.vvx"]\ndensity = 3\non = "grass"\nnear = "path_edge"\napart = 34\nseed = 33\nas = "voxels"\n']
    light = 'sun = [0.4, 0.6, -1.0]\nsun_color = "#6f7fb0"\nambient = 0.42\nshadow = 0.45\nsky = "#0b0d18"\n'
    (GAME / "levels" / "camp.toml").write_text(lv.text(scatter=scatter, light=light))
    print(f"levels/camp.toml: {W} by {D}, {sum(1 for t in lv.things if 'light' in t)} lamps")


def main():
    (GAME / "levels").mkdir(exist_ok=True)
    camp()
    mission("crypt", CRYPT, "floor", CRYPT_SCATTER, (5, 7), 500)
    mission("ruin", RUIN, "moss", RUIN_SCATTER, (5, 6), 600)


if __name__ == "__main__":
    main()
