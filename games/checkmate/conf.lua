-- Checkmate: chess puzzles in voxels. Mate the other side in two to five
-- moves, as the puzzles in the papers asked. The puzzles come from the
-- Lichess puzzle database (CC0, puzzles.txt); the board is a model the
-- game turns (tools/gen_checkmate_board.py), the pieces come from
-- tools/gen_checkmate.py.

function conf(c)
  c.voxcade = "0.8.0"   -- the Voxcade its files are for (voxcade upgrade brings an older game up to date)
  c.title = "Checkmate"
  c.languages = { "en", "de", "fr" }
  c.world.size = { 448, 448, 72 }   -- black ground, the board in its middle: 8 by 8 squares of 27 voxels
  c.player.spawn = { 224, 224 }

  c.camera.pitch = 62
  c.camera.view_width = 640
  c.camera.snap = false             -- the board turns freely: nothing sits on the grid
  c.camera.rotates = "free"
  -- The player turns the camera round the board's middle: the right mouse
  -- button takes hold of the board and turns it as a turntable (up and
  -- down tips the view), Q and E and the right stick turn it, the wheel,
  -- = and - and the triggers bring it nearer and farther.
  c.camera.orbit = {
    grab = "turn", left = "turn_left", right = "turn_right", speed = 120, stick = "right",
    pitch = { 22, 89 }, zoom = { 0.7, 2.5 }, zoom_in = "zoom_in", zoom_out = "zoom_out",
  }
  c.title_screen.at = { 140, 262 }   -- the board right of the menu, under the logo
  c.title_screen.view_width = 640
  c.title_screen.logo = { "CHECK", "MATE" }
  c.title_screen.logo_heights = { 28, 28 }   -- capitals, in UI voxels
  c.title_screen.logo_colors = { "#e8dcc0", "#e8dcc0" }   -- ivory, as the white pieces
  c.title_screen.light_menu = true

  -- A lamp over the board in a dark room.
  c.light.sun = { 0.3, 0.45, -1.0 }
  c.light.sun_color = "#ffe2b8"
  c.light.ambient = 0.5
  c.light.shadow = 0.45
  c.light.sky = "#08080a"
  c.light.shadow_style = "voxel"
  c.light.model_shading = "edges"
  c.effects.tilt_shift = 0.0

  -- The mouse picks a piece and its square; the keys and a pad move a
  -- cursor over the board.
  c.pointer = "system"
  c.actions = { "choose", "undo", "restart", "hint", "next", "previous", "turn_left", "turn_right", "turn", "zoom_in", "zoom_out" }
  c.keys = {
    choose = { "Space", "Return", "mouse_left" },
    undo = { "Z", "Y", "Backspace" },   -- Z and Y: the key says Z on US and German keyboards alike
    restart = { "R" },
    hint = { "H" },
    next = { "N" },
    previous = { "B" },
    turn_left = { "Q" },
    turn_right = { "E" },
    turn = { "mouse_right" },           -- held, takes hold of the board and turns it (c.camera.orbit)
    zoom_in = { "wheel_up", "=", "PageUp" },
    zoom_out = { "wheel_down", "-", "PageDown" },
  }
  c.pad = {
    choose = { "south" },
    undo = { "east" },
    restart = { "back" },
    hint = { "north" },
    next = { "rightshoulder" },
    previous = { "leftshoulder" },
    zoom_in = { "righttrigger" },       -- the right stick turns the camera (c.camera.orbit)
    zoom_out = { "lefttrigger" },
  }

  -- Points for puzzles solved (main.lua); the high score table to beat.
  c.scored = true
  c.high_scores = {
    { "KAS", 20000 }, { "MOR", 16000 }, { "TAL", 13000 }, { "CAP", 10000 }, { "LAS", 8000 },
    { "FIS", 6000 }, { "PAW", 4000 }, { "ROK", 3000 }, { "BSH", 2000 }, { "KNT", 1000 },
  }

  -- The board and a thing on each of its squares (a mark is drawn there).
  c.things.board = { model = "board.vvx", fixed = true }
  c.things.square = { fixed = true }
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
