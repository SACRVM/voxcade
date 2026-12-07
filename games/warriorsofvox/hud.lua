-- hud.lua: what each hero sees of itself while it plays: its level and
-- health, its potion and its artifacts (each darkened while it cools
-- down, the key that uses it under it), its arrows and gold. One plate a
-- player: alone at the bottom in the middle, two at the bottom corners,
-- three and four in all four corners.

local items = require("items")
local gear = require("gear")

local hud = {}

hud.POTION_COOLDOWN = 20 * 60   -- ticks between potions (main.lua drinks them)
hud.POTION_HEAL = 50            -- percent of the most health a potion gives back

local TEXT, DIM, GOLD = { 236, 230, 214 }, { 150, 146, 140 }, { 240, 196, 72 }
local RED, DARK = { 214, 52, 52 }, { 52, 26, 28 }
-- The engine's own plate, as the bag's and the merchant's (frame:grid).
local PLATE, EDGE, SLOT = { 26, 22, 20 }, { 92, 82, 68 }, { 38, 33, 30 }
local WAIT = { 0, 0, 0, 170 }    -- over a slot that cools down

-- One plate a player, everything inside it, 3 voxels clear of its edge on
-- every side:
--   LV 1  [ health ............ ]
--   [potion] [art] [art] [art]   arrows
--     key     key   key   key    gold
local CELL, GAP = 14, 2          -- a slot and the room between two
local PAD = 4                    -- the plate's edge and 3 clear
local SLOTS = 4 * CELL + 3 * GAP
local W = PAD + SLOTS + 4 + 30 + PAD
local H = PAD + 7 + 3 + CELL + 2 + 7 + PAD

-- How big each item's model is seen from the front (its .vvx says its
-- size on its second line), to set it in the middle of its slot: read as
-- the game starts, when files are read.
local sizes = {}
local function read_size(model)
  local x, z = world:read(model):match("size%s*=%s*%[%s*(%d+)%s*,%s*%d+%s*,%s*(%d+)")
  sizes[model] = { tonumber(x) or CELL, tonumber(z) or CELL }
end
read_size("potion.vvx")
for _, kind in pairs(items.KINDS) do read_size(kind.model) end
local function size_of(model)
  local s = sizes[model]
  return s[1], s[2]
end

-- A plate with its edge. (Drawn last: what is drawn first lies on top.)
local function plate(frame, x, y, w, h)
  frame:box(x, y, w, 1, EDGE)
  frame:box(x, y + h - 1, w, 1, EDGE)
  frame:box(x, y + 1, 1, h - 2, EDGE)
  frame:box(x + w - 1, y + 1, 1, h - 2, EDGE)
  frame:box(x + 1, y + 1, w - 2, h - 2, PLATE)
end
hud.plate = plate

-- A slot at x, y: its item in the middle, darkened from the top down by
-- what is left of its cooldown, framed in the item's rarity.
local function slot(frame, x, y, cell, left, whole)
  if cell then
    if left > 0 and whole > 0 then
      local h = math.max(1, math.floor((CELL - 2) * left / whole + 0.5))
      frame:box(x + 1, y + 1, CELL - 2, h, WAIT)
    end
    local w, h = size_of(cell.model)
    frame:draw(cell.model, x + (CELL - w) // 2, y + (CELL - h) // 2)
  end
  local edge = cell and cell.border or EDGE
  frame:box(x, y, CELL, 1, edge)
  frame:box(x, y + CELL - 1, CELL, 1, edge)
  frame:box(x, y + 1, 1, CELL - 2, edge)
  frame:box(x + CELL - 1, y + 1, 1, CELL - 2, edge)
  frame:box(x + 1, y + 1, CELL - 2, CELL - 2, SLOT)
end

-- Where each player's panel goes: alone at the bottom in the middle, more
-- in the corners, as far from the screen's edge as from each other's.
local function place(frame, seat, count)
  if count == 1 then return (frame.width - W) // 2, frame.height - H - 3 end
  local left = seat % 2 == 1
  local x = left and 3 or frame.width - W - 3
  local y = (seat <= 2) and frame.height - H - 3 or 3
  return x, y
end

-- The potion and the three artifacts: what each slot shows, its cooldown
-- and the action that uses it.
local function slots(p)
  local cells, cools = {}, {}
  local left = math.max(0, (p.state.potion_at or -hud.POTION_COOLDOWN) + hud.POTION_COOLDOWN - world.tick)
  cells[1] = { model = "potion.vvx" }
  cools[1] = { left, hud.POTION_COOLDOWN, "potion" }
  for i, name in ipairs(gear.ARTIFACTS) do
    local item = p.state.worn and p.state.worn[name]
    if item then
      local l, whole = gear.cooldown(p, name)
      cells[i + 1] = { model = items.kind(item).model, border = items.rarity(item).color }
      cools[i + 1] = { l, whole, name }
    else
      cells[i + 1] = false
      cools[i + 1] = { 0, 0, name }
    end
  end
  return cells, cools
end

local function panel(frame, p, seat, count)
  local x, y = place(frame, seat, count)
  local s = p.state
  if s.out then
    local text = "P" .. seat .. " OUT"
    frame:text(text, x + PAD, y + PAD, RED)
    plate(frame, x, y, PAD + frame:text_width(text) + PAD, PAD + 7 + PAD)
    return
  end
  -- The first row: who and how high, then its health to the plate's end.
  local tag = count > 1 and ("P" .. seat .. " ") or ""
  local head = s.down_at and "DOWN!" or tag .. "LV " .. s.level .. (s.points > 0 and (" +" .. s.points) or "")
  frame:text(head, x + PAD, y + PAD, s.down_at and RED or s.points > 0 and GOLD or TEXT)
  local bx = x + PAD + frame:text_width(head) + 4
  local hp, most = math.max(0, s.hp), s.max_hp or 100
  frame:bar(bx, y + PAD + 1, x + W - PAD - bx, 5, hp / most, RED, DARK)
  -- The slots, each one's key under it.
  local cells, cools = slots(p)
  local sy = y + PAD + 7 + 3
  for i = 1, 4 do
    local sx = x + PAD + (i - 1) * (CELL + GAP)
    slot(frame, sx, sy, cells[i], cools[i][1], cools[i][2])
    local key = "{" .. cools[i][3] .. "}"
    frame:text(key, sx + (CELL - frame:text_width(key)) // 2, sy + CELL + 2, DIM)
  end
  -- Arrows and gold beside them, each in the middle of its half.
  local tx = x + PAD + SLOTS + 4
  frame:icon("arrow", tx, sy + 2)
  frame:text(tostring(s.worn and gear.arrows(p) or 0), tx + 8, sy + 1, TEXT)
  frame:icon("coin", tx, sy + CELL + 3)
  frame:text(tostring(s.gold), tx + 8, sy + CELL + 2, GOLD)
  plate(frame, x, y, W, H)
end

function hud.draw(frame)
  local players = {}
  for seat, p in ipairs(world.players) do
    if p then players[#players + 1] = { seat, p } end
  end
  for _, sp in ipairs(players) do panel(frame, sp[2], sp[1], #players) end
end

return hud
