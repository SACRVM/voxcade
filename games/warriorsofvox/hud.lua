-- hud.lua: what each hero sees of itself while it plays: its level and
-- health, its gold and arrows, its potion and its artifacts (each
-- darkened while it cools down, the key that uses it under it), in parts
-- along the screen's edges, the game showing between them.

local items = require("items")
local gear = require("gear")

local hud = {}

hud.POTION_COOLDOWN = 15 * 60   -- ticks between potions (main.lua drinks them)
hud.POTION_HEAL = 50            -- percent of the most health a potion gives back

local TEXT, DIM, GOLD = { 236, 230, 214 }, { 190, 184, 170 }, { 240, 196, 72 }
local RED, DARK = { 214, 52, 52 }, { 52, 26, 28 }
-- The engine's own plate, as the bag's and the merchant's (frame:grid).
local PLATE, EDGE, SLOT = { 26, 22, 20 }, { 92, 82, 68 }, { 30, 26, 24, 215 }
local WAIT = { 0, 0, 0, 170 }    -- over a slot that cools down
local SHADE = { 0, 0, 0, 150 }   -- under words and bars that lie on the game

-- Nothing of the HUD lies on a box of its own: the game shows between its
-- parts. Alone a hero has its level and health at the top left, its gold
-- and arrows at the top right, its four slots at the bottom in the
-- middle, each one's key under it. Two at one machine have a side each
-- (seat 1 the left, seat 2 the right): level and health in its top
-- corner, gold and arrows under them, the slots in its bottom corner;
-- seats 3 and 4 a row further in.
local CELL, GAP = 14, 3          -- a slot and the room between two
local M = 4                      -- from the screen's edge
local SLOTS = 4 * CELL + 3 * GAP
local BAR = 64                   -- the health bar's length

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

-- A slot at x, y: a plain dark square, its item in the middle, darkened
-- from the top down by what is left of its cooldown, framed only in an
-- item's rarity.
local function slot(frame, x, y, cell, left, whole)
  if cell then
    if left > 0 and whole > 0 then
      local h = math.max(1, math.floor((CELL - 2) * left / whole + 0.5))
      frame:box(x + 1, y + 1, CELL - 2, h, WAIT)
    end
    local w, h = size_of(cell.model)
    frame:draw(cell.model, x + (CELL - w) // 2, y + (CELL - h) // 2)
  end
  -- An edge only where an item's rarity gives one; else the plain square.
  if cell and cell.border then
    frame:box(x, y, CELL, 1, cell.border)
    frame:box(x, y + CELL - 1, CELL, 1, cell.border)
    frame:box(x, y + 1, 1, CELL - 2, cell.border)
    frame:box(x + CELL - 1, y + 1, 1, CELL - 2, cell.border)
    frame:box(x + 1, y + 1, CELL - 2, CELL - 2, SLOT)
  else
    frame:box(x, y, CELL, CELL, SLOT)
  end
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

-- Words on the game: light, a dark copy a voxel down and right under them.
local function words(frame, text, x, y, color)
  frame:text(text, x, y, color)
  frame:text(text, x + 1, y + 1, SHADE)
end

-- Level and health from x on (or ending at x: right).
local function vitals(frame, p, seat, count, x, y, right)
  local s = p.state
  local tag = count > 1 and ("P" .. seat .. " ") or ""
  local head = s.out and (tag .. "OUT") or s.down_at and (tag .. "DOWN!") or tag .. "LV " .. s.level .. (s.points > 0 and (" +" .. s.points) or "")
  local tw = frame:text_width(head)
  if right then x = x - (tw + 3 + BAR) end
  words(frame, head, x, y, (s.out or s.down_at) and RED or s.points > 0 and GOLD or TEXT)
  if s.out then return end
  local hp, most = math.max(0, s.hp), s.max_hp or 100
  frame:bar(x + tw + 3, y + 1, BAR, 5, hp / most, RED, DARK)
  frame:box(x + tw + 2, y, BAR + 2, 7, SHADE)
end

-- Gold and arrows in a row from x on (or ending at x: right).
local function purse(frame, p, x, y, right)
  local gold, arrows = tostring(p.state.gold), tostring(p.state.worn and gear.arrows(p) or 0)
  local gw, aw = frame:text_width(gold), frame:text_width(arrows)
  if right then x = x - (7 + gw + 6 + 7 + aw) end
  frame:icon("coin", x, y + 1)
  words(frame, gold, x + 7, y, GOLD)
  frame:icon("arrow", x + 7 + gw + 6, y + 1)
  words(frame, arrows, x + 7 + gw + 6 + 7, y, TEXT)
end

-- The four slots from x on, each one's key under it.
local function hotbar(frame, p, x, y)
  local cells, cools = slots(p)
  for i = 1, 4 do
    local sx = x + (i - 1) * (CELL + GAP)
    slot(frame, sx, y, cells[i], cools[i][1], cools[i][2])
    -- A key by its plain name (1, 2 ...), a pad's button by its sign.
    local key = "{" .. cools[i][3] .. (p.controls.device == "keyboard" and ":name}" or "}")
    words(frame, key, sx + (CELL - frame:text_width(key)) // 2, y + CELL + 2, DIM)
  end
end

hud.HOTBAR = CELL + 2 + 7      -- how high the slots with their keys are

local function panel(frame, p, seat, count)
  local w, h = frame.width, frame.height
  if count == 1 then
    vitals(frame, p, seat, count, M, M, false)
    purse(frame, p, w - M, M, true)
    if not p.state.out then hotbar(frame, p, (w - SLOTS) // 2, h - M - hud.HOTBAR) end
    return
  end
  local right, row = seat % 2 == 0, (seat - 1) // 2
  local x, y = right and w - M or M, M + row * 22
  vitals(frame, p, seat, count, x, y, right)
  if p.state.out then return end
  purse(frame, p, x, y + 10, right)
  hotbar(frame, p, right and w - M - SLOTS or M, h - M - hud.HOTBAR - row * (hud.HOTBAR + 4))
end

function hud.draw(frame)
  local players = {}
  for seat, p in ipairs(world.players) do
    if p then players[#players + 1] = { seat, p } end
  end
  for _, sp in ipairs(players) do panel(frame, sp[2], sp[1], #players) end
end

return hud
