-- The game's settings. The engine reads this file first.
-- Lengths are in voxels, speeds in voxels a second.
-- Save while the game runs and most settings change at once; the kit,
-- the level and the player change after a restart (F5).
function conf(c)
  c.voxcade = "0.7.5"   -- the Voxcade version these files are for
  c.title = "My Game"   -- the game's name
  c.kit = "platformer"  -- the jump & run kit: it runs, jumps and climbs the hero

  -- The room: levels/01_room.toml, built of blocks 10 voxels each way.
  c.world.blocks = { file = "levels/01_room.toml" }
  c.physics.gravity = 400   -- how strongly things are pulled down
  c.physics.max_fall = 250  -- the fastest anything falls

  -- Kinds of things. The level sets things of these kinds down.
  -- behavior says what the kit does with them by itself.
  -- model is the file it looks like.

  -- The hero: the kit moves it with the keys.
  c.things.hero = {
    behavior = "hero", model = "hero.vvx", height = 14,
    speed = 60,   -- how fast it runs
    jump = 22,    -- how high it jumps
    grab = 6,     -- how far above its head it catches a ledge
    climb = 40,   -- how fast it climbs a ladder
    -- which pictures of hero.vvx it shows, first to last, for what it does
    frames = { idle = { 0, 1 }, run = { 2, 5 }, jump = { 6, 6 }, fall = { 7, 7 },
               hang = { 8, 8 }, pull = { first = 9, last = 11, loop = false }, climb = { 12, 13 } },
  }

  -- A slime: it walks to and fro and turns at walls and edges.
  c.things.slime = { behavior = "walker", model = "slime.vvx", width = 8, height = 7, speed = 25,
                     sound = "stomp",     -- heard when it is beaten
                     effect = "burst",    -- it bursts into voxels
                     frames = { walk = { 0, 1 } }, fps = 4 }

  -- A gem: it floats where it is put and spins.
  c.things.gem = { behavior = "pickup", model = "gem.vvx", width = 6, height = 7,
                   spin = 120,          -- degrees a second
                   sound = "pickup" }   -- heard when it is taken

  -- The door: it stands on the floor, shut or open.
  c.things.door = { behavior = "prop", stands = true, model = "door.vvx", width = 8, height = 20,
                    frames = { shut = { 0, 0 }, open = { 1, 1 } } }

  -- The song main.lua plays, and how loud.
  c.audio.music = { "music/under_the_dunes.mml" }
  c.audio.music_volume = 0.4

  -- The camera: a little from above, the whole room in view.
  c.camera.pitch = 10
  c.camera.fov = 40
  c.camera.view_width = 220
  c.camera.stop_at_edges = true

  -- The light: a soft evening.
  c.light.sun = { 0.3, 0.45, -1.0 }
  c.light.ambient = 0.55
  c.light.sky = "#10101a"
  c.light.shadow_style = "voxel"

  -- Small pictures for the hearts on the screen. Each letter is a
  -- color; a dot is empty.
  c.icons.heart = {
    rows = { ".RR.RR.", "RWRRRRR", "RRRRRRR", ".RRRRR.", "..RRR..", "...R..." },
    colors = { R = { 214, 36, 44 }, W = { 255, 176, 170 } },
  }
  c.icons.empty_heart = {
    rows = { ".KK.KK.", "K..K..K", "K.....K", ".K...K.", "..K.K..", "...K..." },
    colors = { K = { 96, 70, 64 } },
  }
end
