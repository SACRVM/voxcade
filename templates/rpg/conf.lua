-- The game's settings: an action RPG seen from above across a corner, made
-- with the RPG kit. Ruins main.lua builds, a camp with a merchant, foes
-- that close in or keep their distance, chests, gear to find, wear,
-- enchant and sell. One to four can play: the others join with START on a
-- gamepad or Return on the keyboard.
-- The gear (items.lua), what drops (loot.lua), the enchantments
-- (enchant.lua), what the gear does (gear.lua), the bag and the merchant
-- (screens.lua) and the HUD (hud.lua) are plain Lua files beside this one.
-- Save while the game runs and most settings change at once. The kit,
-- the players and where they start change after a restart (F5).
-- Lengths are in voxels (the heroes are 32 tall). Speeds are in voxels
-- per second, times in ticks (60 a second).

function conf(c)
  c.voxcade = "0.8.0"   -- the Voxcade version these files are for
  c.title = "My Game"
  c.kit = "rpg"
  c.players = 4                                   -- up to four players
  c.player.kind = { "hero", "hero2", "hero3", "hero4" }  -- each player's figure (see c.things below)
  c.player.spawn = { 70, 60 }                     -- where the heroes start: x, y on the ground (the camp)
  c.scored = true                                 -- the gold found is the score: keep a high score table
  c.state.player = {                              -- each player at the start (gear.lua adds the gear):
    hp = 100,                                     -- hit points (gear.lua raises the most with armour)
    lives = 3,                                    -- lives (main.lua counts them)
    gold = 0,                                     -- to spend at the merchant
    xp = 0, level = 1, points = 0,                -- experience, its level, enchant points to spend
  }

  -- The keys. attack and shoot are the heroes' (their attacks below);
  -- dodge dodges, interact opens a chest, talks to the merchant, raises a
  -- friend; potion drinks; artifact1 to 3 use the artifacts; bag opens the
  -- bag. In the bag and at the merchant: the arrows (or the mouse) choose,
  -- dodge (or a click) takes, interact or bag (or the right button) goes back.
  c.actions = { "dodge", "interact", "potion", "artifact1", "artifact2", "artifact3", "bag", "click", "back" }
  c.keys = {
    attack = { "Z", "J" }, shoot = { "X", "K" }, dodge = { "Space", "L" }, interact = { "E", "O" },
    potion = { "1", "7" }, artifact1 = { "2", "8" }, artifact2 = { "3", "9" }, artifact3 = { "4", "0" },
    bag = { "Tab", "I" }, click = { "mouse_left" }, back = { "mouse_right" },
  }
  c.pad = {
    attack = { "west" }, shoot = { "righttrigger" }, dodge = { "south" }, interact = { "east" },
    potion = { "north" }, artifact1 = { "leftshoulder" }, artifact2 = { "rightshoulder" },
    artifact3 = { "lefttrigger" }, bag = { "back" },
  }
  c.pointer = "system"    -- the mouse points at the bag's slots and the merchant's goods

  -- The arrows each bow spends: the kit's bows spend the item of their own
  -- name (gear.lua moves them to a new bow).
  c.items.bow = { model = "quiver.vvx", stack = 99 }
  c.items.recurve = { model = "quiver.vvx", stack = 99 }
  c.items.star_bow = { model = "quiver.vvx", stack = 99 }

  -- The weapons: what each item of items.lua strikes with. A blow winds
  -- up, strikes, recovers (ticks each); pressed again in time, the next
  -- blow of its chain (combo). animation: how a humanoid figure moves.
  -- model: what it holds while it attacks (in hand_right, or hand_left).
  c.weapons.sword = {
    label = "Short Sword", animation = "slash", model = "weapons/short_sword.vvx",
    reach = 16,                -- it hits this far in front ...
    cone = 120,                -- ... within this many degrees of the way the hero faces
    damage = 10,
    windup = 5, strike = 6, recovery = 12,
    auto = true,               -- held, it strikes again and again
    combo = "sword_2",         -- the next blow when pressed again
    knockback = 90,            -- how hard a hit throws back
    stagger = 12,              -- ticks the one hit stops
    aim_assist = 30,           -- it turns to an enemy this many degrees off
    lunge = 50,                -- a step forward while it strikes
    sound = "swing",
  }
  c.weapons.sword_2 = { like = "sword", mirror = true, damage = 12, recovery = 14, combo = "sword_3" }
  c.weapons.sword_3 = { like = "sword", animation = "overhead", damage = 18, cone = 200, windup = 6, recovery = 20,
                        knockback = 160, combo = "" }
  c.weapons.ember_blade = { like = "sword", label = "Ember Blade", model = "weapons/ember_blade.vvx", reach = 18,
                            damage = 18, windup = 7, strike = 5, recovery = 16, knockback = 140, combo = "ember_blade_2" }
  c.weapons.ember_blade_2 = { like = "ember_blade", mirror = true, damage = 24, combo = "" }
  c.weapons.glaive = { like = "sword", label = "Moon Glaive", animation = "sweep", model = "weapons/moon_glaive.vvx",
                       reach = 24, cone = 170, damage = 20, windup = 8, strike = 6, recovery = 16, combo = "glaive_2" }
  c.weapons.glaive_2 = { like = "glaive", animation = "thrust", cone = 60, reach = 30, damage = 30, lunge = 90, combo = "" }
  c.weapons.bow = {
    label = "Hunting Bow", animation = "bow", model = "weapons/hunting_bow.vvx", hand = "left",
    projectile = "arrow",      -- what flies (a kind below)
    speed = 300, life = 0.8,   -- voxels per second, seconds
    damage = 8,
    windup = 6, strike = 1, recovery = 6, cooldown = 10,
    ammo = 99,                 -- it spends the arrows in the inventory (the item bow)
    aim_assist = 20,
    knockback = 40,
    sound = "shoot",
  }
  c.weapons.recurve = { like = "bow", label = "Recurve Bow", model = "weapons/recurve_bow.vvx", speed = 360,
                        life = 0.9, damage = 11, cooldown = 6 }
  c.weapons.star_bow = { like = "bow", label = "Starfall Bow", model = "weapons/star_bow.vvx", speed = 380,
                         life = 1.0, damage = 15, pierce = true }
  -- The artifacts that strike (items.lua names them): a burning blast
  -- thrown, thunder all round.
  c.weapons.ember_burst = { label = "Ember Orb", animation = "cast", projectile = "ember", speed = 200, life = 0.9,
                            damage = 30, blast = 20, falloff = true, friendly_fire = false, digs = false,
                            windup = 10, strike = 1, recovery = 10, cooldown = 300, aim_assist = 30, sound = "shoot" }
  c.weapons.storm_ring = { label = "Storm Bell", animation = "slam", reach = 40, cone = 360, damage = 18,
                           windup = 10, strike = 4, recovery = 16, cooldown = 480, knockback = 240, stagger = 30,
                           sound = "hit" }
  -- The foes' weapons.
  c.weapons.slam = { label = "Slam", animation = "slam", reach = 16, cone = 120, damage = 12, windup = 24, strike = 5,
                     recovery = 26, cooldown = 30, jitter = 20, knockback = 140, sound = "swing" }
  c.weapons.hex = { label = "Hex", animation = "cast", model = "weapons/hex_staff.vvx", projectile = "ember", speed = 120,
                    life = 2.0, damage = 10, windup = 30, strike = 1, recovery = 24, cooldown = 80, jitter = 40,
                    sound = "shoot" }

  -- The world is built in code (main.lua's on_level_start). Its size:
  c.world.size = { 420, 360, 48 }
  c.world.bedrock = true
  c.physics.gravity = 500
  c.physics.body_width = 10

  -- The heroes: the keys move them, the kit fights for them, the humanoid
  -- rig moves their arms and legs. Their weapons are the gear's
  -- (gear.lua writes p.state.attacks); these are a new hero's.
  c.things.hero = {
    behavior = "hero", model = "hero.vvx", rig = "humanoid", hp = 100, height = 32, team = "player",
    rotates = "free", attacks = { attack = "sword", shoot = "bow" },
    -- With the mouse, as the genre plays: the left button held walks to
    -- the pointer, on a foe into reach and strikes; the right button
    -- shoots where it points (click and back are the mouse's buttons).
    pointer_walk = "click", pointer_attack = "attack", pointer_aims = { back = "shoot" },
    -- The keys walk along the level's axes: seen across a corner every wall
    -- and corridor runs slanted, and one key walks along it (up: up and to
    -- the right). "screen" would walk up the screen, two keys along a wall.
    key_ways = "level",
    speed = 90, accel = 900, dodge_speed = 240, dodge_time = 14, dodge_cooldown = 30,
  }
  c.things.hero2 = { like = "hero", model = "hero2.vvx" }
  c.things.hero3 = { like = "hero", model = "hero3.vvx" }
  c.things.hero4 = { like = "hero", model = "hero4.vvx" }

  -- The foes: they wake on a hero in sight, find their way to it and
  -- attack within reach. props: what main.lua reads: experience, the
  -- power of what they drop, their loot table (loot.lua).
  c.things.mossback = {
    behavior = "fighter", model = "mossback.vvx", rig = "humanoid", hp = 60, height = 32, width = 12,
    team = "foes", rotates = "free", weapon = "slam", speed = 46, sight = 150, lose_sight = 300,
    idle_speed = 14, wander = 30, mass = 2,
    family = "foes", props = { xp = 30, power = 2, loot = "mossback" }, effect = "burst", sound = "hit",
  }
  c.things.hexer = {
    like = "mossback", model = "hexer.vvx", hp = 36, width = 10, weapon = "hex", speed = 50, mass = 1,
    distance = 90, range = 160,                    -- it keeps its distance and casts from afar
    props = { xp = 40, power = 3, loot = "hexer" },
  }

  c.things.arrow = { behavior = "projectile", model = "arrow.vvx", rotates = "free" }
  c.things.ember = { behavior = "projectile", model = "ember.vvx" }

  -- What lies about: main.lua says what each gives (on_touch). A loot
  -- pickup carries its item in its state; main.lua draws the item.
  c.things.coin = { behavior = "pickup", model = "coin.vvx", reach = 10, spin = 180, magnet = 40, props = { gold = 5 },
                    sound = "pickup" }
  c.things.quiver = { behavior = "pickup", model = "quiver.vvx", reach = 10, magnet = 0, sound = "pickup" }
  c.things.loot = { behavior = "pickup", model = "glint.vvx", reach = 12, magnet = 0, bob = 0, sound = "pickup" }

  -- The things main.lua sets down and opens: a chest, the merchant, his
  -- stall, the camp fire.
  c.things.chest = { model = "chest.vvx", fixed = true, solid = true, reach = 20 }
  c.things.merchant = { model = "merchant.vvx", rig = "humanoid", fixed = true, reach = 26 }
  c.things.stall = { model = "camp/stall.vvx", fixed = true, solid = true }
  c.things.campfire = { model = "camp/campfire.vvx", fixed = true }

  -- Seen from above across a corner, as the genre does.
  c.camera.pitch = 50
  c.camera.yaw = 45
  c.camera.fov = 35
  c.camera.view_at_least = { 300, 190 }
  c.camera.hold = { 280, 170 }     -- how far apart the players can get: across, deep

  -- An evening light, warm and low.
  c.light.sun = { 0.5, 0.35, -1.0 }
  c.light.sun_color = "#ffe2b8"
  c.light.ambient = 0.45
  c.light.shadow = 0.45
  c.light.sky = "#20222c"

  c.title_screen.logo = { "MY GAME" }
  c.audio.music = { "music/night_patrol.mml" }
  c.title_screen.music = "music/night_patrol.mml"   -- the engine's title's song (unset, the title is silent)

  -- Small pictures for the HUD and the enchantments.
  c.icons.coin = {
    rows = { ".YYY.", "YWYYY", "YYYYY", "YYYYY", ".YYY." },
    colors = { Y = { 232, 186, 64 }, W = { 255, 240, 170 } },
  }
  c.icons.arrow = {
    rows = { "....S", "...S.", "W.S..", ".W...", "W.W.." },
    colors = { S = { 210, 214, 222 }, W = { 230, 220, 190 } },
  }
  local function icon(rows, color) return { rows = rows, colors = { X = color } } end
  c.icons.sharp = icon({ "....X", "...X.", "..X..", "XX...", "XX..." }, { 220, 224, 232 })
  c.icons.swift = icon({ "X.X..", ".X.X.", "..X.X", ".X.X.", "X.X.." }, { 120, 220, 255 })
  c.icons.leech = icon({ "..X..", ".XXX.", "XXXXX", "XXXXX", ".XXX." }, { 210, 40, 60 })
  c.icons.frenzy = icon({ "..X..", ".XX..", ".XXX.", "XXXXX", ".XXX." }, { 255, 130, 40 })
  c.icons.keen = icon({ "..X..", ".XXX.", "X.X.X", "..X..", "..X.." }, { 220, 224, 232 })
  c.icons.plenty = icon({ "X.X.X", "X.X.X", "X.X.X", "XXXXX", ".XXX." }, { 230, 200, 120 })
  c.icons.tough = icon({ "XXXXX", "XXXXX", "XXXXX", ".XXX.", "..X.." }, { 150, 160, 180 })
  c.icons.vital = icon({ ".X.X.", "XXXXX", "XXXXX", ".XXX.", "..X.." }, { 230, 70, 84 })
  c.icons.fleet = icon({ "..XX.", "..X..", "..X..", "XXX..", "XXXX." }, { 120, 220, 140 })
  c.icons.mend = icon({ "..X..", "..X..", "XXXXX", "..X..", "..X.." }, { 120, 230, 120 })
end
