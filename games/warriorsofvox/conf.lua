-- Warriors of Vox: an action RPG seen from above across a corner, for one to
-- four, on the RPG kit (c.kit = "rpg"). The heroes set out from their
-- camp in a hollow of the hills (levels/camp.toml): the merchant sells
-- gear for gold, two gates lead to the missions. The crypt under the hill
-- and the ruin over lava are laid anew from the run's seed at every visit
-- (levels/crypt.toml, levels/ruin.toml: pools of the rooms in rooms/);
-- each ends with its lord, and a waygate home opens when the lord falls.
-- Gear to find, wear, enchant and sell (items.lua, loot.lua, enchant.lua,
-- gear.lua, screens.lua, hud.lua); main.lua wires it together.
-- Lengths are voxels (the heroes 32 tall, blocks 16 each way), speeds
-- voxels a second, times ticks (60 a second).
function conf(c)
  c.voxcade = "0.8.0"   -- the Voxcade its files are for
  c.title = "Warriors of Vox"
  c.languages = { "en", "de", "fr" }
  c.kit = "rpg"
  c.players = 4                                          -- up to four, each with START or Return
  c.player.kind = { "hero", "hero2", "hero3", "hero4" }  -- each seat's figure
  -- No score and no table: a hero's progress is kept by saving (the title
  -- offers CONTINUE, the pause menu SAVE and LOAD; main.lua saves on its
  -- own in the last slot whenever the heroes come back to the camp).
  c.saves = { slots = 3, version = 1 }
  c.state.player = {
    hp = 100,                                   -- hit points (gear.lua raises the most with armour)
    lives = 3,                                  -- lives (main.lua counts them)
    gold = 0,                                   -- to spend at the merchant
    xp = 0, level = 1, points = 0,              -- experience, its level, enchant points to spend
  }

  -- The keys. attack and shoot are the heroes' (their gear's weapons);
  -- dodge dodges, interact opens a chest, talks to the merchant, raises a
  -- friend; potion drinks; artifact1 to 3 use the artifacts; bag opens the
  -- bag. In the bag and at the merchant: the arrows (or the mouse) choose,
  -- dodge (or a click) takes, interact or bag (or the right button) goes back.
  c.actions = { "dodge", "interact", "potion", "artifact1", "artifact2", "artifact3", "bag", "click", "back", "turn", "zoom_in", "zoom_out" }
  c.keys = {
    attack = { "Z", "J" }, shoot = { "X", "K" }, dodge = { "Space", "L" }, interact = { "E", "O" },
    potion = { "1", "7" }, artifact1 = { "2", "8" }, artifact2 = { "3", "9" }, artifact3 = { "4", "0" },
    bag = { "Tab", "I" }, click = { "mouse_left" }, back = { "mouse_right" },
    turn = { "mouse_middle" }, zoom_in = { "wheel_up" }, zoom_out = { "wheel_down" },
  }
  c.pad = {
    attack = { "west" }, shoot = { "righttrigger" }, dodge = { "south" }, interact = { "east" },
    potion = { "north" }, artifact1 = { "leftshoulder" }, artifact2 = { "rightshoulder" },
    artifact3 = { "lefttrigger" }, bag = { "back" },
  }
  c.pointer = "system"    -- the mouse points at the bag's slots and the merchant's goods

  -- The levels: blocks 16 each way. The run begins in the camp.
  c.world.blocks = { file = "levels/camp.toml" }
  c.start = "camp"
  c.physics.gravity = 500
  c.physics.max_fall = 300
  c.physics.body_width = 10
  c.physics.step = 3
  c.transition.fade = 0.5

  -- The arrows each bow spends: the kit's bows spend the item of their own
  -- name (gear.lua moves them to a new bow).
  c.items.bow = { model = "quiver.vvx", stack = 99 }
  c.items.recurve = { model = "quiver.vvx", stack = 99 }
  c.items.star_bow = { model = "quiver.vvx", stack = 99 }

  -- The heroes' weapons: what each item of items.lua strikes with. A blow
  -- winds up, strikes, recovers (ticks each); pressed again in time, the
  -- next blow of its chain (combo). animation: how a humanoid figure
  -- moves. model: what it holds while it attacks (in hand_right, or hand_left).
  c.weapons.sword = {
    label = "Short Sword", animation = "slash", model = "weapons/short_sword.vvx",
    reach = 18, cone = 140, damage = 10, windup = 5, strike = 6, recovery = 12, combo = "sword_2", auto = true,
    knockback = 90, stagger = 12, aim_assist = 30, lunge = 50, sound = "swing",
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
  -- The warden's axe, his drop: two great blows.
  c.weapons.warden_axe = { like = "sword", label = "Warden's Axe", animation = "overhead", model = "weapons/axe.vvx",
                           reach = 20, cone = 160, damage = 30, windup = 10, strike = 5, recovery = 18,
                           knockback = 180, stagger = 20, combo = "warden_axe_2" }
  c.weapons.warden_axe_2 = { like = "warden_axe", animation = "sweep", cone = 300, damage = 36, windup = 12,
                             recovery = 24, combo = "" }
  -- The ember lord's blade, his drop: slow and burning.
  c.weapons.magma_blade = { like = "sword", label = "Magma Blade", animation = "slash", model = "weapons/magma_blade.vvx",
                            reach = 24, cone = 150, damage = 26, windup = 9, strike = 5, recovery = 16,
                            knockback = 150, combo = "magma_blade_2" }
  c.weapons.magma_blade_2 = { like = "magma_blade", mirror = true, damage = 30, combo = "magma_blade_3" }
  c.weapons.magma_blade_3 = { like = "magma_blade", animation = "slam", cone = 360, reach = 30, damage = 40,
                              windup = 14, recovery = 26, knockback = 220, combo = "" }
  c.weapons.bow = {
    label = "Hunting Bow", animation = "bow", model = "weapons/hunting_bow.vvx", hand = "left",
    projectile = "arrow", speed = 300, life = 0.8, damage = 10,
    windup = 6, strike = 1, recovery = 6, cooldown = 10, ammo = 99, aim_assist = 20, knockback = 40, sound = "shoot",
  }
  c.weapons.recurve = { like = "bow", label = "Recurve Bow", model = "weapons/recurve_bow.vvx", speed = 360,
                        life = 0.9, damage = 11, cooldown = 6 }
  c.weapons.star_bow = { like = "bow", label = "Starfall Bow", model = "weapons/star_bow.vvx", speed = 380,
                         life = 1.0, damage = 15, pierce = true }
  -- The artifacts that strike (items.lua names them).
  c.weapons.ember_burst = { label = "Ember Orb", animation = "cast", projectile = "ember", speed = 200, life = 0.9,
                            damage = 30, blast = 20, falloff = true, friendly_fire = false, digs = false,
                            windup = 10, strike = 1, recovery = 10, cooldown = 300, aim_assist = 30, sound = "shoot" }
  c.weapons.storm_ring = { label = "Storm Bell", animation = "slam", reach = 40, cone = 360, damage = 18,
                           windup = 10, strike = 4, recovery = 16, cooldown = 480, knockback = 240, stagger = 30,
                           sound = "hit" }

  -- The foes' weapons.
  c.weapons.club = { label = "Club", animation = "overhead", model = "weapons/club.vvx", reach = 14, cone = 100,
                     damage = 10, windup = 20, strike = 4, recovery = 22, cooldown = 30, jitter = 20, knockback = 90,
                     sound = "swing" }
  c.weapons.sling = { label = "Sling", animation = "throw", model = "weapons/sling.vvx", projectile = "stone",
                      speed = 150, life = 1.4, damage = 8, windup = 26, strike = 1, recovery = 20, cooldown = 60,
                      jitter = 40, knockback = 30, sound = "shoot" }
  c.weapons.claws = { label = "Claws", animation = "slash", reach = 14, cone = 120, damage = 13, windup = 16,
                      strike = 4, recovery = 18, cooldown = 24, jitter = 16, knockback = 70, sound = "swing" }
  c.weapons.cinder = { label = "Cinder", animation = "cast", model = "weapons/cinder_staff.vvx", projectile = "ember",
                       speed = 140, life = 1.6, damage = 10, windup = 28, strike = 1, recovery = 22, cooldown = 70,
                       jitter = 40, sound = "shoot" }
  -- The warden's: a sweep, and a slam all round with a long wind-up
  -- (main.lua draws its warning on the floor).
  c.weapons.warden_sweep = { label = "Sweep", animation = "sweep", model = "weapons/hammer.vvx", reach = 26, cone = 150,
                             damage = 12, windup = 28, strike = 5, recovery = 36, cooldown = 70, knockback = 140,
                             stagger = 10, sound = "swing" }
  c.weapons.warden_slam = { like = "warden_sweep", label = "Slam", animation = "slam", reach = 44, cone = 360,
                            damage = 18, windup = 70, strike = 4, recovery = 60, cooldown = 200,
                            knockback = { 200, 80 }, stagger = 14, sound = "hit" }
  -- The ember lord's: a cut, a ring of fire round him (its warning on the
  -- floor too), and bolts of fire thrown from afar.
  c.weapons.lord_cut = { label = "Cut", animation = "slash", model = "weapons/magma_blade.vvx", reach = 30, cone = 140,
                         damage = 13, windup = 28, strike = 5, recovery = 36, cooldown = 70, knockback = 150,
                         stagger = 10, sound = "swing" }
  c.weapons.lord_ring = { like = "lord_cut", label = "Ring of Fire", animation = "slam", reach = 52, cone = 360,
                          damage = 16, windup = 70, recovery = 60, cooldown = 220, knockback = { 210, 90 },
                          stagger = 14, sound = "hit" }
  c.weapons.lord_bolt = { label = "Firebolt", animation = "cast", model = "weapons/magma_blade.vvx", projectile = "ember",
                          speed = 150, life = 1.8, damage = 8, windup = 36, strike = 1, recovery = 24, cooldown = 150,
                          jitter = 30, sound = "shoot" }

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
  c.things.goblin = {
    behavior = "fighter", model = "goblin.vvx", rig = "humanoid", hp = 40, height = 22, width = 10,
    team = "foes", rotates = "free", weapon = "club", speed = 56, sight = 150, lose_sight = 300,
    idle_speed = 14, wander = 30, mass = 1,
    family = "foes", props = { xp = 20, power = 1, loot = "goblin" }, effect = "burst", sound = "hit",
  }
  c.things.slinger = {
    like = "goblin", model = "slinger.vvx", hp = 28, weapon = "sling", speed = 50,
    distance = 90, range = 160,                    -- it keeps its distance and slings from afar
    props = { xp = 25, power = 1, loot = "slinger" },
  }
  c.things.ghoul = {
    like = "goblin", model = "ghoul.vvx", hp = 70, height = 30, width = 12, weapon = "claws", speed = 44,
    sight = 130, mass = 2, props = { xp = 35, power = 2, loot = "ghoul" },
  }
  c.things.imp = {
    like = "goblin", model = "imp.vvx", hp = 34, height = 24, weapon = "cinder", speed = 62,
    distance = 100, range = 170, props = { xp = 35, power = 2, loot = "imp" },
  }
  c.things.warden = {
    behavior = "fighter", model = "warden.vvx", rig = "humanoid", hp = 240, height = 44, width = 16,
    team = "foes", rotates = "free", weapon = { "warden_sweep", "warden_slam" }, speed = 30, sight = 170,
    lose_sight = 500, armor = 10, mass = 4, rotation_speed = 240, immune = { "stagger" },
    family = { "foes", "lords" }, props = { xp = 300, power = 4, loot = "warden" }, effect = "burst", sound = "hit",
  }
  c.things.ember_lord = {
    like = "warden", model = "ember_lord.vvx", hp = 300, weapon = { "lord_cut", "lord_ring", "lord_bolt" },
    speed = 34, armor = 10, range = 200, props = { xp = 400, power = 5, loot = "ember_lord" },
  }

  c.things.arrow = { behavior = "projectile", model = "arrow.vvx", rotates = "free" }
  c.things.stone = { behavior = "projectile", model = "stone.vvx" }
  c.things.ember = { behavior = "projectile", model = "ember.vvx" }

  -- What lies about: main.lua says what each gives (on_touch). A loot
  -- pickup carries its item in its state; main.lua draws the item.
  c.things.coin = { behavior = "pickup", model = "coin.vvx", reach = 10, spin = 180, magnet = 40, props = { gold = 5 },
                    sound = "pickup" }
  c.things.quiver = { behavior = "pickup", model = "quiver.vvx", reach = 10, magnet = 0, sound = "pickup" }
  c.things.loot = { behavior = "pickup", model = "glint.vvx", reach = 12, magnet = 0, bob = 0, sound = "pickup" }

  -- The things main.lua opens and draws: chests, the merchant and his
  -- stall, the camp fire, the camp's gates to the missions and a
  -- mission's waygate home.
  c.things.chest = { model = "decor/chest.vvx", fixed = true, solid = true, reach = 22, props = { power = 2 } }
  c.things.merchant = { model = "merchant.vvx", rig = "humanoid", fixed = true, reach = 30 }
  c.things.stall = { model = "camp/stall.vvx", fixed = true, solid = true }
  -- Its sparks: the engine sends them as long as the fire stands.
  c.things.campfire = { model = "decor/campfire.vvx", fixed = true, frames = { idle = { first = 0, last = 3, fps = 9 } },
                        particles = { rate = 18, at = { 0, 0, 3 }, colors = { "#ffd070", "#ff9a3a", "#ff6a24" }, speed = 7, rise = 20,
                                      spread = 4, gravity = -0.03, life = 1.5, glow = 1 } }
  -- (The gate is the portcullis in the arch, which is the level's own
  -- voxels: its body fits the opening under the arch, or it would stand
  -- in the stone and be lifted onto the wall.)
  c.things.gate = { model = "decor/gate.vvx", fixed = true, width = 20, height = 12, reach = 24, props = { to = "" },
                    names = { to = "level" } }
  c.things.waygate = { model = "decor/waygate.vvx", fixed = true, reach = 26 }

  -- Seen from above across a corner, the camera holding the heroes together.
  c.camera.pitch = 50
  c.camera.yaw = 45
  c.camera.fov = 35
  c.camera.view_at_least = { 320, 200 }
  c.camera.stop_at_edges = false
  c.camera.hold = { 280, 170 }     -- how far apart the players can get: across, deep
  -- The middle mouse button takes hold of the ground and turns the view
  -- round the heroes; the wheel brings it nearer and farther.
  c.camera.orbit = { grab = "turn", zoom = { 0.5, 1 }, zoom_in = "zoom_in", zoom_out = "zoom_out" }

  -- Underground: dark, the torches and braziers the light (the rooms'
  -- pieces), a thin fog their beams show in (thin: the beams cost a small
  -- GPU much). The camp's own night is in its file ([light]).
  c.light.sun = { 0.3, 0.5, -1.0 }
  c.light.sun_color = "#5a6280"
  c.light.ambient = 0.36
  c.light.shadow = 0.42
  c.light.sky = "#07060a"
  c.light.shadow_style = "voxel"
  c.light.fog_density = 0.003
  c.light.fog_color = "#10131a"
  c.light.fog_glow = 2
  c.light.model_shading = "edges"

  c.title_screen.logo = { "WARRIORS", "OF VOX" }
  c.title_screen.at = { 205, 150 }               -- the camp's fire, the heroes round it
  c.title_screen.view_width = 300
  c.title_screen.props = {
    { model = "hero.vvx", at = { 186, 118 }, rotation = 90 },
    { model = "hero3.vvx", at = { 230, 112 }, rotation = 270 },
    { model = "hero2.vvx", at = { 206, 150 }, rotation = 180 },
  }
  c.title_screen.logo_heights = { 26, 26 }   -- capitals, in UI voxels
  c.title_screen.logo_colors = { "#e0b85a", "#e0b85a" }
  c.title_screen.light_menu = true
  c.audio.music = { "music/night_patrol.mml" }
  c.title_screen.music = "music/night_patrol.mml"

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
