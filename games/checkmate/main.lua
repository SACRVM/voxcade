-- Checkmate: chess puzzles in voxels. Each puzzle begins with the other
-- side's move, then the player mates in two to eight. Any legal move is
-- played. While the player keeps to the puzzle's line (Lichess's database,
-- puzzles.txt) the other side answers as the puzzle says, its best
-- defence; on the last move any mate counts. Off the line the other side
-- thinks for itself: it looks for a reply after which the player has no
-- mate in one, or in two while two moves or more are left (`think`, a
-- little every tick). The puzzles' mates up to four and most of the
-- fives were searched in full (2026-12-09): off the line no player's move
-- mates in the moves left, so a move off the line loses the puzzle
-- against a perfect defence, and the defence here is perfect for a mate
-- in two and three. A try that has not
-- mated when its moves are spent (or that the other side mates) counts as
-- a miss and the puzzle begins again. The rules of chess are here in full
-- (castling, en passant, promotion).
--
-- A run plays 30 puzzles: 10 of each group (easy, medium, hard), drawn at
-- random from the 80 of each as the run begins, easy first.
--
-- What the run remembers (its puzzles, the one played, those solved) lives
-- in world.state, the score in player.state, the puzzle being played (the
-- position, the pieces on their squares, what is moving, the misses and
-- hints) in level.state. A puzzle solved scores once in a run: 500 and
-- 250 a move to mate, less 250 a miss and 150 a hint, 100 at least.

local TILE = 27                    -- voxels a square (tools/gen_checkmate_board.py)
local CX, CY = 224.5, 224.5        -- the board's middle: its model's pivot voxel, where the camera looks
local FIRST = -95                  -- the first square's middle from there, across and deep
local BOARD_Z = 1                  -- the board lies on the ground's one layer
local STAND = 13                   -- pieces and marks stand on its squares' top (the board 12 thick)
local TOP = 12.1                   -- the board's top over the ground the pointer meets
local GLIDE = 16                   -- ticks a move glides
local HOP = { knight = 26 }        -- how high a piece lifts as it glides (voxels)
local LIFT = 3
local INTRO = 40                   -- ticks before the other side's first move
local WAIT = 14                    -- ticks the other side thinks
local SOLVED = 200                 -- ticks the mate shows before the next puzzle
local FAILED = 150                 -- ticks a failed try shows before the puzzle begins again
local SEARCH_STEPS = 6             -- mate-in-one searches the other side makes a tick while it thinks (a few ms)
local TOPPLE = 30                 -- ticks the mated king takes to fall
local KING_DROP = 11               -- how far it sinks as it lies down: half its height less half its width
local SAID = 120                   -- ticks a word shows
local REPEAT_FIRST, REPEAT_AGAIN = 14, 5
local GROUPS = { 1300, 1750 }       -- the ratings the medium and the hard puzzles begin at
local EACH = 10                     -- puzzles a run plays of each group

local GROUND = "#08080a"

local NAMES = { k = "king", q = "queen", r = "rook", b = "bishop", n = "knight", p = "pawn" }

-- Words the game says, in the languages it speaks (c.languages).
local WORDS = {
  de = {
    PUZZLE = "RÄTSEL", ["MATE IN"] = "MATT IN", ["WHITE TO MOVE"] = "WEISS ZIEHT",
    ["BLACK TO MOVE"] = "SCHWARZ ZIEHT", MISSES = "FEHLER", HINTS = "TIPPS", SCORE = "PUNKTE",
    ["NO MATE IN"] = "KEIN MATT IN", LEFT = "ÜBRIG", ["YOU ARE MATED"] = "DU BIST MATT", ["CHECKMATE!"] = "SCHACHMATT!", CHECK = "SCHACH",
    EASY = "EINFACH", MEDIUM = "MITTEL", HARD = "SCHWER",
    ["SOLVE IT FIRST"] = "ERST LÖSEN", ["FROM LICHESS.ORG, CC0"] = "VON LICHESS.ORG, CC0",
  },
  fr = {
    PUZZLE = "PROBLÈME", ["MATE IN"] = "MAT EN", ["WHITE TO MOVE"] = "LES BLANCS JOUENT",
    ["BLACK TO MOVE"] = "LES NOIRS JOUENT", MISSES = "ERREURS", HINTS = "INDICES", SCORE = "SCORE",
    ["NO MATE IN"] = "PAS DE MAT EN", LEFT = "RESTANT", ["YOU ARE MATED"] = "VOUS ÊTES MAT", ["CHECKMATE!"] = "ÉCHEC ET MAT !", CHECK = "ÉCHEC",
    EASY = "FACILE", MEDIUM = "MOYEN", HARD = "DIFFICILE",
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
    local r = tonumber(rating)
    local group = r >= GROUPS[2] and 3 or r >= GROUPS[1] and 2 or 1
    PUZZLES[#PUZZLES + 1] = { id = id, rating = r, mate = tonumber(mate), group = group, fen = fen, moves = list }
  end
end
local GROUP_NAMES = { "EASY", "MEDIUM", "HARD" }

-- A run's puzzles: EACH of every group at random by the run's seed (a
-- window draws one for every run; math.random is the same in every run),
-- the groups in order.
local function draw_run(seed)
  -- a window's seed is any 64-bit number, which Lua may hold as a float
  local low = math.tointeger(math.floor(seed % 4294967296)) or 0
  local high = math.tointeger(math.floor(seed / 4294967296 % 4294967296)) or 0
  local x = low ~ (high << 32)
  local function random(lo, hi)
    x = x * 6364136223846793005 + 1442695040888963407   -- Knuth's MMIX step, wrapping
    return lo + (x >> 33) % (hi - lo + 1)
  end
  local run = {}
  for g = 1, #GROUP_NAMES do
    local pool = {}
    for i, P in ipairs(PUZZLES) do
      if P.group == g then pool[#pool + 1] = i end
    end
    for k = 1, math.min(EACH, #pool) do
      local j = random(k, #pool)
      pool[k], pool[j] = pool[j], pool[k]
      run[#run + 1] = pool[k]
    end
  end
  return run
end

-- The puzzle at place n of the run (the one played: world.state.puzzle).
local function puzzle(n)
  return PUZZLES[world.state.run[n or world.state.puzzle]]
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

-- A piece's side and its kind (lower case), looked up: the search asks
-- them millions of times.
local SIDE, KIND = {}, {}
for _, k in ipairs({ "k", "q", "r", "b", "n", "p" }) do
  SIDE[k], SIDE[k:upper()], KIND[k], KIND[k:upper()] = "b", "w", k, k
end

local function side_of(p)
  return SIDE[p]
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
local SIDEWAYS = { -1, 1 }
local SLIDERS = { { STRAIGHT, "r" }, { DIAGONAL, "b" } }

local function attacked(board, sq, by)
  local f, r = file_of(sq), rank_of(sq)
  local back = by == "w" and -1 or 1
  for _, df in ipairs(SIDEWAYS) do
    local s = square(f + df, r + back)
    if s and SIDE[board[s]] == by and KIND[board[s]] == "p" then return true end
  end
  for _, d in ipairs(KNIGHT) do
    local s = square(f + d[1], r + d[2])
    if s and SIDE[board[s]] == by and KIND[board[s]] == "n" then return true end
  end
  for _, d in ipairs(KING) do
    local s = square(f + d[1], r + d[2])
    if s and SIDE[board[s]] == by and KIND[board[s]] == "k" then return true end
  end
  for _, set in ipairs(SLIDERS) do
    for _, d in ipairs(set[1]) do
      local x, y = f + d[1], r + d[2]
      while true do
        local s = square(x, y)
        if not s then break end
        local p = board[s]
        if p ~= "." then
          if SIDE[p] == by and (KIND[p] == set[2] or KIND[p] == "q") then return true end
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
local PROMOTIONS = { "q", "r", "b", "n" }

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
      local kind, f, r = KIND[p], file_of(from), rank_of(from)
      if kind == "p" then
        local dir, start, last = side == "w" and 1 or -1, side == "w" and 1 or 6, side == "w" and 7 or 0
        local function pawn_to(to, extra)
          if rank_of(to) == last then
            for _, q in ipairs(PROMOTIONS) do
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
        for _, df in ipairs(SIDEWAYS) do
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

local LOSE = { [5] = "KQ", [61] = "kq", [1] = "Q", [8] = "K", [57] = "q", [64] = "k" }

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
  if KIND[p] == "p" and math.abs(rank_of(m.to) - rank_of(m.from)) == 2 then
    N.ep = (m.from + m.to) // 2
  end
  -- Castling rights go with a king or a rook that moves or is taken.
  if N.castle ~= "" then
    for _, s in ipairs({ m.from, m.to }) do
      for ch in (LOSE[s] or ""):gmatch(".") do
        N.castle = N.castle:gsub(ch, "")
      end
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

-- The board lies still, white's side south; the player turns the camera
-- round its middle (c.camera.orbit: world.state.camera), so a square is a
-- place on the board from its middle.
local function spot(sq)
  return FIRST + file_of(sq) * TILE, FIRST + rank_of(sq) * TILE
end

-- How far the board seems turned on the screen, clockwise: the camera's
-- turn the other way, and half round for black.
local function angle()
  return -level.camera.yaw % 360
end

-- The camera turned to the side that plays: half round when the side
-- changes, black's from behind its pieces at first.
local function face_side(s)
  local c = world.state.camera
  if not c then
    c = { yaw = 0, pitch = 62, zoom = 1 }
    world.state.camera = c
  end
  if world.state.side ~= s.player then
    c.yaw = world.state.side and (c.yaw + 180) % 360 or (s.flip and 180 or 0)
    world.state.side = s.player
  end
end

-- The square at a point of the world.
local function square_at(x, y)
  local f = math.floor((x - CX - FIRST) / TILE + 0.5)
  local k = math.floor((y - CY - FIRST) / TILE + 0.5)
  if f < 0 or f > 7 or k < 0 or k > 7 then return nil end
  return square(f, k)
end

local function kind_of(p)
  return (side_of(p) == "w" and "white_" or "black_") .. NAMES[p:lower()]
end

local function is_piece(t)
  return t.kind:sub(1, 6) == "white_" or t.kind:sub(1, 6) == "black_"
end

-- Born on its square: a thing set anywhere else first would be drawn
-- gliding from there (and on the title, where no tick runs, for ever).
local function spawn_piece(s, sq)
  local mx, my = spot(sq)
  s.pieces[sq] = level:spawn(kind_of(s.pos.board[sq]), CX + mx, CY + my, { z = STAND, facing = { x = 0, y = 1 } })
end

-- Puts every piece of the position on the board, as things (where each
-- stands is arrange's).
local function set_pieces(s)
  for _, t in ipairs(level:things()) do
    if is_piece(t) then t:remove() end
  end
  s.pieces = {}
  for sq = 1, 64 do
    if s.pos.board[sq] ~= "." then spawn_piece(s, sq) end
  end
end

-- The board and a thing on each square (a mark is drawn there, and the
-- pointer over one says its square), once a level.
local function set_board(s)
  s.board = level:spawn("board", CX, CY, { z = BOARD_Z, facing = { x = 0, y = 1 } })
  s.squares = {}
  for sq = 1, 64 do
    local mx, my = spot(sq)
    s.squares[sq] = level:spawn("square", CX + mx, CY + my, { z = STAND, facing = { x = 0, y = 1 } })
  end
end

local function legal_list(s)
  s.legal = legal_moves(s.pos)
end

-- Starts puzzle n: the board laid as the player sees it, the position set,
-- the other side's first move waiting.
local function start(n, again)
  local s = level.state
  local misses, hints = s.misses or 0, s.hints or 0
  local P = puzzle(n)
  world.state.puzzle = n
  s.pos = parse_fen(P.fen)
  s.player = other(s.pos.turn)
  s.flip = s.player == "b"
  if not s.board then set_board(s) end
  set_pieces(s)
  s.ply = 1                 -- the next move of the puzzle's line
  s.phase, s.wait = "intro", INTRO
  s.chosen, s.hint, s.misses, s.hints = nil, 0, 0, 0
  if again then s.misses, s.hints = misses, hints end
  s.made, s.off, s.think = 0, false, nil   -- the player's moves this try; off the line; the other side's search
  s.anim, s.last = nil, nil
  if not again then s.word, s.word_left = nil, 0 end
  s.legal, s.toppled = {}, nil
  s.cursor = s.cursor or { 4, 1 }
  level.camera:look_at(CX, CY)
  face_side(s)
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

-- The square of the piece a move takes, or nil.
local function taken_square(s, m)
  return m.ep or (s.pos.board[m.to] ~= "." and m.to) or nil
end

-- The move lands: the board takes it, the things follow.
local function land(s, m)
  local taken = taken_square(s, m)
  if taken and s.pieces[taken] then
    s.pieces[taken]:remove()
    s.pieces[taken] = nil
  end
  local moving = s.pieces[m.from]
  s.pieces[m.from] = nil
  s.pieces[m.to] = moving
  if m.castle then
    s.pieces[m.castle[2]], s.pieces[m.castle[1]] = s.pieces[m.castle[1]], nil
  end
  s.pos = play(s.pos, m)
  if m.promo then
    moving:remove()
    spawn_piece(s, m.to)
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
  local mate = puzzle(n).mate
  local points = 500 + 250 * mate - 250 * s.misses - 150 * s.hints
  player.state.score = player.state.score + math.max(100, points)
end

local function begin_turn(s)
  s.phase = "turn"
  s.chosen, s.hint = nil, 0
  legal_list(s)
end

-- The other side's search, off the line. Can the side to move mate at
-- once?
local function can_move(P)
  for _, m in ipairs(pseudo_moves(P)) do
    if not in_check(play(P, m), P.turn) then return true end
  end
  return false
end

local function mate_in_one(P)
  local me = P.turn
  for _, m in ipairs(pseudo_moves(P)) do
    local N = play(P, m)
    if not in_check(N, me) and in_check(N, N.turn) and not can_move(N) then return true end
  end
  return false
end

-- The moves of the side to move, those that check first (a mate in two
-- mostly begins with one), each with the position after it.
local function checks_first(P)
  local checks, rest = {}, {}
  for _, m in ipairs(legal_moves(P)) do
    local N = play(P, m)
    local list = in_check(N, N.turn) and checks or rest
    list[#list + 1] = { m = m, after = N }
  end
  for _, x in ipairs(rest) do checks[#checks + 1] = x end
  return checks
end

local VALUE = { p = 1, n = 3, b = 3, r = 5, q = 9, k = 0 }

-- The other side's replies in the order it weighs them: a mate first, then
-- what takes the most, then the rest as the rules list them.
local function replies_in_order(P)
  local scored = {}
  for i, m in ipairs(legal_moves(P)) do
    local N = play(P, m)
    local worth = VALUE[KIND[P.board[m.to]] or "k"] or 0
    if m.ep then worth = 1 end
    if in_check(N, N.turn) and not can_move(N) then worth = 100 end
    scored[#scored + 1] = { text = uci(m), worth = worth, i = i }
  end
  table.sort(scored, function(a, b)
    if a.worth ~= b.worth then return a.worth > b.worth end
    return a.i < b.i
  end)
  local out = {}
  for i, x in ipairs(scored) do out[i] = x.text end
  return out
end

-- A search begun: the replies to weigh, the depth (the player's mates in
-- one, or in two too), where it stands (reply, the player's move after it,
-- the other side's answer to that) and the reply chosen once it is done.
local function begin_search(s)
  local left = puzzle().mate - s.made
  s.think = { replies = replies_in_order(s.pos), depth = left >= 2 and 2 or 1, reply = 1, move = 1, answer = 1 }
end

-- Searches on for at most SEARCH_STEPS mates in one: the first reply after
-- which the player has no mate within the depth is chosen; none such, the
-- first of all (the player then has a mate, and may find it).
local function think(s)
  local t = s.think
  local steps = 0
  while not t.chosen do
    if t.reply > #t.replies then
      t.chosen = t.replies[1]
      return
    end
    local R = play(s.pos, find_move(s.pos, t.replies[t.reply]))
    local unsafe
    if t.depth == 1 then
      steps = steps + 1
      unsafe = R.turn == s.player and mate_in_one(R)
      if not unsafe then t.chosen = t.replies[t.reply] end
    else
      local moves = checks_first(R)
      local x = moves[t.move]
      if not x then
        t.chosen = t.replies[t.reply]   -- no move of the player mates in two
      else
        local N = x.after
        local answers = legal_moves(N)
        if #answers == 0 then
          if in_check(N, N.turn) then unsafe = true else t.move, t.answer = t.move + 1, 1 end
        elseif t.answer > #answers then
          unsafe = true                  -- every answer lets the player mate
        else
          steps = steps + 1
          if mate_in_one(play(N, answers[t.answer])) then
            t.answer = t.answer + 1
          else
            t.move, t.answer = t.move + 1, 1
          end
        end
      end
    end
    if unsafe then t.reply, t.move, t.answer = t.reply + 1, 1, 1 end
    if steps >= SEARCH_STEPS then return end
  end
end

-- The other side plays: the puzzle's next move on the line, else what its
-- search chose.
local function answer(s)
  local m
  if s.off then
    m = find_move(s.pos, s.think.chosen)
    s.think = nil
  else
    m = find_move(s.pos, puzzle().moves[s.ply])
    s.ply = s.ply + 1
  end
  glide(s, m, "turn")
end

-- A try that did not mate: said, counted, and the puzzle begins again.
local function fail(s, text)
  s.misses = s.misses + 1
  s.phase, s.wait = "failed", FAILED
  tell(s, text)
  level:sound("miss", s.pieces[king_square(s.pos.board, s.player)])
end

-- Which way the mated king falls: onto a free square beside it on the
-- screen (left, right, then towards the eye, then away), as a roll or a
-- pitch of its model, which faces up the screen or down it.
local function fall_way(s, sq)
  local f, r = file_of(sq), rank_of(sq)
  local face = side_of(s.pos.board[sq]) == "w" and 1 or -1
  local q = math.floor(angle() / 90 + 0.5) % 4
  for _, d in ipairs({ { 1, 0 }, { -1, 0 }, { 0, -1 }, { 0, 1 } }) do
    -- the screen's ways, on the board as it is turned
    local df, dr = d[1], d[2]
    for _ = 1, q do df, dr = -dr, df end
    local nf, nr = f + df, r + dr
    if nf >= 0 and nf <= 7 and nr >= 0 and nr <= 7 and s.pos.board[square(nf, nr)] == "." then
      return { square = sq, t = 0, roll = 90 * df * face, pitch = -90 * dr * face }
    end
  end
  return { square = sq, t = 0, roll = 90 * face, pitch = 0 }
end

-- Where a gliding piece is on the board, and how high over it.
local function gliding(a, part)
  local x0, y0 = spot(part.from)
  local x1, y1 = spot(part.to)
  local k = math.min(1, a.t / GLIDE)
  local lift = part.hop * 4 * k * (1 - k)
  local e = k * k * (3 - 2 * k)            -- eased
  return x0 + (x1 - x0) * e, y0 + (y1 - y0) * e, lift
end

-- Sets every thing where it stands on the board: the squares' things, the pieces (one gliding where its glide has it, the
-- mated king sinking as it falls). A piece the position has not, or one
-- it has and the board lacks, is put right here, so the board always
-- shows the position.
local function arrange(s)
  if not s.pos then return end
  if not s.anim then
    for sq = 1, 64 do
      local p, t = s.pos.board[sq], s.pieces[sq]
      if t and (p == "." or t.kind ~= kind_of(p)) then
        t:remove()
        s.pieces[sq], t = nil, nil
      end
      if p ~= "." and not t then spawn_piece(s, sq) end
    end
    for _, t in ipairs(level:things()) do
      if is_piece(t) then
        local mine = false
        for _, own in pairs(s.pieces) do
          if own == t then mine = true break end
        end
        if not mine then t:remove() end
      end
    end
  end
  s.board:place(CX, CY, BOARD_Z)
  for sq = 1, 64 do
    local mx, my = spot(sq)
    local x, y = CX + mx, CY + my
    s.squares[sq]:place(x, y, STAND)
    local t = s.pieces[sq]
    if t then
      local z = STAND
      if s.toppled and s.toppled.square == sq then
        local k = s.toppled.t / TOPPLE
        z = z - KING_DROP * k * k
      end
      t:place(x, y, z)
    end
  end
  if s.anim then
    for _, part in ipairs(s.anim.list) do
      local mx, my, lift = gliding(s.anim, part)
      part.thing:place(CX + mx, CY + my, STAND + lift)
    end
  end
end

-- One tick of a glide.
local function step_glide(s)
  local a = s.anim
  a.t = a.t + 1
  -- what the move takes goes as the piece reaches it, never inside it
  local taken = taken_square(s, a.move)
  if taken and s.pieces[taken] then
    local mx, my = gliding(a, a.list[1])
    local tx, ty = spot(taken)
    if math.abs(mx - tx) < TILE and math.abs(my - ty) < TILE then
      s.pieces[taken]:remove()
      s.pieces[taken] = nil
    end
  end
  if a.t < GLIDE then return end
  land(s, a.move)
  local after = a.after
  s.anim = nil
  if mated(s.pos) and s.pos.turn ~= s.player then
    s.phase, s.wait = "solved", SOLVED
    s.toppled = fall_way(s, king_square(s.pos.board, s.pos.turn))
    tell(s, "CHECKMATE!")
    level:sound("mate", s.pieces[s.toppled.square])
    score(s)
  elseif mated(s.pos) then
    s.toppled = fall_way(s, king_square(s.pos.board, s.pos.turn))
    fail(s, "YOU ARE MATED")
  elseif after == "answer" then
    s.made = s.made + 1
    if s.made >= puzzle().mate then
      fail(s, "NO MATE IN")
    else
      s.phase, s.wait = "thinking", WAIT
      if s.off then begin_search(s) end
    end
  elseif #legal_moves(s.pos) == 0 then
    fail(s, "NO MATE IN")             -- the player has no move left
  else
    begin_turn(s)
  end
end

-- The player's move: any legal one. The puzzle's keeps to the line, any
-- other leaves it for good (a mate ends the puzzle anyway).
local function try(s, m)
  if not s.off and uci(m) == puzzle().moves[s.ply] then
    s.ply = s.ply + 1
  else
    s.off = true
  end
  s.chosen = nil
  glide(s, m, "answer")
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
  local wanted = puzzle().moves[s.ply]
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

-- The square the pointer is over: the piece drawn there, else the board.
local function pointed(s)
  local pt = input.pointer
  if not pt then return nil end
  if pt.thing and pt.thing ~= s.board then
    for sq, t in pairs(s.pieces) do
      if t == pt.thing then return sq end
    end
    for sq, t in ipairs(s.squares) do
      if t == pt.thing then return sq end
    end
  end
  local at = pt.at
  if not at or pt.thing ~= s.board then return nil end
  -- the ground it meets lies behind the board's top, away from the eye
  local back = TOP / math.tan(math.rad(world.state.camera.pitch))
  local r = math.rad(level.camera.yaw)
  return square_at(at.x - math.sin(r) * back, at.y - math.cos(r) * back)
end

-- The cursor of the keys and the pad: a press steps a square, held it
-- walks on.
local function steer(s)
  local d = input.dir
  local x, y = d.x, d.y
  -- the screen's ways, on the board as the player turned it
  for _ = 1, math.floor((angle() - (s.flip and 180 or 0)) / 90 + 0.5) % 4 do x, y = -y, x end
  if x == 0 and y == 0 then
    s.stepping = 0
    return
  end
  s.stepping = (s.stepping or 0) + 1
  if s.stepping == 1 or (s.stepping >= REPEAT_FIRST and (s.stepping - REPEAT_FIRST) % REPEAT_AGAIN == 0) then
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
  -- the run's puzzles are drawn as it begins to play: its seed is known then
  world.state.puzzle, world.state.done, world.state.best = 1, {}, 0
end

function on_level_start(how)
  local size = level.size
  level:fill(0, 0, 0, size.x - 1, size.y - 1, 0, GROUND)
  level.camera:look_at(CX, CY)
  if world.state.run then
    start(world.state.puzzle)
    arrange(level.state)
  else
    set_board(level.state)   -- the pieces come with the run's puzzles (tick)
  end
  music:play("candlelight_study")
end

local function tick()
  -- the run's puzzles, drawn by its seed (an older run's too), at the place
  -- in it the run stands at (1; a scenario's own)
  if not world.state.run then
    world.state.run = draw_run(world.seed)
    return start(world.state.puzzle)
  end
  local s, n = level.state, world.state.puzzle
  if s.word_left > 0 then s.word_left = s.word_left - 1 end
  if input.pointer and input.pointer.moved then s.keys = false end
  steer(s)
  if s.toppled and s.toppled.t < TOPPLE then
    s.toppled.t = s.toppled.t + 1      -- the mated king falls over (arrange, on_draw)
  end

  if input:pressed("restart") then
    -- a try given up counts as one that failed
    if s.made > 0 and s.phase ~= "solved" then s.misses = s.misses + 1 end
    return start(n, true)
  end
  local reachable = math.min(#world.state.run, world.state.best + 1)
  if input:pressed("next") then
    if n < reachable then return go_to(n + 1) end
    tell(s, "SOLVE IT FIRST")
  end
  if input:pressed("previous") and n > 1 then return go_to(n - 1) end

  if s.phase == "intro" or s.phase == "thinking" then
    s.wait = s.wait - 1
    if s.think and not s.think.chosen then think(s) end
    if s.wait <= 0 and not (s.think and not s.think.chosen) then answer(s) end
  elseif s.phase == "failed" then
    s.wait = s.wait - 1
    if s.wait <= 0 or (s.wait < FAILED - 40 and input:pressed("choose")) then
      return start(n, true)
    end
  elseif s.phase == "anim" then
    step_glide(s)
  elseif s.phase == "solved" then
    s.wait = s.wait - 1
    if s.wait <= 0 or (s.wait < SOLVED - 40 and input:pressed("choose")) then
      if n == #world.state.run then
        world:win()
        return
      end
      return go_to(n + 1)
    end
  elseif s.phase == "turn" then
    if input:pressed("hint") and not s.off then
      if s.hint < 2 then
        s.hint = s.hint + 1
        s.hints = s.hints + 1
      end
      if s.hint >= 1 then
        s.chosen = parse_square(puzzle(n).moves[s.ply]:sub(1, 2))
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

function on_tick()
  tick()
  arrange(level.state)
end

-- Marks on the board: a ring round a square, its corners, a dot in its
-- middle, each a model drawn at the square's thing.
local function mark(frame, s, sq, name)
  frame:model("marks/" .. name .. ".vvx", s.squares[sq], 0)
end

local function model_of(p)
  return kind_of(p) .. ".vvx"
end

function on_draw(frame)
  local s = level.state
  frame:model("board.vvx", s.board, 0)
  if not s.pos then return end
  local P = puzzle()
  for sq, t in pairs(s.pieces) do
    local p = t.kind
    local own = p:sub(1, 6) == "white_" and 0 or 180
    if s.toppled and s.toppled.square == sq then
      local k = s.toppled.t / TOPPLE
      local e = k * k * (3 - 2 * k)
      frame:model(p .. ".vvx", t, 0, { rotation = own, roll = s.toppled.roll * e, pitch = s.toppled.pitch * e })
    else
      frame:model(p .. ".vvx", t, 0, { rotation = own })
    end
  end
  if s.last then
    mark(frame, s, s.last[1], "corners_amber")
    mark(frame, s, s.last[2], "corners_amber")
  end
  if s.phase == "turn" or s.phase == "anim" then
    local k = king_square(s.pos.board, s.pos.turn)
    if k and in_check(s.pos, s.pos.turn) then mark(frame, s, k, "ring_red") end
  end
  if s.phase == "turn" and s.chosen then
    mark(frame, s, s.chosen, "ring_gold")
    if s.hint < 1 or s.hint >= 2 then
      for _, m in ipairs(moves_from(s, s.chosen)) do
        if s.pos.board[m.to] ~= "." then
          if not (s.last and (s.last[1] == m.to or s.last[2] == m.to)) then mark(frame, s, m.to, "corners_green") end
        else
          mark(frame, s, m.to, "dot_green")
        end
      end
    end
    if s.hint >= 2 then
      mark(frame, s, parse_square(P.moves[s.ply]:sub(3, 4)), "ring_blue")
    end
  end
  if s.keys and s.phase == "turn" then
    mark(frame, s, square_at_screen(s.cursor[1], s.cursor[2], s.flip), "ring_white")
  end

  local white, quiet, gold = { 236, 228, 210 }, { 150, 138, 120 }, { 255, 214, 90 }
  frame:text(("%s %d/%d  %s"):format(say("PUZZLE"), world.state.puzzle, #world.state.run, say(GROUP_NAMES[P.group])), 4, 4, white)
  local mate = ("%s %d"):format(say("MATE IN"), P.mate)
  if (s.made or 0) > 0 and s.phase ~= "failed" and s.phase ~= "solved" then
    mate = ("%s  %d %s"):format(mate, P.mate - s.made, say("LEFT"))
  end
  frame:text(mate, 4, 13, gold)
  frame:text(say(s.player == "w" and "WHITE TO MOVE" or "BLACK TO MOVE"), 4, 22, white)
  -- the score and how it went, top right
  local right = function(text, y, color) frame:text(text, frame.width - 4 - frame:text_width(text), y, color) end
  right(("%s %06d"):format(say("SCORE"), player.state.score), 4, gold)
  right(("%s %d  %s %d"):format(say("MISSES"), s.misses, say("HINTS"), s.hints), 13, quiet)
  if s.word_left > 0 and s.word then
    local text, color = say(s.word), gold
    if s.word == "NO MATE IN" or s.word == "YOU ARE MATED" then color = { 240, 120, 100 } end
    if s.word == "NO MATE IN" then text = ("%s %d"):format(text, P.mate) end
    frame:text(text, 4, 35, color)
  end
  local h = frame.height
  frame:text(("LICHESS.ORG/TRAINING/%s  %s"):format(P.id, say("FROM LICHESS.ORG, CC0")), 4, h - 10, { 110, 100, 90 })
end
