-- Checkmate: chess puzzles in voxels. Each puzzle begins with the other
-- side's move, then the player mates in two to five: the moves are the
-- puzzle's (Lichess's database, puzzles.txt), the other side answering as
-- the puzzle says; a move that is not the puzzle's slides back and counts
-- as a miss, and on the last move any mate counts. The rules of chess are
-- here in full (castling, en passant, promotion), so the board takes only
-- legal moves and knows a mate when it sees one.
--
-- What the run remembers (the puzzle played, those solved) lives in
-- world.state, the score in player.state, the puzzle being played (the
-- position, the pieces on their squares, what is moving, the misses and
-- hints) in level.state. A puzzle solved scores once in a run: 500 and
-- 250 a move to mate, less 250 a miss and 150 a hint, 100 at least.

local TILE = 20                    -- voxels a square
local BX, BY = 176, 100              -- the board's south-west corner in the world
local TABLE_TOP = 2                -- the table's top voxel
local SQUARE_TOP = 4               -- the squares' top voxel; pieces stand above it
local RIM = 10                     -- the frame round the squares
local GLIDE = 16                   -- ticks a move glides
local HOP = { knight = 26 }        -- how high a piece lifts as it glides (voxels)
local LIFT = 3
local INTRO = 40                   -- ticks before the other side's first move
local WAIT = 14                    -- ticks the other side thinks
local SOLVED = 200                 -- ticks the mate shows before the next puzzle
local TOPPLE = 30                 -- ticks the mated king takes to fall
local KING_DROP = 11              -- how far it sinks as it lies down: half its height less half its width
local SAID = 120                   -- ticks a word shows
local REPEAT_FIRST, REPEAT_AGAIN = 14, 5

local LIGHT = { "#e2cea3", "#dfca9f", "#e5d1a7" }   -- maple
local DARK = { "#80542f", "#7c512d", "#845731" }    -- walnut
local FRAME = { "#4a2f1d", "#452b1a", "#4f331f" }
local INLAY = "#c9a46a"
local TABLE = { "#5b3a24", "#56371f", "#603e27", "#523420" }

local NAMES = { k = "king", q = "queen", r = "rook", b = "bishop", n = "knight", p = "pawn" }

-- Words the game says, in the languages it speaks (c.languages).
local WORDS = {
  de = {
    PUZZLE = "RÄTSEL", ["MATE IN"] = "MATT IN", ["WHITE TO MOVE"] = "WEISS ZIEHT",
    ["BLACK TO MOVE"] = "SCHWARZ ZIEHT", MISSES = "FEHLER", HINTS = "TIPPS", SCORE = "PUNKTE",
    ["NO MATE THAT WAY"] = "SO KEIN MATT", ["CHECKMATE!"] = "SCHACHMATT!", CHECK = "SCHACH",
    PICK = "WÄHLEN", UNDO = "ZURÜCK", RESTART = "NEU", HINT = "TIPP", PUZZLES = "RÄTSEL",
    ["SOLVE IT FIRST"] = "ERST LÖSEN", ["FROM LICHESS.ORG, CC0"] = "VON LICHESS.ORG, CC0",
  },
  fr = {
    PUZZLE = "PROBLÈME", ["MATE IN"] = "MAT EN", ["WHITE TO MOVE"] = "LES BLANCS JOUENT",
    ["BLACK TO MOVE"] = "LES NOIRS JOUENT", MISSES = "ERREURS", HINTS = "INDICES", SCORE = "SCORE",
    ["NO MATE THAT WAY"] = "PAS DE MAT AINSI", ["CHECKMATE!"] = "ÉCHEC ET MAT !", CHECK = "ÉCHEC",
    PICK = "CHOISIR", UNDO = "ANNULER", RESTART = "RECOMMENCER", HINT = "INDICE", PUZZLES = "PROBLÈMES",
    ["SOLVE IT FIRST"] = "RÉSOLVEZ-LE D'ABORD", ["FROM LICHESS.ORG, CC0"] = "DE LICHESS.ORG, CC0",
  },
}

local function say(text)
  local own = WORDS[world.language]
  return own and own[text] or text
end

-- The puzzles: "id;rating;mate in;fen;moves" a line, # a comment.
local PUZZLES = {}
for line in (world:read("puzzles.txt") .. "\n"):gmatch("([^\n]*)\n") do
  if line ~= "" and line:sub(1, 1) ~= "#" then
    local id, rating, mate, fen, moves = line:match("^([^;]+);(%d+);(%d+);([^;]+);(.+)$")
    local list = {}
    for m in moves:gmatch("%S+") do list[#list + 1] = m end
    PUZZLES[#PUZZLES + 1] = { id = id, rating = tonumber(rating), mate = tonumber(mate), fen = fen, moves = list }
  end
end

-- Squares are 1 to 64: a1 1, h1 8, a8 57; file and rank from 0.
local function square(f, r)
  if f >= 0 and f < 8 and r >= 0 and r < 8 then return r * 8 + f + 1 end
end

local function file_of(sq) return (sq - 1) % 8 end
local function rank_of(sq) return (sq - 1) // 8 end

local function name_of(sq)
  return string.char(97 + file_of(sq)) .. tostring(rank_of(sq) + 1)
end

local function parse_square(text)
  return square(text:byte(1) - 97, text:byte(2) - 49)
end

local function side_of(p)
  if p == "." then return nil end
  return p == p:upper() and "w" or "b"
end

local function other(side) return side == "w" and "b" or "w" end

-- A position: board (64 pieces, "." empty; upper case white), turn,
-- castling rights ("KQkq" or less, "" none) and the square en passant
-- takes on (0 none).
local function parse_fen(fen)
  local placement, turn, castle, ep = fen:match("^(%S+) (%S+) (%S+) (%S+)")
  local board = {}
  for i = 1, 64 do board[i] = "." end
  local r, f = 7, 0
  for ch in placement:gmatch(".") do
    if ch == "/" then
      r, f = r - 1, 0
    elseif ch:match("%d") then
      f = f + tonumber(ch)
    else
      board[square(f, r)] = ch
      f = f + 1
    end
  end
  return { board = board, turn = turn, castle = castle == "-" and "" or castle, ep = ep == "-" and 0 or parse_square(ep) }
end

local function copy(P)
  local board = {}
  for i = 1, 64 do board[i] = P.board[i] end
  return { board = board, turn = P.turn, castle = P.castle, ep = P.ep }
end

local KNIGHT = { { 1, 2 }, { 2, 1 }, { -1, 2 }, { -2, 1 }, { 1, -2 }, { 2, -1 }, { -1, -2 }, { -2, -1 } }
local KING = { { 1, 0 }, { -1, 0 }, { 0, 1 }, { 0, -1 }, { 1, 1 }, { 1, -1 }, { -1, 1 }, { -1, -1 } }
local STRAIGHT = { { 1, 0 }, { -1, 0 }, { 0, 1 }, { 0, -1 } }
local DIAGONAL = { { 1, 1 }, { 1, -1 }, { -1, 1 }, { -1, -1 } }

-- Is square sq attacked by side by?
local function attacked(board, sq, by)
  local f, r = file_of(sq), rank_of(sq)
  local white = by == "w"
  local function is(s, kind)
    local p = board[s]
    return p ~= "." and side_of(p) == by and p:lower() == kind
  end
  local back = white and -1 or 1
  for _, df in ipairs({ -1, 1 }) do
    local s = square(f + df, r + back)
    if s and is(s, "p") then return true end
  end
  for _, d in ipairs(KNIGHT) do
    local s = square(f + d[1], r + d[2])
    if s and is(s, "n") then return true end
  end
  for _, d in ipairs(KING) do
    local s = square(f + d[1], r + d[2])
    if s and is(s, "k") then return true end
  end
  for _, set in ipairs({ { STRAIGHT, "r" }, { DIAGONAL, "b" } }) do
    for _, d in ipairs(set[1]) do
      local x, y = f + d[1], r + d[2]
      while true do
        local s = square(x, y)
        if not s then break end
        local p = board[s]
        if p ~= "." then
          if side_of(p) == by and (p:lower() == set[2] or p:lower() == "q") then return true end
          break
        end
        x, y = x + d[1], y + d[2]
      end
    end
  end
  return false
end

local function king_square(board, side)
  local k = side == "w" and "K" or "k"
  for i = 1, 64 do
    if board[i] == k then return i end
  end
end

local function in_check(P, side)
  local k = king_square(P.board, side)
  return k ~= nil and attacked(P.board, k, other(side))
end

-- The moves of the side to move as the pieces go, its own king's safety
-- not yet asked: { from, to, promo, castle (the rook's from and to), ep
-- (the square of the pawn taken) }.
local function pseudo_moves(P)
  local moves, board, side = {}, P.board, P.turn
  local function add(from, to, extra)
    local m = { from = from, to = to }
    if extra then
      for k, v in pairs(extra) do m[k] = v end
    end
    moves[#moves + 1] = m
  end
  for from = 1, 64 do
    local p = board[from]
    if p ~= "." and side_of(p) == side then
      local kind, f, r = p:lower(), file_of(from), rank_of(from)
      if kind == "p" then
        local dir, start, last = side == "w" and 1 or -1, side == "w" and 1 or 6, side == "w" and 7 or 0
        local function pawn_to(to, extra)
          if rank_of(to) == last then
            for _, q in ipairs({ "q", "r", "b", "n" }) do
              local e = { promo = q }
              if extra then for k, v in pairs(extra) do e[k] = v end end
              add(from, to, e)
            end
          else
            add(from, to, extra)
          end
        end
        local one = square(f, r + dir)
        if one and board[one] == "." then
          pawn_to(one)
          local two = square(f, r + 2 * dir)
          if r == start and board[two] == "." then add(from, two) end
        end
        for _, df in ipairs({ -1, 1 }) do
          local to = square(f + df, r + dir)
          if to then
            if board[to] ~= "." and side_of(board[to]) ~= side then
              pawn_to(to)
            elseif to == P.ep then
              add(from, to, { ep = square(f + df, r) })
            end
          end
        end
      elseif kind == "n" or kind == "k" then
        for _, d in ipairs(kind == "n" and KNIGHT or KING) do
          local to = square(f + d[1], r + d[2])
          if to and (board[to] == "." or side_of(board[to]) ~= side) then add(from, to) end
        end
        if kind == "k" then
          local home = side == "w" and 0 or 7
          local rights = side == "w" and { "K", "Q" } or { "k", "q" }
          if r == home and f == 4 and not attacked(board, from, other(side)) then
            if P.castle:find(rights[1], 1, true) and board[square(5, home)] == "." and board[square(6, home)] == "."
                and not attacked(board, square(5, home), other(side)) then
              add(from, square(6, home), { castle = { square(7, home), square(5, home) } })
            end
            if P.castle:find(rights[2], 1, true) and board[square(3, home)] == "." and board[square(2, home)] == "."
                and board[square(1, home)] == "." and not attacked(board, square(3, home), other(side)) then
              add(from, square(2, home), { castle = { square(0, home), square(3, home) } })
            end
          end
        end
      else
        local ways = kind == "r" and STRAIGHT or kind == "b" and DIAGONAL or KING
        for _, d in ipairs(ways) do
          local x, y = f + d[1], r + d[2]
          while true do
            local to = square(x, y)
            if not to then break end
            if board[to] == "." then
              add(from, to)
            else
              if side_of(board[to]) ~= side then add(from, to) end
              break
            end
            x, y = x + d[1], y + d[2]
          end
        end
      end
    end
  end
  return moves
end

-- The position after a move.
local function play(P, m)
  local N = copy(P)
  local b = N.board
  local p = b[m.from]
  b[m.to], b[m.from] = p, "."
  if m.ep then b[m.ep] = "." end
  if m.promo then b[m.to] = side_of(p) == "w" and m.promo:upper() or m.promo end
  if m.castle then
    b[m.castle[2]], b[m.castle[1]] = b[m.castle[1]], "."
  end
  N.ep = 0
  if p:lower() == "p" and math.abs(rank_of(m.to) - rank_of(m.from)) == 2 then
    N.ep = (m.from + m.to) // 2
  end
  -- Castling rights go with a king or a rook that moves or is taken.
  local lose = { [5] = "KQ", [61] = "kq", [1] = "Q", [8] = "K", [57] = "q", [64] = "k" }
  for _, s in ipairs({ m.from, m.to }) do
    for ch in (lose[s] or ""):gmatch(".") do
      N.castle = N.castle:gsub(ch, "")
    end
  end
  N.turn = other(P.turn)
  return N
end

local function legal_moves(P)
  local out = {}
  for _, m in ipairs(pseudo_moves(P)) do
    if not in_check(play(P, m), P.turn) then out[#out + 1] = m end
  end
  return out
end

local function mated(P)
  return in_check(P, P.turn) and #legal_moves(P) == 0
end

-- A move of its own: the state holds no table twice.
local function copy_move(m)
  local c = { from = m.from, to = m.to, promo = m.promo, ep = m.ep }
  if m.castle then c.castle = { m.castle[1], m.castle[2] } end
  return c
end

local function uci(m)
  return name_of(m.from) .. name_of(m.to) .. (m.promo or "")
end

-- The legal move a UCI text names.
local function find_move(P, text)
  for _, m in ipairs(legal_moves(P)) do
    if uci(m) == text then return m end
  end
end

-- The board on the screen: the player's side at the bottom.
local function screen_of(sq, flip)
  local f, r = file_of(sq), rank_of(sq)
  if flip then return 7 - f, 7 - r end
  return f, r
end

local function square_at_screen(sf, sr, flip)
  if flip then return square(7 - sf, 7 - sr) end
  return square(sf, sr)
end

-- The middle of a square in the world.
local function middle(sq, flip)
  local sf, sr = screen_of(sq, flip)
  return BX + sf * TILE + TILE / 2, BY + sr * TILE + TILE / 2
end

-- A speck for a voxel, the same every time.
local function speck(x, y, z)
  local h = (x * 374761393 + y * 668265263 + z * 1274126177) & 0x7fffffff
  h = ((h ~ (h >> 13)) * 1274126177) & 0x7fffffff
  return h ~ (h >> 16)
end

local function grain(set, x, y, z, along)
  -- Wood: the grain runs along one axis, a few tones in streaks.
  local streak = along == "x" and speck(0, y, z) or speck(x, 0, z)
  local s = (streak + speck(x // 5, y // 5, z)) % 7
  return set[s % #set + 1]
end

-- Small figures in the frame's wood: letters and digits of 3 by 5.
local GLYPHS = {
  a = { "010", "101", "111", "101", "101" }, b = { "110", "101", "110", "101", "110" },
  c = { "011", "100", "100", "100", "011" }, d = { "110", "101", "101", "101", "110" },
  e = { "111", "100", "110", "100", "111" }, f = { "111", "100", "110", "100", "100" },
  g = { "011", "100", "101", "101", "011" }, h = { "101", "101", "111", "101", "101" },
  ["1"] = { "010", "110", "010", "010", "111" }, ["2"] = { "110", "001", "010", "100", "111" },
  ["3"] = { "110", "001", "010", "001", "110" }, ["4"] = { "101", "101", "111", "001", "001" },
  ["5"] = { "111", "100", "110", "001", "110" }, ["6"] = { "011", "100", "110", "101", "010" },
  ["7"] = { "111", "001", "010", "010", "010" }, ["8"] = { "010", "101", "010", "101", "010" },
}

local function inlay(ch, x, y, z)
  -- x, y the glyph's bottom-left, read from the south.
  -- (Each of the figure's points two voxels square.)
  for row, bits in ipairs(GLYPHS[ch]) do
    for col = 1, 3 do
      if bits:sub(col, col) == "1" then
        local gx, gy = x + (col - 1) * 2, y + (5 - row) * 2
        level:fill(gx, gy, z, gx + 1, gy + 1, z, INLAY)
      end
    end
  end
end

local function build_table()
  local size = level.size
  for x = 0, size.x - 1 do
    for y = 0, size.y - 1 do
      level:set_voxel(x, y, TABLE_TOP, grain(TABLE, x, y // 16, TABLE_TOP, "x"))
    end
  end
  level:fill(0, 0, 0, size.x - 1, size.y - 1, TABLE_TOP - 1, TABLE[1])
end

-- The board: its frame with the files and ranks inlaid as the player
-- sees them, and the squares.
local function build_board(flip)
  local x0, y0, x1, y1 = BX - RIM, BY - RIM, BX + 8 * TILE + RIM - 1, BY + 8 * TILE + RIM - 1
  for x = x0, x1 do
    for y = y0, y1 do
      for z = TABLE_TOP + 1, SQUARE_TOP do
        local along = (y < BY or y >= BY + 8 * TILE) and "x" or "y"
        level:set_voxel(x, y, z, grain(FRAME, x, y, z, along))
      end
    end
  end
  for sf = 0, 7 do
    for sr = 0, 7 do
      local sq = square_at_screen(sf, sr, flip)
      local dark = (file_of(sq) + rank_of(sq)) % 2 == 0
      local set = dark and DARK or LIGHT
      local x, y = BX + sf * TILE, BY + sr * TILE
      for lx = 0, TILE - 1 do
        for ly = 0, TILE - 1 do
          level:set_voxel(x + lx, y + ly, SQUARE_TOP, grain(set, x + lx, y + ly, sf * 8 + sr, (sf + sr) % 2 == 0 and "x" or "y"))
        end
      end
    end
  end
  for i = 0, 7 do
    local files = flip and string.char(104 - i) or string.char(97 + i)
    local ranks = flip and tostring(8 - i) or tostring(i + 1)
    inlay(files, BX + i * TILE + 7, BY - RIM, SQUARE_TOP)
    inlay(ranks, BX - RIM + 2, BY + i * TILE + 5, SQUARE_TOP)
  end
end

local function kind_of(p)
  return (side_of(p) == "w" and "white_" or "black_") .. NAMES[p:lower()]
end

-- Puts every piece of the position on the board, as things.
local function set_pieces(s)
  for _, t in ipairs(level:things()) do
    t:remove()
  end
  s.pieces = {}
  for sq = 1, 64 do
    local p = s.pos.board[sq]
    if p ~= "." then
      local x, y = middle(sq, s.flip)
      local way = (side_of(p) == "w") == not s.flip and { x = 0, y = 1 } or { x = 0, y = -1 }
      s.pieces[sq] = level:spawn(kind_of(p), x, y, { z = SQUARE_TOP + 1, facing = way })
    end
  end
end

local function legal_list(s)
  s.legal = legal_moves(s.pos)
end

-- Starts puzzle n: the board laid as the player sees it, the position set,
-- the other side's first move waiting.
local function start(n)
  local s = level.state
  local P = PUZZLES[n]
  world.state.puzzle = n
  s.pos = parse_fen(P.fen)
  s.player = other(s.pos.turn)
  s.flip = s.player == "b"
  build_board(s.flip)
  set_pieces(s)
  s.ply = 1                 -- the next move of the puzzle's line
  s.phase, s.wait = "intro", INTRO
  s.chosen, s.hint, s.misses, s.hints = nil, 0, 0, 0
  s.anim, s.word, s.word_left, s.last = nil, nil, 0, nil
  s.history, s.legal, s.toppled = {}, {}, nil
  s.cursor = s.cursor or { 4, 1 }
  level.camera:look_at(BX + 4 * TILE - 56, BY + 4 * TILE - 6)
end

local function tell(s, text)
  s.word, s.word_left = text, SAID
end

-- A move set gliding: the piece (and a castling rook) from square to
-- square; what it takes goes as it lands. After it, s.after says what
-- comes: "answer" (the other side), "turn" (the player's), "solved".
local function glide(s, m, after)
  local p = s.pos.board[m.from]
  local list = { { thing = s.pieces[m.from], from = m.from, to = m.to, hop = HOP[NAMES[p:lower()]] or LIFT } }
  if m.castle then
    list[2] = { thing = s.pieces[m.castle[1]], from = m.castle[1], to = m.castle[2], hop = LIFT }
  end
  s.anim = { list = list, t = 0, move = copy_move(m), after = after }
  s.phase = "anim"
end

-- A move that is not the puzzle's: out and back again.
local function slide_back(s, m)
  local p = s.pos.board[m.from]
  s.anim = { list = { { thing = s.pieces[m.from], from = m.from, to = m.to, hop = HOP[NAMES[p:lower()]] or LIFT, back = true } }, t = 0 }
  s.phase = "anim"
end

-- The move lands: the board takes it, the things follow.
local function land(s, m)
  local taken = m.ep or (s.pos.board[m.to] ~= "." and m.to) or nil
  if taken then
    s.pieces[taken]:remove()
    s.pieces[taken] = nil
  end
  local moving = s.pieces[m.from]
  s.pieces[m.from] = nil
  s.pieces[m.to] = moving
  if m.castle then
    s.pieces[m.castle[2]], s.pieces[m.castle[1]] = s.pieces[m.castle[1]], nil
  end
  local side = side_of(s.pos.board[m.from])
  s.pos = play(s.pos, m)
  if m.promo then
    moving:remove()
    local x, y = middle(m.to, s.flip)
    local way = (side == "w") == not s.flip and { x = 0, y = 1 } or { x = 0, y = -1 }
    s.pieces[m.to] = level:spawn(kind_of(s.pos.board[m.to]), x, y, { z = SQUARE_TOP + 1, facing = way })
  end
  for _, part in ipairs(s.anim.list) do
    local x, y = middle(part.to, s.flip)
    s.pieces[part.to]:place(x, y, SQUARE_TOP + 1)
  end
  s.last = { m.from, m.to }
  if taken then
    level:sound("capture", s.pieces[m.to])
  else
    level:sound("move", s.pieces[m.to])
  end
  if in_check(s.pos, s.pos.turn) and not mated(s.pos) then
    level:sound("check", s.pieces[m.to], 0.8)
  end
end

local function score(s)
  local done = world.state.done
  local n = world.state.puzzle
  if done[n] then return end
  done[n] = true
  world.state.best = math.max(world.state.best, n)
  local mate = PUZZLES[n].mate
  local points = 500 + 250 * mate - 250 * s.misses - 150 * s.hints
  player.state.score = player.state.score + math.max(100, points)
end

local function begin_turn(s)
  s.phase = "turn"
  s.chosen, s.hint = nil, 0
  legal_list(s)
  s.history[#s.history + 1] = { pos = copy(s.pos), ply = s.ply, last = s.last and { s.last[1], s.last[2] } }
end

-- The other side plays the puzzle's next move.
local function answer(s)
  local m = find_move(s.pos, PUZZLES[world.state.puzzle].moves[s.ply])
  s.ply = s.ply + 1
  glide(s, m, "turn")
end

-- Which way the mated king falls: onto a free square beside it on the
-- screen (left, right, then towards the eye, then away), as a roll or a
-- pitch of its model, which faces up the screen or down it.
local function fall_way(s, sq)
  local sf, sr = screen_of(sq, s.flip)
  local up = (side_of(s.pos.board[sq]) == "w") == not s.flip
  local face = up and 1 or -1
  for _, d in ipairs({ { 1, 0 }, { -1, 0 }, { 0, -1 }, { 0, 1 } }) do
    local n = square_at_screen(sf + d[1], sr + d[2], s.flip)
    if n and s.pos.board[n] == "." then
      return { square = sq, t = 0, roll = 90 * d[1] * face, pitch = -90 * d[2] * face }
    end
  end
  return { square = sq, t = 0, roll = 90 * face, pitch = 0 }
end

-- One tick of a glide.
local function step_glide(s)
  local a = s.anim
  a.t = a.t + 1
  local span = a.list[1].back and GLIDE * 2 or GLIDE
  for _, part in ipairs(a.list) do
    local x0, y0 = middle(part.from, s.flip)
    local x1, y1 = middle(part.to, s.flip)
    local k = a.t / span
    if part.back then
      k = 1 - math.abs(1 - 2 * k)          -- out and back
      k = k * 0.7
    end
    local e = k * k * (3 - 2 * k)            -- eased
    local lift = part.hop * 4 * k * (1 - k)
    if part.back then lift = LIFT * 4 * (k / 0.7) * (1 - k / 0.7) end
    part.thing:place(x0 + (x1 - x0) * e, y0 + (y1 - y0) * e, SQUARE_TOP + 1 + lift)
  end
  if a.t < span then return end
  if a.list[1].back then
    s.anim = nil
    s.phase = "turn"
    return
  end
  land(s, a.move)
  local after = a.after
  s.anim = nil
  if mated(s.pos) then
    s.phase, s.wait = "solved", SOLVED
    s.toppled = fall_way(s, king_square(s.pos.board, s.pos.turn))
    tell(s, "CHECKMATE!")
    level:sound("mate", s.pieces[s.toppled.square])
    score(s)
  elseif after == "answer" then
    s.phase, s.wait = "thinking", WAIT
  else
    begin_turn(s)
  end
end

-- The player's move: the puzzle's, or any mate on its last, or a miss.
local function try(s, m)
  local line = PUZZLES[world.state.puzzle].moves
  local wanted = line[s.ply]
  local right = uci(m) == wanted
  if not right and m.promo and wanted and uci(m):sub(1, 4) == wanted:sub(1, 4) then
    right = false        -- another piece than the puzzle's: a miss
  end
  if right or mated(play(s.pos, m)) then
    s.ply = s.ply + 1
    s.chosen = nil
    glide(s, m, "answer")
  else
    s.misses = s.misses + 1
    tell(s, "NO MATE THAT WAY")
    level:sound("miss", s.pieces[m.from])
    s.chosen = nil
    slide_back(s, m)
  end
end

-- The moves of the piece on a square.
local function moves_from(s, sq)
  local out = {}
  for _, m in ipairs(s.legal) do
    if m.from == sq then out[#out + 1] = m end
  end
  return out
end

-- A square chosen: a piece of the player's picks it; a square it may go
-- to moves it there (a pawn reaching the last rank becomes the puzzle's
-- piece, else a queen).
local function choose(s, sq)
  if not sq then
    s.chosen = nil
    return
  end
  local p = s.pos.board[sq]
  if p ~= "." and side_of(p) == s.player then
    if s.chosen == sq then
      s.chosen = nil
    else
      s.chosen = sq
      level:sound("pick", s.pieces[sq], 0.7)
    end
    return
  end
  if not s.chosen then return end
  local wanted = PUZZLES[world.state.puzzle].moves[s.ply]
  local found
  for _, m in ipairs(moves_from(s, s.chosen)) do
    if m.to == sq then
      if not m.promo or uci(m) == wanted or (m.promo == "q" and not found) then found = m end
    end
  end
  if found then
    try(s, found)
  else
    s.chosen = nil
  end
end

-- Takes the last move and its answer back.
local function undo(s)
  if #s.history < 2 then return end
  table.remove(s.history)
  local h = s.history[#s.history]
  s.pos, s.ply = copy(h.pos), h.ply
  s.last = h.last and { h.last[1], h.last[2] }
  set_pieces(s)
  table.remove(s.history)
  begin_turn(s)
  level:sound("pick", s.pieces[king_square(s.pos.board, s.player)], 0.5)
end

-- The square the pointer is over: the piece drawn there, else the board.
local function pointed(s)
  local pt = input.pointer
  if not pt then return nil end
  if pt.thing then
    for sq, t in pairs(s.pieces) do
      if t == pt.thing then return sq end
    end
  end
  local at = pt.at
  if not at then return nil end
  local sf, sr = math.floor((at.x - BX) / TILE), math.floor((at.y - BY) / TILE)
  if sf < 0 or sf > 7 or sr < 0 or sr > 7 then return nil end
  return square_at_screen(sf, sr, s.flip)
end

-- The cursor of the keys and the pad: a press steps a square, held it
-- walks on.
local function steer(s)
  local d = input.dir
  local x, y = d.x, d.y
  if x == 0 and y == 0 then
    s.held = 0
    return
  end
  s.held = (s.held or 0) + 1
  if s.held == 1 or (s.held >= REPEAT_FIRST and (s.held - REPEAT_FIRST) % REPEAT_AGAIN == 0) then
    s.cursor[1] = math.max(0, math.min(7, s.cursor[1] + x))
    s.cursor[2] = math.max(0, math.min(7, s.cursor[2] + y))
    s.keys = true
  end
end

local function go_to(n)
  local s = level.state
  s.cursor = s.cursor
  start(n)
end

function on_world_start()
  world.state.puzzle, world.state.done, world.state.best = 1, {}, 0
end

function on_level_start(how)
  build_table()
  start(world.state.puzzle)
  music:play("candlelight_study")
end

function on_tick()
  local s, n = level.state, world.state.puzzle
  if s.word_left > 0 then s.word_left = s.word_left - 1 end
  if input.pointer and input.pointer.moved then s.keys = false end
  steer(s)
  if s.toppled and s.toppled.t < TOPPLE then
    -- The mated king falls over: turned about its middle, it is lowered
    -- as it turns, so it comes to lie on the board.
    local tp = s.toppled
    tp.t = tp.t + 1
    local k = tp.t / TOPPLE
    local x, y = middle(tp.square, s.flip)
    s.pieces[tp.square]:place(x, y, SQUARE_TOP + 1 - KING_DROP * k * k)
  end

  if input:pressed("restart") then return start(n) end
  local reachable = math.min(#PUZZLES, world.state.best + 1)
  if input:pressed("next") then
    if n < reachable then return go_to(n + 1) end
    tell(s, "SOLVE IT FIRST")
  end
  if input:pressed("previous") and n > 1 then return go_to(n - 1) end

  if s.phase == "intro" or s.phase == "thinking" then
    s.wait = s.wait - 1
    if s.wait <= 0 then answer(s) end
  elseif s.phase == "anim" then
    step_glide(s)
  elseif s.phase == "solved" then
    s.wait = s.wait - 1
    if s.wait <= 0 or (s.wait < SOLVED - 40 and input:pressed("choose")) then
      if n == #PUZZLES then
        world:win()
        return
      end
      return go_to(n + 1)
    end
  elseif s.phase == "turn" then
    if input:pressed("undo") then return undo(s) end
    if input:pressed("hint") then
      if s.hint < 2 then
        s.hint = s.hint + 1
        s.hints = s.hints + 1
      end
      if s.hint >= 1 then
        s.chosen = parse_square(PUZZLES[n].moves[s.ply]:sub(1, 2))
      end
    end
    if input:pressed("choose") then
      local sq
      if input.pointer and not s.keys then
        sq = pointed(s)
      else
        sq = square_at_screen(s.cursor[1], s.cursor[2], s.flip)
      end
      choose(s, sq)
    end
  end
end

-- Marks on the board: a ring round a square, a dot in its middle.
local function ring(frame, sq, flip, color, glow)
  local sf, sr = screen_of(sq, flip)
  local x, y, z = BX + sf * TILE, BY + sr * TILE, SQUARE_TOP + 1
  for i = 0, TILE - 1 do
    frame:cube(x + i, y, z, color, glow)
    frame:cube(x + i, y + TILE - 1, z, color, glow)
    if i > 0 and i < TILE - 1 then
      frame:cube(x, y + i, z, color, glow)
      frame:cube(x + TILE - 1, y + i, z, color, glow)
    end
  end
end

local function corners(frame, sq, flip, color)
  local sf, sr = screen_of(sq, flip)
  local x, y, z = BX + sf * TILE, BY + sr * TILE, SQUARE_TOP + 1
  for _, c in ipairs({ { 0, 0, 1, 1 }, { TILE - 1, 0, -1, 1 }, { 0, TILE - 1, 1, -1 }, { TILE - 1, TILE - 1, -1, -1 } }) do
    for i = 0, 4 do
      frame:cube(x + c[1] + c[3] * i, y + c[2], z, color)
      frame:cube(x + c[1], y + c[2] + c[4] * i, z, color)
    end
  end
end

local function dot(frame, sq, flip, color, glow)
  local x, y = middle(sq, flip)
  for dx = -2, 1 do
    for dy = -2, 1 do
      frame:cube(x + dx, y + dy, SQUARE_TOP + 1, color, glow)
    end
  end
end

local function model_of(p)
  return kind_of(p) .. ".vvx"
end

function on_draw(frame)
  local s = level.state
  local P = PUZZLES[world.state.puzzle]
  for sq, t in pairs(s.pieces) do
    local p = s.pos.board[sq]
    if s.anim then
      -- a piece on its way is still on its first square in the position
      p = s.pos.board[sq]
    end
    if s.toppled and s.toppled.square == sq then
      local k = s.toppled.t / TOPPLE
      local e = k * k * (3 - 2 * k)
      frame:model(model_of(p), t, 0, { roll = s.toppled.roll * e, pitch = s.toppled.pitch * e })
    else
      frame:model(model_of(p), t, 0)
    end
  end
  if s.last then
    corners(frame, s.last[1], s.flip, { 235, 190, 90 })
    corners(frame, s.last[2], s.flip, { 235, 190, 90 })
  end
  if s.phase == "turn" or s.phase == "anim" then
    local k = king_square(s.pos.board, s.pos.turn)
    if k and in_check(s.pos, s.pos.turn) then ring(frame, k, s.flip, { 230, 70, 50 }, 0.6) end
  end
  if s.phase == "turn" and s.chosen then
    ring(frame, s.chosen, s.flip, { 255, 214, 90 }, 0.5)
    if s.hint < 1 or s.hint >= 2 then
      for _, m in ipairs(moves_from(s, s.chosen)) do
        if s.pos.board[m.to] ~= "." then
          corners(frame, m.to, s.flip, { 120, 220, 140 })
        else
          dot(frame, m.to, s.flip, { 120, 220, 140 }, 0.4)
        end
      end
    end
    if s.hint >= 2 then
      ring(frame, parse_square(P.moves[s.ply]:sub(3, 4)), s.flip, { 110, 180, 255 }, 0.6)
    end
  end
  if s.keys and s.phase == "turn" then
    ring(frame, square_at_screen(s.cursor[1], s.cursor[2], s.flip), s.flip, { 245, 245, 245 }, 0.3)
  end

  local white, quiet, gold = { 236, 228, 210 }, { 150, 138, 120 }, { 255, 214, 90 }
  frame:text(("%s %d/%d"):format(say("PUZZLE"), world.state.puzzle, #PUZZLES), 4, 4, white)
  frame:text(("%s %d"):format(say("MATE IN"), P.mate), 4, 13, gold)
  frame:text(say(s.player == "w" and "WHITE TO MOVE" or "BLACK TO MOVE"), 4, 22, white)
  frame:text(("%s %d  %s %d"):format(say("MISSES"), s.misses, say("HINTS"), s.hints), 4, 35, quiet)
  frame:text(("%s %06d"):format(say("SCORE"), player.state.score), 4, 44, gold)
  if s.word_left > 0 and s.word then
    local color = s.word == "NO MATE THAT WAY" and { 240, 120, 100 } or gold
    frame:text(say(s.word), 4, 58, color)
  end
  local h = frame.height
  frame:text(("{choose} %s  {hint} %s  {undo} %s  {restart} %s  {previous}/{next} %s"):format(
    say("PICK"), say("HINT"), say("UNDO"), say("RESTART"), say("PUZZLES")), 4, h - 20, quiet)
  frame:text(("LICHESS.ORG/TRAINING/%s  %s"):format(P.id, say("FROM LICHESS.ORG, CC0")), 4, h - 10, { 110, 100, 90 })
end
