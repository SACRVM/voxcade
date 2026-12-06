-- The game's settings: an action RPG seen from above, made with the RPG
-- kit. A room main.lua builds, goblins that close in, a slinger that
-- keeps its distance, a chest. One to four can play: the others join with
-- START on a gamepad or Return on the keyboard.
-- Save while the game runs and most settings change at once. The kit,
-- the players and where they start change after a restart (F5).
-- Lengths are in voxels (the heroes are 16 tall). Speeds are in voxels
-- per second, times in ticks (60 a second).

function conf(c)
  c.voxcade = "0.8.0"   -- the Voxcade version these files are for
  c.title = "My Game"
  c.kit = "rpg"
  c.players = 4                                   -- up to four players
  c.player.kind = { "hero", "hero2", "hero3", "hero4" }  -- each player's figure (see c.things below)
  c.player.spawn = { 60, 40 }                     -- where the heroes start: x, y on the ground
  c.scored = true                                 -- gold is the score: keep a high score table
  c.state.player = {                              -- each player at the start:
    hp = 100,                                     -- hit points (main.lua's MAX_HP)
    lives = 3,                                    -- lives (main.lua counts them)
    inventory = { bow = 15 },                     -- arrows for the bow
  }

  -- The keys: attack and shoot are the heroes' (their attacks below),
  -- dodge dodges, interact opens a chest, raises a friend, drinks.
  c.actions = { "dodge", "interact" }
  c.keys = { attack = { "Z", "J" }, shoot = { "X", "K" }, dodge = { "Space", "L" }, interact = { "E", "C" } }
  c.pad = { attack = { "west" }, shoot = { "north" }, dodge = { "south" }, interact = { "east" } }

  -- What the inventory holds: arrows (the item of the bow's name) and potions.
  c.items.bow = { stack = 40 }
  c.items.potion = { model = "potion.vvx", stack = 3 }

  -- The weapons. A blow winds up, strikes, recovers (ticks each).
  -- Pressed again in time, the next blow of its chain (combo).
  c.weapons.sword = {
    label = "Sword",
    reach = 9,                 -- it hits this far in front ...
    cone = 120,                -- ... within this many degrees of the way the hero faces
    damage = 10,
    windup = 4, strike = 4, recovery = 10,
    combo = "sword_2",         -- the next blow when pressed again
    knockback = 70,            -- how hard a hit throws back
    aim_assist = 30,           -- it turns to an enemy this many degrees off
    lunge = 30,                -- a step forward while it strikes
    sound = "swing",
  }
  c.weapons.sword_2 = { like = "sword", damage = 14, cone = 200, recovery = 18, knockback = 140, combo = "" }
  c.weapons.bow = {
    label = "Bow",
    projectile = "arrow",      -- what flies (a kind below)
    speed = 220, life = 0.8,   -- voxels per second, seconds
    damage = 8,
    windup = 6, strike = 1, recovery = 6, cooldown = 10,
    ammo = 40,                 -- it spends the arrows in the inventory (the item bow)
    aim_assist = 20,
    sound = "shoot",
  }
  c.weapons.club = { label = "Club", reach = 8, cone = 100, damage = 12, windup = 20, strike = 4, recovery = 24,
                     cooldown = 30, jitter = 20, knockback = 90, sound = "swing" }
  c.weapons.sling = { label = "Sling", projectile = "stone", speed = 130, life = 1.4, damage = 9, windup = 26,
                      strike = 1, recovery = 20, cooldown = 60, jitter = 40, sound = "shoot" }

  -- The world is built in code (main.lua's on_level_start). Its size:
  c.world.size = { 240, 200, 32 }
  c.world.bedrock = true
  c.physics.gravity = 400
  c.physics.body_width = 6

  -- The heroes: the keys move them, the kit fights for them.
  c.things.hero = {
    behavior = "hero", model = "hero.vvx", hp = 100, height = 16, team = "player", rotates = "free",
    attacks = { attack = "sword", shoot = "bow" },   -- each key's weapon
    speed = 64, dodge_speed = 160, dodge_time = 16,
    frames = { idle = { 0, 0 }, walk = { first = 1, last = 2, stride = 6 }, windup = { 3, 3 }, strike = { 4, 4 },
               recovery = { 4, 4 }, dodge = { 5, 5 }, downed = { 6, 6 } },
  }
  c.things.hero2 = { like = "hero", model = "hero2.vvx" }
  c.things.hero3 = { like = "hero" }
  c.things.hero4 = { like = "hero2" }

  -- The enemies: they wake on a hero in sight, find their way to it and
  -- attack within reach. What one is worth is main.lua's (props).
  c.things.goblin = {
    behavior = "fighter", model = "goblin.vvx", hp = 30, height = 13, team = "enemies", rotates = "free",
    weapon = "club", speed = 38, sight = 90, idle_speed = 10,
    family = "enemies", props = { worth = 20 }, effect = "burst", sound = "hit",
    frames = { idle = { 0, 0 }, walk = { first = 1, last = 2, stride = 5 }, windup = { 3, 3 }, strike = { 4, 4 },
               recovery = { 4, 4 }, stagger = { 5, 5 } },
  }
  c.things.slinger = { like = "goblin", model = "slinger.vvx", hp = 20, weapon = "sling",
                       distance = 60, range = 110, props = { worth = 30 } }   -- it keeps its distance

  c.things.arrow = { behavior = "projectile", model = "arrow.vvx", rotates = "free" }
  c.things.stone = { behavior = "projectile", model = "stone.vvx" }
  c.things.coin = { behavior = "pickup", model = "coin.vvx", reach = 6, spin = 180, props = { gold = 10 }, sound = "pickup" }
  c.things.potion = { behavior = "pickup", model = "potion.vvx", reach = 6, magnet = 0, sound = "pickup" }
  c.things.chest = { model = "chest.vvx", fixed = true, solid = true, reach = 12 }   -- main.lua opens it

  c.camera.pitch = 55
  c.camera.view_width = 240
  c.camera.stop_at_edges = true
  c.camera.hold = { 200, 120 }     -- how far apart the players can get: across, deep

  c.title_screen.logo = { "MY GAME" }
  c.audio.music = { "music/night_patrol.mml" }
  c.title_screen.music = "music/night_patrol.mml"   -- the engine's title's song (unset, the title is silent)

  c.icons.coin = {
    rows = { ".YYY.", "YWYYY", "YYYYY", "YYYYY", ".YYY." },
    colors = { Y = { 232, 186, 64 }, W = { 255, 240, 170 } },
  }
end
