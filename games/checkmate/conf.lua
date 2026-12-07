-- Checkmate: chess puzzles in voxels. Mate the other side in two to five
-- moves, as the puzzles in the papers asked. The puzzles come from the
-- Lichess puzzle database (CC0, puzzles.txt); the board is built in code
-- (main.lua), the pieces come from tools/gen_checkmate.py.

function conf(c)
  c.voxcade = "0.8.0"   -- the Voxcade its files are for (voxcade upgrade brings an older game up to date)
  c.title = "Checkmate"
  c.languages = { "en", "de", "fr" }
  c.world.size = { 512, 376, 56 }   -- a table, the board in its middle: 8 by 8 squares of 20 voxels
  c.player.spawn = { 256, 180 }

  c.camera.pitch = 52
  c.camera.view_width = 392
  c.camera.snap = true
  c.title_screen.at = { 240, 242 }   -- the board right of the menu, under the logo
  c.title_screen.view_width = 376
  c.title_screen.logo = { "CHECK", "MATE" }
  c.title_screen.logo_heights = { 28, 28 }   -- capitals, in UI voxels
  c.title_screen.logo_colors = { "#e8dcc0", "#e8dcc0" }   -- ivory, as the white pieces
  c.title_screen.light_menu = true

  -- A lamp over the table in a dark room.
  c.light.sun = { 0.3, 0.45, -1.0 }
  c.light.sun_color = "#ffe2b8"
  c.light.ambient = 0.5
  c.light.shadow = 0.45
  c.light.sky = "#120d0b"
  c.light.shadow_style = "voxel"
  c.light.model_shading = "edges"
  c.effects.tilt_shift = 0.0

  -- The mouse picks a piece and its square; the keys and a pad move a
  -- cursor over the board.
  c.pointer = "system"
  c.actions = { "choose", "undo", "restart", "hint", "next", "previous" }
  c.keys = {
    choose = { "Space", "Return", "mouse_left" },
    undo = { "Z", "Y", "Backspace" },   -- Z and Y: the key says Z on US and German keyboards alike
    restart = { "R" },
    hint = { "H" },
    next = { "N" },
    previous = { "B" },
  }
  c.pad = {
    choose = { "south" },
    undo = { "east" },
    restart = { "back" },
    hint = { "north" },
    next = { "rightshoulder" },
    previous = { "leftshoulder" },
  }

  -- Points for puzzles solved (main.lua); the high score table to beat.
  c.scored = true
  c.high_scores = {
    { "KAS", 20000 }, { "MOR", 16000 }, { "TAL", 13000 }, { "CAP", 10000 }, { "LAS", 8000 },
    { "FIS", 6000 }, { "PAW", 4000 }, { "ROK", 3000 }, { "BSH", 2000 }, { "KNT", 1000 },
  }

  -- The pieces: the script places and moves them, a taken one bursts.
  for _, side in ipairs({ "white", "black" }) do
    for _, piece in ipairs({ "king", "queen", "rook", "bishop", "knight", "pawn" }) do
      c.things[side .. "_" .. piece] = { model = side .. "_" .. piece .. ".vvx", fixed = true, effect = "burst" }
    end
  end

  c.audio.music = { "music/candlelight_study.mml" }
  c.title_screen.music = "music/candlelight_study.mml"
  c.audio.music_volume = 0.4
end
