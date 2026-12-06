-- Voxdeep: a dungeon crawl seen from above for one to four, on the RPG
-- kit (c.kit = "rpg"). Four rooms one after the other (levels/): the gate,
-- the hall, the crypt that sends goblins, the warden's chamber. A sword
-- that chains three blows, a bow, a dodge; goblins that close in and
-- slingers that keep their distance; chests, potions, gold. A friend down
-- is raised by standing beside it holding INTERACT (main.lua).
-- Lengths are voxels (the heroes 16 tall, blocks 10 each way), speeds
-- voxels a second, times ticks (60 a second).
function conf(c)
  c.voxcade = "0.8.0"   -- the Voxcade its files are for
  c.title = "Voxdeep"
  c.languages = { "en", "de", "fr" }
  c.kit = "rpg"
  c.players = 4                                        -- up to four, each with START or Return
  c.player.kind = { "hero", "hero2", "hero3", "hero4" }  -- each seat's figure
  c.scored = true                                      -- gold is the score: the high score table
  c.high_scores = {
    { "VOX", 3000 }, { "AXE", 2700 }, { "BOW", 2400 }, { "ORC", 2100 }, { "GEM", 1800 },
    { "KEY", 1500 }, { "RUN", 1200 }, { "TOR", 900 }, { "MOS", 600 }, { "RAT", 300 },
  }
  c.state.player = { hp = 100, lives = 3, inventory = { bow = 15 } }  -- hit points (the kit's), lives (main.lua's), arrows

  -- The keys: the kit's attack and shoot (each hero's attacks below),
  -- dodge, and interact (a chest, a friend down).
  c.actions = { "dodge", "interact" }
  c.keys = { attack = { "Z", "J" }, shoot = { "X", "K" }, dodge = { "Space", "L" }, interact = { "E", "C" } }
  c.pad = { attack = { "west" }, shoot = { "north" }, dodge = { "south" }, interact = { "east" } }

  -- The rooms: levels of blocks 10 each way, seen from above.
  c.world.blocks = { file = "levels/01_gate.toml" }
  c.physics.gravity = 400
  c.physics.max_fall = 250
  c.physics.body_width = 6
  c.physics.step = 3

  -- What the inventory holds: arrows (the item of the bow's name, its
  -- ammo) and potions.
  c.items.bow = { model = "quiver.vvx", stack = 40 }
  c.items.potion = { model = "potion.vvx", stack = 3 }

  -- The weapons. A blow winds up, strikes, recovers (ticks each); pressed
  -- again in time, the next of its chain (combo).
  c.weapons.sword = { label = "Sword", reach = 9, cone = 120, damage = 10, windup = 4, strike = 4, recovery = 10,
                      combo = "sword_2", knockback = 70, stagger = 12, aim_assist = 60, lunge = 30, sound = "swing" }
  c.weapons.sword_2 = { like = "sword", damage = 12, recovery = 14, combo = "sword_3" }
  c.weapons.sword_3 = { like = "sword", damage = 18, cone = 200, windup = 6, recovery = 20, knockback = 140, combo = "" }
  c.weapons.axe = { label = "Axe", reach = 10, cone = 160, damage = 22, windup = 10, strike = 5, recovery = 18,
                    combo = "axe_2", knockback = 120, stagger = 20, aim_assist = 60, lunge = 20, sound = "swing" }
  c.weapons.axe_2 = { like = "axe", damage = 30, cone = 360, windup = 14, recovery = 26, knockback = 180, combo = "" }
  c.weapons.bow = { label = "Bow", projectile = "arrow", speed = 220, life = 0.8, damage = 8, windup = 6, strike = 1,
                    recovery = 6, cooldown = 10, ammo = 40, aim_assist = 45, knockback = 40, sound = "shoot" }
  c.weapons.club = { label = "Club", reach = 8, cone = 100, damage = 12, windup = 20, strike = 4, recovery = 24,
                     cooldown = 30, jitter = 20, knockback = 90, sound = "swing" }
  c.weapons.sling = { label = "Sling", projectile = "stone", speed = 130, life = 1.4, damage = 9, windup = 26,
                      strike = 1, recovery = 20, cooldown = 60, jitter = 40, knockback = 30, sound = "shoot" }
  -- The warden's: a sweep, and a slam all round with a long wind-up
  -- (main.lua draws its warning on the floor).
  c.weapons.warden_sweep = { label = "Sweep", reach = 16, cone = 150, damage = 20, windup = 24, strike = 5,
                             recovery = 30, cooldown = 40, knockback = 160, stagger = 20, sound = "swing" }
  c.weapons.warden_slam = { label = "Slam", reach = 26, cone = 360, damage = 30, windup = 60, strike = 4,
                            recovery = 50, cooldown = 120, knockback = { 220, 80 }, stagger = 30, sound = "hit" }

  -- The heroes: one kind each seat, a tunic of its own.
  local frames = { idle = { 0, 0 }, walk = { first = 1, last = 2, stride = 6 }, windup = { 3, 3 }, strike = { 4, 4 },
                   recovery = { 4, 4 }, dodge = { 5, 5 }, stagger = { 0, 0 }, downed = { 6, 6 } }
  c.things.hero = {
    behavior = "hero", model = "hero.vvx", hp = 100, height = 16, team = "player", rotates = "free",
    attacks = { attack = "sword", shoot = "bow" },
    speed = 64, accel = 700, dodge_speed = 160, dodge_time = 16, dodge_cooldown = 26,
    frames = frames,
  }
  c.things.hero2 = { like = "hero", model = "hero2.vvx" }
  c.things.hero3 = { like = "hero", model = "hero3.vvx" }
  c.things.hero4 = { like = "hero", model = "hero4.vvx" }

  -- The dungeon's dwellers. What a kill is worth is main.lua's (props).
  local enemy = { idle = { 0, 0 }, walk = { first = 1, last = 2, stride = 5 }, windup = { 3, 3 }, strike = { 4, 4 },
                  recovery = { 4, 4 }, stagger = { 5, 5 } }
  c.things.goblin = {
    behavior = "fighter", model = "goblin.vvx", hp = 30, height = 13, team = "dungeon", rotates = "free",
    weapon = "club", speed = 38, sight = 130, lose_sight = 260, idle_speed = 10, wander = 20,
    family = "enemies", props = { worth = 25 }, frames = enemy, effect = "burst", sound = "hit",
  }
  c.things.slinger = {
    like = "goblin", model = "slinger.vvx", hp = 20, weapon = "sling", distance = 60, range = 110,
    props = { worth = 35 },
  }
  c.things.crypt = {
    behavior = "spawner", model = "crypt.vvx", hp = 60, team = "dungeon", spawns = "goblin",
    count = 6, first = 60, every = 200, wake = 130, at_once = 3,
    family = "enemies", props = { worth = 100 }, effect = "burst", sound = "hit",
  }
  c.things.warden = {
    behavior = "fighter", model = "warden.vvx", hp = 600, height = 26, width = 12, team = "dungeon", rotates = "free",
    weapon = { "warden_sweep", "warden_slam" }, speed = 26, sight = 140, lose_sight = 400,
    armor = 30, mass = 4, rotation_speed = 240, immune = { "stagger" },
    family = "enemies", props = { worth = 1000 }, frames = enemy, effect = "burst", sound = "hit",
  }

  -- What flies: its speed, life and damage are its weapon's.
  c.things.arrow = { behavior = "projectile", model = "arrow.vvx", rotates = "free" }
  c.things.stone = { behavior = "projectile", model = "stone.vvx" }

  -- What lies about: main.lua says what each gives (on_touch).
  c.things.coin = { behavior = "pickup", model = "coin.vvx", reach = 6, spin = 180, magnet = 30,
                    family = "loot", props = { gold = 10 }, sound = "pickup" }
  c.things.potion = { behavior = "pickup", model = "potion.vvx", reach = 6, magnet = 0,
                      family = "loot", props = { item = "potion" }, sound = "pickup" }
  c.things.quiver = { behavior = "pickup", model = "quiver.vvx", reach = 6, magnet = 0,
                      family = "loot", props = { arrows = 10 }, sound = "pickup" }
  c.things.axe_drop = { behavior = "pickup", model = "axe.vvx", reach = 6, magnet = 0, spin = 90,
                        family = "loot", props = { weapon = "axe" }, sound = "pickup" }
  -- Chests and the gate are the script's: it opens them (INTERACT, every
  -- foe of the room gone) and draws them.
  c.things.chest = { model = "chest.vvx", fixed = true, solid = true, reach = 12,
                     props = { gives = "potion" } }
  c.things.gate = { model = "gate.vvx", fixed = true, reach = 12, props = { to = "" }, names = { to = "level" } }

  -- Seen from above, the camera holding the heroes together.
  c.camera.pitch = 55
  c.camera.fov = 40
  c.camera.view_at_least = { 300, 180 }
  c.camera.stop_at_edges = true
  c.camera.hold = { 240, 140 }

  -- A dungeon: dark, its torches the light (the levels' pieces).
  c.light.sun = { 0.3, 0.5, -1.0 }
  c.light.sun_color = "#5a6280"
  c.light.ambient = 0.35
  c.light.shadow = 0.4
  c.light.sky = "#07060a"
  c.light.shadow_style = "voxel"
  c.light.model_shading = "edges"
  c.effects.outline = 1

  c.title_screen.logo = { "VOXDEEP" }
  c.title_screen.logo_colors = { "#c9a14a", "#6b4a1e" }
  c.title_screen.light_menu = true
  c.audio.music = { "music/night_patrol.mml" }
  c.title_screen.music = "music/night_patrol.mml"

  c.icons.heart = {
    rows = { ".RR.RR.", "RWRRRRR", "RRRRRRR", ".RRRRR.", "..RRR..", "...R..." },
    colors = { R = { 214, 36, 44 }, W = { 255, 176, 170 } },
  }
  c.icons.coin = {
    rows = { ".YYY.", "YWYYY", "YYYYY", "YYYYY", ".YYY." },
    colors = { Y = { 232, 186, 64 }, W = { 255, 240, 170 } },
  }
end
