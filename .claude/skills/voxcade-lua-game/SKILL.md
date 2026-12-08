---
name: voxcade-lua-game
description: >
  Make or change a game for Voxcade in Lua: a new game folder, conf.lua
  (kinds of things, the kit, the level, keys, camera, light, title, high
  scores, sounds, music), main.lua (on_world_start, on_level_start,
  on_tick, on_draw, the
  globals world, level, player, input, screen, controls, the states),
  the deterministic sandbox's rules, and how to see and check the result.
  Use this whenever a game's rules, things, enemies, pickups, levels,
  controls or settings are made or changed, when a new game is started
  (ein neues Spiel), when a Lua error stops a game, or when the user asks
  how something is done in a game's conf.lua or main.lua, even if they
  never say "Lua".
---

# Games in Lua for Voxcade

A game is a folder under `games/`, after LÖVE: `conf.lua` sets it up,
`main.lua` is its own rules, `.vvx` models beside them (Voxcade's own,
text: the voxcade-models skill). The `voxcade`
program runs every folder as a Lua game. More Blood, the Arena and the
Bench play with the shooter kit, Voxkeep with the platformer kit, Sokovox
is all Lua (about 350 lines). Look at those for working examples.

The engine is deterministic so that replays, `shot`, `inspect` and
`check` give the same result every time and on every system. Most rules
below exist for that; keep them and you get replays and tests for free.

## A new game

Copy the template and rename it:

```bash
cp -r .claude/skills/voxcade-lua-game/assets/new-game games/NAME
./target/release/voxcade shot games/NAME --frames 90 --input "right:40;right+jump:10;none:40" --out shots/NAME.png
```

It runs as it is: a world made in code, a floor, the player (a thing of
`c.player.kind`, drawn as a column of voxels until it has a model) that
walks and jumps. Keep its
`.luarc.json`: it points LuaLS (VS Code, Zed, Neovim) at
`lua/voxcade.lua` for completion and checks. Credit any art or music
from elsewhere in the game's `README.txt` (and on screen when the licence
asks, like Sokovox's levels).

## conf.lua: the settings

`function conf(c) ... end` sets values over the engine's defaults; a
misspelt key or a wrong type is an error that names the table
(`c.things.gem.hit`). Its first line says which Voxcade the game's files
are for: `c.voxcade = "0.6.0"` (the engine reads that line as written).
A game for an older Voxcade (or without the line) does not open: `voxcade
upgrade <game>` brings its files up to date and writes the line (`--dry`
says what it would do; `src/upgrade/`); one for a newer Voxcade does not
open either. A new game from a template has it. Where to find every
setting:

- `src/config.rs`: every section and field with its doc comment (the
  source of truth). `lua/voxcade.lua` (class `Conf`) lists the common ones.
- `src/shooter/kit.toml`, `src/platformer/kit.toml`: the kits' kinds (and
  the shooter's weapons) written out with every number and a comment, to
  copy; a game has only what its `conf.lua` writes (a kind's unset numbers
  are its behavior's defaults, lengths and speeds scaled to the kind's
  height; a weapon is all the game's). `voxcade kinds <game>` prints every
  number in effect.
- The kit, the actions and keys, the level, the markers and the player's
  start only take effect after a restart (F5 in the IDE's PLAY, in `voxcade run` with `--maker`); the rest while it runs.

Lengths and speeds are in voxels and voxels a second, and each game picks
its own scale (Arena figures are 10 voxels tall, More Blood's 22,
Voxkeep's 14). Nothing is converted; set gravity, speeds and sizes to fit.

### Models: small, plain, every voxel on purpose

The figures are small and plain, the 8-bit charm in clean voxels: about
10 to 20 voxels tall (the templates' hero 16 in blocks of 10, Voxkeep's;
the arena's 10, More Blood's 22). A try at 16-bit size (24 to 48 voxels)
had less charm and was harder to make (the user, 2026-10-23). Small does
not mean careless: the user hated coarse figures made without intent.
When you make a model (in a script or by hand in the voxel editor):

- Pick `c.camera.view_width` so it reads; `c.camera.view_height` fixes
  the height shown instead, the width following the window (a vertical
  shooter's field). `c.camera.aspect = 2.39` gives the picture a shape
  of its own (a film's): black bars round it in any window, the width,
  the HUD and the menus inside it; unset, the window's shape.
- One colour a material: the engine lights the model (sun, shadows, its
  model shading); never paint light and shade into the colours (the
  user). Colours differ for materials and designs (eyes, a stripe, a
  glowing light); a line a painter would draw stands out or sinks in.
- Clean voxel forms, the voxel charm: bevelled boxes and limbs of square
  section rather than ragged round shapes, mirror-alike when standing,
  parts one voxel thin where they belong (antennas, fins, edges). The
  voxcade-models skill has the method and the tools.
- Look at it close up in the voxel editor and from the game's camera
  (`shot`), several rounds. What a generator makes at first is a
  placeholder: say so.

### The level (`c.world`)

| How | Setting | For |
|---|---|---|
| made in code | `c.world.size = { x, y, z }`, then `level:fill` in `on_level_start` | small or rule-built worlds (Sokovox) |
| one world | `c.world.file = "world.vvx"`: a `.vvx` of one frame, its palette's colours the world's numbers in order, things placed by marker entries (`r = { marker = "rifleman" }`) | a small hand-made level (the Arena) |
| a map | `c.world.file = "map.toml"`: ground from height and material PNGs, `.vvx` prefabs placed (`[[put]]`, a thing by `thing = "kind"`) | big levels (More Blood, written by `tools/gen_moreblood.py`) |
| voxel blocks | `c.world.blocks = { file = "levels/01_hall.toml", margin, below, backdrops }` | tile-built levels (Voxkeep's `levels/`; `voxcade import`, `voxcade edit`) |
| a room of pieces | a file in `levels/` saying `format = "voxcade level 1"` without `block`: `size` in voxels, `[[thing]]`s with a `model` (a piece, set down where it stands, facing a way) or a `light` alone, `[[place]]`, `[[area]]`; read whatever `c.world` says (a game made in code sets `c.world.size = nil`) | stages: a room of 20 to 30 models with lamps, named spots (HELP's A ROOM OF PIECES) |

A level of blocks holds pieces too. A piece (`thing.kind` is `"piece"`)
stays exactly where the file puts its pivot (on a wall, in the air), is
drawn by the engine (no `frame:model` for it), holds nobody up unless
`solid = true` (then its voxels hold bodies up and stop them and rounds,
exactly where it is drawn, quarter turns only; a floor and walls of
pieces need no `level:fill`) and is touched like any thing; its model is any `.vvx` of the
game, named in the file only. `facing = "south"` (north, east, south, the
default, west); `rotation = 30` (a bearing, clockwise from north) only with
`c.camera.rotates = "free"`, else the level does not load and the mistake
names the things (the editor offers ALIGN ALL). `light = { at = [0, 0,
12], radius = 40, color = "#ffd9a0" }`: `at` from the pivot in the
model's voxels, turning with it; `lights = [ {...}, {...} ]` for
several (a flame and its glow); `thing.state.light` dims all of them, 0
off to 1 (1 at first), kept by saves; a light takes `falloff`, `cone`,
`blend`, `rotation`, `pitch` and `shadows` too (0.7: walls stop a lamp
unless `shadows = "none"`; `c.light.lamp_shadows` the word of every light that leaves it out, a light's own beats it;
`frame:light{ at =, radius =, ... }` the same words); up to 4096 lights a
picture, the nearest the middle of the view. A piece
whose model is a figure of parts (a door: its frame, the leaf with
`parent = "frame"` and its `joint` at the hinge) is posed by its state:
`level:thing("door").state.parts = { leaf = { rotation = 90 } }`, the
pose `frame:model` takes (parts by name, `rotation`, `pitch`, `roll` in
degrees about each part's joint), nil for at rest; the engine draws it so
every picture. A wrong part, a model that is no figure, a rotation that
is no number stop the game naming the piece and the part. It lasts this
visit of the level only (not in saves): keep what must stay open in
`world.state` (`world.state.door_open = true`) and set the pose again in
`on_level_start`. A solid piece blocks where it stands at rest, whatever
its pose (HELP's A DOOR THAT OPENS). A pose entry (a `PoseEntry`, the
same in `frame:model`'s pose, the state's and `frame:pose`'s) takes
`offset = { x, y, z }` and `glow` too: 0 to 1, every voxel of the part
shining in its own colors in place of the file's (`{ led_3 = { glow = 1
} }` a lamp lit, `glow = 0` one out); it lights nothing round it (that is
`frame:light`). What changes only for the eye goes in `on_draw`:
`frame:pose(piece, { led_3 = { glow = 1 } })` poses a level's piece for
that picture over its state's pose (a rotation on top, an offset added,
a glow in its place; two calls lay part by part and key by key), and
the rules never see it (HELP's A LAMP THAT BLINKS). Light the part under
`frame.pointer.part`, never move it there: the pointer is of the picture
before, and a moved part can slip out from under it. Only a level's
pieces are posed so for now, not things of a kind. Where a part is:
`level:thing("panel"):part("lamp")`, a Point at its middle with `low`,
`high` (the box round it) and `joint`, as its state poses it, the same
in `on_tick` and `on_draw` (`frame:light{ at = panel:part("lamp"),
radius = 12 }`; HELP's A LAMP THAT BLINKS): never copy a model's layout
into Lua. It leaves out `frame:pose` (the picture's), and only a level's
piece answers. A piece's
`at` is its pivot cell and `thing.x` reads `at + 0.5`: a cube beside it
goes at `math.floor(thing.x) + dx`. A level's own daylight: `[light]`
in its file with `c.light`'s words (`sun = [x, y, z]`, `sun_color`,
`ambient`, `shadow`, `sky`; a color `"#rrggbb"` or three numbers from 0
to 255 there, in `c.light`/`c.effects` and in every Lua call alike; a
fourth value, `"#rrggbbaa"` or `{ r, g, b, a }`, only where a color can be
see-through: `frame:cube`, `text`, `box`, `bar`, `drop_in`, an icon's
letter), `frame:daylight` still the last word. `level.areas.NAME:holds(thing
or { x, y, z })`. Names in the file are `thing.name` (`level:thing("lamp")`).

A level may hold a landscape, `[terrain]` (`docs/tiles.md`, "A terrain"):
heights at control points `spacing` voxels apart (whole voxels, the far
row first), each point's shape (`.` SMOOTH round hills, `^` LINEAR ridges,
`#` STEP the land cut into terraces, cliffs along its contours), `rough`
and per point `roughness` (uneven land), `[[terrain.layer]]`s (bands of
rock, hard walls and soft slopes), `[[terrain.material]]`s by height and
slope (`above`, `below`, `steeper`, `flatter`, `blend`; the last for the
rest; `colors` in patches, `grain`, `depth`, `under`, `seed`). It is built into the level's voxels as it
starts (solid, blasted like any voxel; with blocks or without), shaped in
the level editor's TERRAIN (points dragged up and down with a brush).
Pieces stand on it where their `at` puts them: in code,
`level:ground(x, y)` is its height there.

### Kinds of things (`c.things.NAME`)

```lua
c.things.opossum = { behavior = "walker", model = "opossum.vvx", width = 14, height = 16,
                     frames = { walk = { 0, 5 } }, effect = "poof.vvx" }
c.things.guard = { like = "rifleman", hp = 4 }     -- a kind built on another
c.things.crate = { model = "crate.vvx" }           -- no behavior: main.lua moves it
```

- Turning: models stand in quarter turns on the grid unless the game
  chooses otherwise. `rotates = "free"` in a kind draws its things facing
  exactly their way (a diagonal too); `frame:model(file, thing, index,
  { rotation = 45, pitch = 10, roll = 20 })` rotates a model further in
  degrees about its middle (round clockwise from above, the nose up, the
  right side down: a ship banking with its speed across). Only the
  picture turns; the voxels leave the grid, never change size.
- A kind with a `behavior` belongs to the kit, which moves it; without
  one it is the script's (`thing:walk`, `jump`, `face`, `place` in
  `on_tick`). `thing:enable("walker", false)` switches a kit thing's
  behavior off (the hero's too: a stun, an end walk): physics and the
  script move it then, until it is switched on again or the level ends.
  `thing:launch(way, speed, rise?)` sets a thing moving (a dash, a wall
  jump, a knockback; the kit steers on unless switched off),
  `thing.wall` is the way to a wall beside it or nil.
- Poses: any figure of the platformer shows `thing.state.pose` (a name of
  its `frames`) over its own animation while set, `nil` gives its own
  back (`player.state.pose` for the hero); frames a behavior does not
  play are poses. A set of frames goes round at the kind's `fps` (10), or
  as it says: `idle = { first = 0, last = 1, fps = 2 }` (a slow breath
  beside a quick run), `walk = { first = 1, last = 4, stride = 6 }` (a
  frame every 6 voxels walked: the steps match the speed), `pull = {
  first = 9, last = 11, loop = false }` (once, its last frame held); a
  pose plays from when it was set. The shooter's figures play `idle`,
  `walk`, `jump` (the player's in `c.player.frames`), a gunship `idle`
  and `fly`; `frame:model(file, thing)` without a frame plays the kind's
  `idle`, `walk`, `jump` the same way. Sets left out are the model's own
  layout (0 standing, 1 in the air, the rest walking). A kind's `effect =
  { model = "poof.vvx", fps = 20 }` says its speed too; a shooter pickup
  bobs `bob` voxels, `bob_ticks` each way; a soldier's steps raise dust
  (`stride`, `step_dust`, `landing_height`, `landing_dust`; the player's in
  `c.player`), and the shooter's player and the jump & run's hero blink
  while nothing hurts them (`blink`: ticks shown, as many not; 0 steady).
- Figures of parts: a `.vvx` of `[[part]]`s with names (head, body,
  arm_left ...; `tools/figures.py`'s `save_parts`; a MagicaVoxel file's
  named objects come in so) is drawn part by part, each turning about where it meets
  the part it hangs on (found by the engine: the biggest part is the
  root). A kind's `swing = { leg_left = 30, leg_right = -30, arm_left =
  -25, arm_right = 25 }` swings them as it walks (degrees forward first;
  less than 0: back first): a walk without walk frames. In `on_draw`,
  `frame:model(file, thing, nil, nil, { head = { rotation = 20 }, arm_right =
  { pitch = 90 } })` poses them by name (an attack, a wave, a look round),
  over the swing. A name the model lacks is a mistake naming its parts.
- The player: with a kit, the kit's (the platformer's hero, the
  shooter's own); without one, `c.player.kind = "hero"` makes it a thing
  of that kind, placed where each level starts and going along from
  level to level (`player:walk(input.dir, 40)`, `player.x`). It is never
  in `level:things()` and has no id; without `c.player.kind` it stands
  nowhere (Sokovox moves its own hero thing).
- Sticks, the mouse and typing (`docs/game-model.md`, "input"):
  `input.move` (the left stick, else the directions; walk at any angle)
  and `input.aim` (the right stick), `{ x, y }` -1 to 1. A game played
  with the mouse sets `c.pointer = "system"` (or `"own"` and draws its
  cursor from `frame.pointer` in `on_draw`) and binds the buttons as keys,
  `c.keys.click = { "mouse_left" }`, `c.keys.next = { "wheel_down" }`;
  `frame:hud("map", x, y, w, h)` names a rectangle, a `frame:menu` or
  `frame:grid` with `name =` is one too, and `input.pointer.hud`,
  `.index` (the row or slot), `.u`, `.v` say what the pointer is over:
  `if input:pressed("click") and input.pointer and input.pointer.hud ==
  "shop" then buy(input.pointer.index) end`. `input.pointer.x`, `.y`
  say where it is (the HUD's measure, as `frame.pointer`'s), `.moved`
  whether it moved since the tick before (a cursor of your own shown
  again once it moved after the keys were used; the rules ask `hud`
  what it is over, since screens differ in width). A pad moves the
  pointer too with `c.pointer_stick = "left"` (or `"right"`; only with
  `c.pointer = "own"`): that stick moves it as the mouse does, the other
  and the d-pad walk, a pad button bound to an action (`c.pad.click = {
  "south" }`) clicks; `c.pointer_speed` UI voxels a second at full lean
  (`c.ui.height` unless set). Draw the crosshair from `frame.pointer`;
  it is the mouse seat's alone, so another seat's the game draws from
  what `on_tick` keeps of `p.input.pointer` in `p.state`. A grid's slot shows an
  item's model with `model = "key.vvx"`. A name typed:
  `player.state.typing = true`, then `input.typed.text` (add it),
  `.erase` (Backspace), `.done` (Enter: set typing back to false),
  `.cancel` (Escape). Try them without a window: `shot`/`inspect --input
  "pointer=120,60:1;pointer=120,60+mouse_left:1;text=Nick:1;typed=done:1"`
  (`move=0.5,1`, `aim=-1,0`; `inspect` prints what the pointer answered).
- Items: `c.items.key = { model = "key.vvx", stack = 3 }`;
  `player.state.inventory.key` counts them (an empty inventory from the
  start), `world.items` lists them in order to draw. The code takes them:
  `player:take(b.props.item)` in `on_touch`.
- The ready-made rules (kits) move things; what a touch, a hit, a death or
  a fall means is `main.lua`'s (`docs/game-model.md`, "Events"): `on_touch(a,
  b, where)` for what begins (a stomp when `where == "top"`, a pickup, a
  door), `player:touching(...)` in `on_tick` for what lasts (an enemy's
  contact, spikes; `player:hurt` counts nothing while the player may not be
  hurt), `on_death` and `on_fall_out` for a life lost. What the code reads
  of a kind is its `props` (`props = { worth = 100 }`; a level's
  `[[thing]]` gives one thing its own over them, `props = { worth = 500 }`,
  each one the kind declares: HELP's DOORS WITH PROPS; a prop that names
  a level, a place or things says so in the kind's `names = { to =
  "level", at = "place", works = "things" }`, and the engine checks the
  names as the game loads, so `main.lua` need not), what kinds belong
  together their `family`; a kind's `effect` and `sound` show as one of
  its things goes. The platformer template's `main.lua` has the classic
  rules written out: copy and change them. `effect = "burst"` bursts a
  thing into its own voxels as it goes (they fall, lie a moment and are
  gone; Voxkeep's enemies); `spin = 120` turns a kind's model round,
  degrees a second (Voxkeep's gem), only the picture; `fixed = true` keeps
  a kind's things where they are spawned or placed (no gravity; a sign
  hung in the air), for kinds without a behavior.
- The shooter kit (`c.kit = "shooter"`): soldier, spawner, captive
  (caged until the code sets `thing.state.freed = true`, then runs off),
  gunship, pickup (lies there, touched within `reach`); weapons in
  `c.weapons.NAME` (a blow by `reach` and `cone`, a throw by `throw`,
  else a shot; `auto`, `noise`, `ammo`; `damage` to everyone in a
  blast, `friendly_fire = false` spares the team that set it off,
  `falloff`). Who hurts whom: a kind's `team` (its own are spared; the
  player is `"player"`) and `immune = { "round", "melee", "blast" }`;
  `thing:hurt` hits anything with hit points. The actions are the game's:
  `c.player.attacks = { fire = { "knife", "held", "rifle" } }` (the first
  weapon that can; `held` the gun in hand), `c.player.moves = { "jump",
  "strafe" }`; `thing:attack(weapon, target)` for attacks the code
  decides. Points for a kill, what a pickup gives (`player.state.weapon`
  by its name, `player:take(gun, rounds)`, `hp`), checkpoints, a life lost
  and the goal are the code's: More Blood's `main.lua` and the shooter
  template's have them. The player down lies there, out of the fight,
  until the code sets `player.state.hp` above 0 (`player:place` and
  `player:face` first; `level:clear_rounds("enemies")` takes their rounds
  in flight) or ends the run. Ways are data: a hut's `ahead = { 0, 1 }`,
  a hostage's `flee` (a way, `"away"`, a place), a gunship's `offset`,
  `c.player.facing`.
- The platformer kit (`c.kit = "platformer"`): hero, walker, hopper,
  flyer, pickup (spins), platform (to and fro; `thing.state.goal =
  "end"` or `"start"` sends it to an end to stay: out of a wall, a
  trapdoor, a lift), prop (stands; `stands = true` on the floor below,
  its pose `thing.state.pose` picks its frames), crate (the hero pushes
  it, `push` its speed; it falls, is stood on, walkers turn at it); a
  platform coming down onto a body waits above it, one with `crushes =
  true` hurts the hero instead; the hero may jump again in the air
  (`air_jumps = 1`, `air_jump_height` its height: a double jump); a ladder's
  top holds from above (down climbs down);
  action jump. A door, a checkpoint, spikes, a lever, a plate are props
  the code answers (a plate pressed: `plate:touching()` holds the player
  or a crate).
  A body's `width` is also its depth: in a 16-voxel lane it must stay
  under 16, or the kit lifts it out of the world into the sky.
- The RPG kit (`c.kit = "rpg"`, action RPGs seen from above; Warriors of Vox and
  the RPG template are built on it; its library `src/rpg/kit.toml`):
  hero (walks any way at the stick's lean, `attacks = { attack = "sword",
  shoot = "bow" }`, a list taking the first that can; the action `dodge`
  in `c.actions` dodges, `dodge_speed`, `dodge_time`,
  `dodge_invulnerable`, `dodge_cooldown`), fighter (wakes on a foe in
  sight, `sight`, `lose_sight`; finds its way round walls; keeps
  `distance`, 0 closes in; attacks with its `weapon` or the first of a
  list that reaches), spawner (`spawns`, `count`, `every`, `wake`,
  `at_once`), pickup (bobs, glides to the nearest standing player within
  `magnet` after `magnet_after` ticks), projectile (what a weapon fires:
  `c.weapons.bow = { projectile = "arrow", speed, life, damage }`, a kind
  with its model, so `frame:light{ at = t }` lights a fireball). Weapons
  are `c.weapons` as the shooter's words where they mean the same
  (`reach`, `cone`, `damage`, `cooldown`, `jitter`, `ammo`, `blast`), and
  `windup`, `strike`, `recovery` (ticks: seen coming, hitting, standing
  after), `combo` (the next blow, the same action pressed in time),
  `knockback` (`{ back, up }`, over the one hit's `mass`), `stagger`,
  `aim_assist` (degrees), `lunge`, `pierce`, `digs = false` (a blast
  without a crater). A hero or fighter's `armor` (whole percent off,
  `thing.state.armor`), `mass`, `invulnerable`, `blink`,
  `rotation_speed`; `immune = { "stagger" }` for a boss.
  `thing.attacking`, `thing.phase` (`"windup"`, `"strike"`,
  `"recovery"`, `"dodge"`, `"stagger"`) and `thing.phase_left` to draw a
  warning that fills; `p.state.attacks = { attack = "axe" }` equips;
  `thing:attack(weapon)` starts a blow with its phases (a boss in Lua: a
  fighter switched off, `thing:enable("fighter", false)`). A target is
  the nearest standing thing of another team: a fighter of team
  `"player"` is a companion. Drops, chests, potions, gold and raising a
  friend are the game's code (Warriors of Vox's `main.lua`, the template's).
- Making the models themselves (sizes, faces, shading, frames or parts,
  judging them with `voxcade sheet`): the voxcade-models skill.
- Models face +y as made; figures turn to where they go, everything else
  is turned to the camera. Give a marker room for the whole body, or the
  engine lifts the thing onto whatever is above.

### Around the game

- Languages: `c.languages = { "de", "en", "fr" }` puts LANGUAGE in the
  settings (the system's at first); `world.language` says which, and may
  change while playing: keep every language's texts and pick by it each
  picture (HELP's SPEAK THE PLAYER'S LANGUAGE); the engine's menus follow.
- Keys: `c.actions = { "jump" }`, `c.keys = { jump = { "Space", "Z" } }`
  (places on a US keyboard, shown as the player's keyboard prints them),
  `c.pad = { jump = { "south" } }`. Pause (Escape, P, Start) gives way to
  a game's own keys.
- Title: `c.title_screen` (`at`, `view_width`, `logo`, `logo_colors`,
  `light_menu` for light letters over a dark scene, `music`). A story
  game with saves builds its own: `c.title_screen.level = "title"` (a
  level in `levels/`, never the start): the window opens in it, no
  engine title, table or initials; its code draws the menu (`frame:menu`,
  `input:pressed`, `world.saves`) and asks `world:new_game()` (a fresh
  run in the start level), `world:load(slot)` (a run from a save),
  `world:open("settings")` (the engine's SETTINGS over the game),
  `world:quit()`. It is no run: not recorded, no `world:save`,
  `go_to`/`win`/`lose` there are mistakes, the pause keys are the game's;
  `level.name` tells it is there. PLAY, `shot`, `inspect` begin past it;
  `shot --screen title` shows it; a scenario with `level = "title"`
  plays it. HELP's "YOUR OWN TITLE" is a whole example.
- A run starts as `c.state` says: `c.state.player = { hp = 5, lives =
  3, inventory = { grenade = 5 } }`, `c.state.world = { ... }`. The
  engine's keys (`hp`, `score`, the shooter's `weapon`) go where it keeps
  them; lives and the like are the game's own; a number a kit needs that
  the game leaves out it has none of (no `hp`: the first hit counts). The
  shooter's rounds and grenades are items of the inventory (a weapon
  with `ammo` is an item of its name): `player:take("machine_gun", 150)`.
- Levels: a run begins in the first of `world.levels` (file-name order,
  the game's own title passed over) or
  in `c.start = "hut_outside"`, a level's name as `world:go_to` takes it
  (restart-only; a scenario's `level` and a save win; no way to begin
  elsewhere through `world:go_to` in `on_level_start("start")`).
- Scores: the code counts in `player.state.score`; `c.scored = true`
  gives the game a high score table (with a kit or without). `c.high_scores` is the table to beat:
  ten lines `{ "ABC", 1000 }`.
- Sounds are files, `sounds/NAME.toml` (no recordings: a `.wav` there is
  a mistake; a song's instruments play WAVs of `samples/`, the
  voxcade-music skill),
  played by the file's name with `level:sound(NAME, at)` or a kind's
  `sound = "NAME"`; a file of a kit's sound's name replaces it, `silent =
  true` silences it. A line a number, only what differs from the
  defaults: `wave = "square"` (saw, triangle, sine, noise), `freq` (Hz),
  `sweep` (semitones the pitch slides over the sound, -12 an octave down),
  `attack`, `hold`, `decay` (seconds), `jump` and `jump_at` (one jump in
  semitones: 5 a fourth), `punch`, `vibrato`, `lowpass`, `volume` (0 to
  1). `voxcade sounds GAME --list` shows them all; a mistake names the
  file, the line and the word. `c.sounds` in conf.lua is refused.
- The HUD is the game's, drawn in `on_draw` (the kits draw none):
  `frame.width`/`frame.height` (UI voxels, from the top left),
  `frame:text(text, x, y, color, size)` (size 2 and up: the big letters;
  drawn as written: lower case, German and French letters, a few signs;
  the engine's own menus stay in capitals),
  `frame:text_width`, `frame:box`, `frame:bar` (a share: a boss's
  health), `frame:icon(name, x, y)` from `c.icons.NAME = { rows = {...},
  colors = { R = { 214, 36, 44 } } }`, `frame:draw(file, x, y, { frame, opacity,
  rotation, pose })` (a model file of the game, `opacity` 0 to 1 fading
  it in as one picture, one of its voxels one of
  the HUD's, as a grid's slot shows it; no scale; what is drawn first lies
  on top; `rotation` as a table, `{ rotation = 30, pitch = 10 }`, or a
  `pose` draws it whole instead: turned at any angle, a figure posed (a
  chest's lid opening), lit by the HUD's own light; what is drawn
  before the first of them lies over them all (a pointer, a count), what
  after under them, two such meeting by depth; `outline = { width = 1,
  color = "#101010" }` rings that one alone), `frame:drop_in` (letters dropping
  in, ticks since it began), `frame.alpha` for smooth motion,
  `frame:to_screen(thing or point, up)` where it shows on the HUD (a name
  over a figure's head, a number rising from a harvest);
  `screen:burst(icon, x, y)` in `on_tick` (a heart lost). What changes
  over time (when a message began, digits that hop) goes into a state in
  `on_tick`; More Blood's and the templates' `main.lua` have whole HUDs.
- Menus (a shop, an inventory, a choice): what is open and the cursor
  in `level.state`, the level held while open, moved in `on_tick` with
  `input:repeated` (repeats while held); drawn with `frame:menu{ title,
  tabs, tab, rows, at, hint }` and `frame:grid{ cells, columns, at }` in
  the engine's look (HELP's A MENU AND A BAG).
- Day and night: `frame:daylight{ sun =, sun_color =, ambient =, shadow =,
  sky = }` in `on_draw`, worked out from the game's clock every picture
  (HELP's DAY AND NIGHT); lamps with `frame:light`.
- A scene filmed by the engine (zoom in on something and back, a cut, a
  pan): `frame:camera{ look_at = { x, y, z }, width = 60 }` in `on_draw`,
  for that picture only (call it every picture the scene lasts; without
  it the game's camera again); `{ width = 60 }` alone zooms in on what the
  camera follows and keeps following; a pan is your maths on
  `world.tick + frame.alpha` or `music.beat`, the engine eases nothing.
  `pitch` and `fov` too (another pitch builds the level's meshes anew
  once, a hitch the first time); `yaw` turns it round the point it looks
  at. Only the picture: the rules never see it. HELP's A SCENE WITH BARS.
- A camera the player turns round what it looks at (a board, an RPG seen
  from above): `c.camera.orbit = { grab = "turn", left =, right =, speed
  =, stick =, pitch = { 30, 85 }, zoom = { 0.7, 2 }, zoom_in =, zoom_out =
  }` (actions of the game's; `grab` held takes hold of the ground under
  the pointer and turns it as a turntable). How it is turned is
  `world.state.camera = { yaw, pitch, zoom }`, written by the engine,
  yours to set (a side's view: `world.state.camera.yaw = 180`); the
  ready-made rules' keys and `level.camera.yaw` follow it, a game in Lua
  alone turns `input.dir` by `level.camera.yaw` itself. Don't build it
  with `frame:camera`: the rules would not know. HELP's A CAMERA THAT
  ORBITS; Checkmate and Warriors of Vox use it.
- Feedback on hits and pickups: `screen:shake(amount)`,
  `world:hitstop(ticks)`, `screen:flash(strength)`, `frame:light`; how much
  and when is the voxcade-game-feel skill's subject.
- The sound's pressure: `c.audio.drive` (0 to 12, default 0), how hard the
  game's sound is pushed into the limiter, in decibels: 0 as it is, more
  makes it denser and louder; music you listen to for long tires sooner
  when dense. `c.audio.ceiling` (-6 to 0, default -1): the loudest it may
  get after the drive, in decibels of true peak.
- Music: `c.audio.music = { "music/song.mml" }`. For a new song write a
  recipe for `tools/compose.py` (styles calm, mysterious, dark, action, space,
  bright) or pick one from the library `music/`; copy it into the game.
  The game picks its own song with `music:play("song", "bar")` (by the
  file's name, from the next bar; `music:play()` gives the player's
  choice back) and goes with it: `on_beat(beat)` before `on_tick`,
  `music.beat`, `music.bar` (waves on the bar, shots on the beat). Its
  clock is the game's, so replays play it the same; the beats count on
  as the song goes round (its `#loop` too). `music:play("song", { at =
  33 })` begins it at bar 33, past an intro (`c.title_screen.music_at`
  for the title's song). `music.intensity`
  (0..1) is the game's tension: a song's layers (`adaptive = true` in a
  recipe) come and go with it (Pulsar sets it from the enemies on the
  screen). `music:volume(level, seconds)` (0..1 of the song's own
  loudness) and `music:muffle(amount, seconds)` (0 clear to 1 as through
  a wall) glide there (0.3 s unless said, 0 at once without a click) and
  hold from level to level, whichever song plays: the same song quiet
  and dull outside a house, clear inside (`area:holds(player)` in
  `on_tick`). A song asked for again plays on through a level's fade;
  another crossfades with `music:play("shop", { from = "now", crossfade
  = 3 })` or `c.audio.crossfade = 3` (else the old ends, a short pause,
  the new begins). `music:stop()` is silence (`"now"` unless said,
  `{ from = "bar", fade = 2 }`): no beats, no song in its place;
  `music:play` after it begins the song from beat 0. Music comes from
  the code alone: nothing plays before `music:play` (ask in
  `on_level_start`), a level asking nothing leaves what plays;
  `music:pause()` and `music:resume()` hold the song and go on.
  `music:mix("K", { volume = 0.6, mute = true, pan = -0.5 }, seconds)` is
  channel K's strip on a mixing desk (fader, mute, pan; `false` gives a
  key or the whole strip back), held by letter whichever song plays;
  keep the desk in a state and set it again in `on_level_start`.
  `music.tempo = 140` plays the game's songs at 140 beats a minute (1 to
  999, `nil` each song's own `#tempo`), its sounds as long as before,
  `on_beat` and the bars going with it; a state holds the knob, set
  again in `on_level_start`, and only set when it changes. Volume,
  muffle and the strips are only heard, never in the replays. Music is never a kit's:
  which song plays when is the game's code.
- Music from the game's own data (a drum machine, patterns from a level):
  a `.mml` of `c.audio.music` with instruments and no channel is a studio;
  `music:play("kit", { from = "now", channels = { K = "@kick o4 l16 c r
  r r ..." } })` lays channels of MML over it, built from the states
  (`table.concat` of `c` and `r` a step). Every channel fills as many
  whole bars; a mistake halts at the line naming the channel. "now" for
  a step edited, "bar" for the next pattern; ask when a step changes.
  `music.position` (beats with the fraction) drives a running light.
  HELP's "A DRUM MACHINE", `games/drums`.

## main.lua: the rules

```lua
function on_world_start() end   -- once, at the start: the run's states (world.state, player.state); no level yet
function on_level_start(how) end -- a level begins: build it, spawn, give level.state its first values
function on_tick() end          -- 60 times a second, after the kit's behaviors
function on_draw(frame) end     -- every picture, only looking: frame:model, frame:cube, frame:text ("PRESS {jump}": the player's key), the HUD
function on_touch(a, b, where) end -- two things begin to touch (once; a is the player; where: "top" landed on b, "bottom", "side"); on_touch_end(a, b) when they part
function on_death(thing, by, weapon) end -- hit points ran out (once); also on_hit(thing, by, damage, weapon), on_pickup(thing, item), on_interact(thing, by), on_fall_out(thing)
```

Several players (`docs/game-model.md`, "Several players"; HELP's TWO
PLAYERS; every template plays two): `c.players = 2`
gives seats, `c.player.kind = { "red", "blue" }` a figure for each (with
the shooter kit kinds without behavior, its keys move them, each its
own hit points, `p.state.weapon` and rounds in `p.state.inventory`),
`c.camera.hold =
{ 120, 80 }` keeps them on one screen. `player` is seat 1 only: a rule
for every player loops over `level:players()` (those playing) and tells
a player by `thing.seat`; each has `p.input`, `p.controls`, `p.state`
(score and the game's own). `world.players[n]` is seat n's player or
`false` (a HUD's PRESS START). `on_player_join(p, how)` hears a seat
taken (its figure comes in at the tick's end: `p:place`, `p.state.kind`
or `p.state.out = true` there), `on_player_leave(p)` one left;
`p.state.out = true` takes a player out of play (no lives left, beaten
in a round). Players may be kept in any state (`world.state.best = p`).
Teams: `p.state.team` (`"player"` unless set): all on one is co-op, two
names two sides, each its own everyone against everyone; the shooter
kit's rounds, blows and blasts hurt players of another team (the aim
assist finds them, `by` in `on_hit` and `on_death` is the one who fired:
a versus score), the jump & run kit's touches are the game's to answer.
At one machine a second player presses START on a pad or Return at the
keyboard: the whole keyboard with the game's keys while player 1 is on a
pad, else the halves (WASD with F G, the arrows with K L); the
settings' CONTROLS (in a game of several) set who plays with what.
`--input2 "away:60;right:40"` plays seat 2 in `shot` and `inspect`.

Levels: the files in `levels/` (named by their file, in name order:
`01_meadow.toml`, `02_cave.toml`; worlds `.vvx`; without any, one level
as `c.world` says), each with named places (`[[place]]` in the file),
named areas (`[[area]]`, `level.areas.NAME:holds(player)`) and pieces
(`level:things("piece")`, `level:thing("lamp").state.light = 0`,
`level:thing("door").state.parts = { leaf = { rotation = 90 } }`).
`world:go_to(level.next)` or `world:go_to("cave", "west")`,
`world:restart()` (to `player.state.checkpoint` if set),
`world:win()`, `world:lose()` ask for the end of the tick; one ask counts
(going on before starting over). `on_level_end(why)` copies what should
stay out of `level.state`, `on_level_start(how)` builds and places;
`on_world_end(result)` hears the end. `level.kept` lasts the run;
`c.transition` sets the fade (window only); an ask's last argument
`{ fade = seconds }` sets it for that change alone, 0 a cut
(`world:go_to("b", "door", { fade = 0 })`, `world:restart({ fade = 0 })`,
`world:go_to("chapter2", { fade = 1.2 })` between chapters).

Levels that remember (`docs/game-model.md`): levels whose files say the
same `location = "station"` are each as left while the player goes among
them (their things by name: taken out, where they stood, `thing.state`;
their voxels) and share one `level.state` (things in it nil after a
change; fresh when the location is entered from outside; a sequence
ending in `go_to` clears its step and `held` first). Leaving the location
forgets that but for what is persistent: `persistent = true` in a level's
file (all of it, the whole run), `c.things.NAME.persistent = true` (a
kind's things a file sets down, any level). `level.location`;
`level.ticks_away` (ticks it was left: nothing moves in a room nobody is in,
`on_level_start` makes up for it); `world:restart()` gives the level as
entered this visit; `{ fresh = true }` on `go_to`/`restart` takes it from
its file; a scenario's `as_left = { hall = { key_1 = { removed = true } } }`
sets other levels as left.

Save games: `c.saves = { slots = 3, version = 1 }` puts SAVE and LOAD in
the pause menu and CONTINUE on the title (the newest save); `world:save(slot)` at the tick's end (save points),
`world:load(slot)` like a level change (`"load"` for `on_level_end` and
`on_level_start`; `level.state` as saved, things in it nil: spawn them
again from what the state says), `world:save(slot, { label })`, `world:delete_save(slot)`, `world.saves.newest` (CONTINUE is `world:load(world.saves.newest)`), `world.saves[slot]` (`label`, `level`,
`seconds`, or nil), `on_save_loaded(version)` brings an older save's
states up to date when `c.saves.version` went up. Slots live in the
player's config folder; `shot`, `check` and `inspect` keep theirs for the
run only, and a replay carries the saves it loaded.

The handlers below are optional and take no parameters (but
`on_level_start(how)`, `on_level_end(why)`, `on_world_end(result)`): the game model's objects are
globals everywhere (`docs/game-model.md`). `world` is the run
(`world.state`, `world.tick`, `world:win()`, `world:lose()`), `level`
the level being played (voxels, `level:spawn`, `level:things`,
`level:sound`, effects, `level.camera:follow(thing)`), `player` the one
who plays (a thing with its own `player.state`: the score and the
inventory in it), `input` the keys in
`on_tick`, `screen` what `on_draw` draws on. The old names (`load(world)`,
`tick(world, input)`, `draw(world, out)`) are refused with the new ones.
`voxcade api` lists the whole API (`voxcade api thing` only what names
"thing"); the same text is in `lua/voxcade.lua`. `world:read("levels/x.txt")`
reads a data file of the game folder while `main.lua` starts (at its top
or in a handler at the start); it counts for the replays. Growing the API
itself is the voxcade-api skill's subject.

## The sandbox's rules, and why

- **Everything that changes lives in a state**: `world.state` (the run),
  `level.state` (the level being played, and the things in it),
  `player.state` (the player, the score in it, and with a kit lives and
  hp), `thing.state` (a thing's life, its hits in `hp`), as plain data
  (numbers, strings, booleans, things, tables). Snapshots, replays and
  the state hash see only those. Globals are frozen after
  `on_world_start` (top-level locals as constants are fine); `voxcade
  check` names a local of `main.lua` that keeps state anyway.
- **`on_draw` and a kit's questions only look**: changing the game there
  is an error. Change it in `on_tick`.
- **Randomness only from `math.random`** (the game's own seeded
  generator). `pairs` and `next` walk keys in order. There is no `os`
  or `io`, and no clock.
- **A bigger game splits its code into files:** `require("market")` runs
  `market.lua` of the game folder once as the game starts (dots between
  folders: `require("lang.de")` is `lang/de.lua`) and gives back what it
  returns. Only at the top of `main.lua` and of the files it requires;
  they share `main.lua`'s globals and count as its code (replays, hot
  reload). HELP's YOUR OWN LUA FILES shows it.
- **`x ^ y` only as a square** (`x ^ 2`); otherwise `math.pow(x, y)`.
  The systems' own power differs in the last bit between Linux, Windows
  and macOS, and replays would part ways.
- A thing in Lua is only its id: keep the thing (or `thing.id`) in
  `level.state` (never `world.state` or `player.state`: they outlive it,
  and refuse it); `thing:remove()` takes it away at the tick's end; it may be
  gone (`nil`).
- An endless loop runs out of an instruction budget and stops with a
  message; memory is limited too.

## Trying it

- **Errors halt.** A script's error stops the game with file, line and
  tick over the frame; `shot` writes that frame and `inspect` reports it
  as `halted`. Save the mended file and it goes on where it stopped.
- **Hot reload.** Saving `main.lua` takes the new functions in and keeps
  the states (`on_world_start` and `on_level_start` do not run again); saving `conf.lua` applies what it
  can and names what waits for F5 (the maker's key: the IDE's PLAY, `voxcade run --maker`).
- **Seeing it without a window:** `voxcade shot games/NAME --frames N
  --input "right:40;right+jump:10"` and read the PNG; `voxcade inspect
  games/NAME --frames N --input ...` prints the things with their
  `state`, `world.state`, `level.state`, `player.state` and the outcome as JSON.
  `inspect` draws nothing, so a mistake in `on_draw` only shows in a
  `shot` or in `voxcade check`, which draws after every tick. Keys in `--input` are the
  four directions and the game's actions, joined with `+`.
- **Scenarios: every game has them.** What shows late in a game (a
  boss, the last room, day 40 of a farm, a full inventory, an event) is
  tried from a scenario, never by playing there first: `scenarios/NAME.lua`
  gives back `{ about = "...", level = "...", place = "...", setup =
  function() ... end }` (all optional, but a scenario names a level, a
  place or a setup: `{ level = "cellar" }` alone begins the run there, the
  start level never entered); setup runs once before
  the first tick, as `on_tick` could, `require` giving the game's
  modules. Where the states are many, give the scenarios words of the
  game's (BunnyFarm's `setup.lua`: `set.day(12, "21:30")`,
  `set.animal("sheep", "f", "white", { ready = true })`, `set.gap("sheep")`)
  that keep the states consistent. `voxcade scenarios games/NAME` lists
  them; `shot`, `inspect` and `run` take `--scenario NAME`. Something new
  that only shows late gets a scenario when it is built, and a test
  replay from it: `shot games/NAME --scenario NAME --input "..." --frames N
  --record games/NAME/replays/tests/NAME.toml`.
- **The console** runs a line of Lua in the game between two ticks:
  `--do "player.state.score = 5000"` (again for more) for `shot`,
  `inspect` and `run`; `require("wolf").night()` calls the game's own
  functions; an expression answers with its value. In the window the
  key left of 1 opens it; in the IDE the line under OUTPUT; over MCP
  `eval`. Lines run are part of the run and its replay.
- **A test replay:** once the game plays, record a scripted run with
  `shot ... --record games/NAME/replays/tests/NAME.toml`; `voxcade check
  games/NAME` then guards it. The voxcade-verify skill has the rest
  (`--refit`, `--update`, frame times).
- **What every example game has** (the user's wish: about the same
  features in each): a title screen with its music, a score with
  `c.high_scores` of its own, key hints in the HUD (`{action}`), test
  replays in `replays/tests/`, a demo run for the title in `replays/`
  itself (`demo.toml`: attract mode plays it after 30 s without a key;
  `shot --replay games/NAME/replays/demo.toml --screen attract` shows
  it), scenarios in `scenarios/` (a test asks for them) and a
  `.luarc.json`. The settings and pause menus are the engine's. A new
  example game gets the same.
- The user plays in a window (`cargo run --release -- run games/NAME`);
  you do not open windows. How it feels is for them to say.
