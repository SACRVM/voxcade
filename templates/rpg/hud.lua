-- hud.lua: what each hero sees of itself while it plays: its health, its
-- potion and its artifacts (with a circle that fills while each cools
-- down, and the key that uses it), its arrows, power, level and gold.
-- One panel a player: alone at the bottom in the middle, two at the
-- bottom corners, three and four in all four corners.

local items = require("items")
local gear = require("gear")

local hud = {}

hud.POTION_COOLDOWN = 20 * 60   -- ticks between potions (main.lua drinks them)
hud.POTION_HEAL = 50            -- percent of the most health a potion gives back

local TEXT, DIM, GOLD = { 236, 230, 214 }, { 150, 146, 140 }, { 240, 196, 72 }
local RED, DARK, BACK = { 214, 52, 52 }, { 40, 24, 26 }, { 18, 16, 20, 200 }
local RING = { 255, 226, 140 }

local W, H = 124, 38             -- a panel's size
local CELL = 14                  -- a slot's size (the grid adds its plate round it)

-- The points of a circle of radius r round 0, 0, a voxel apart, clockwise
-- from the top: worked out once.
local function circle(r)
  local points, n = {}, math.floor(2 * math.pi * r + 0.5)
  for i = 0, n - 1 do
    local a = i / n * 2 * math.pi
    points[#points + 1] = { math.floor(math.sin(a) * r + 0.5), math.floor(-math.cos(a) * r + 0.5) }
  end
  return points
end
local RING_POINTS = circle(CELL // 2 + 1)

-- A cooldown circle round a slot whose middle is x, y: the part already
-- waited, of left ticks from whole.
function hud.ring(frame, x, y, left, whole)
  if left <= 0 or whole <= 0 then return end
  local done = 1 - left / whole
  local lit = math.floor(done * #RING_POINTS)
  for i, pt in ipairs(RING_POINTS) do
    frame:box(x + pt[1], y + pt[2], 1, 1, i <= lit and RING or { 70, 64, 56 })
  end
end

-- Where each player's panel goes.
local function place(frame, seat, count)
  if count == 1 then return (frame.width - W) // 2, frame.height - H - 2 end
  local left = seat % 2 == 1
  local x = left and 2 or frame.width - W - 2
  local y = (seat <= 2) and frame.height - H - 2 or 2
  return x, y
end

-- The slots of the potion and three artifacts: cells for frame:grid, and
-- each one's cooldown and key.
local function slots(p)
  local cells, cools = {}, {}
  local left = math.max(0, (p.state.potion_at or -hud.POTION_COOLDOWN) + hud.POTION_COOLDOWN - world.tick)
  cells[1] = { model = "potion.vvx", dim = left > 0 }
  cools[1] = { left, hud.POTION_COOLDOWN, "potion" }
  for i, slot in ipairs(gear.ARTIFACTS) do
    local item = p.state.worn and p.state.worn[slot]
    if item then
      local l, whole = gear.cooldown(p, slot)
      cells[i + 1] = { model = items.kind(item).model, border = items.rarity(item).color, dim = l > 0 }
      cools[i + 1] = { l, whole, slot }
    else
      cells[i + 1] = false
      cools[i + 1] = { 0, 0, slot }
    end
  end
  return cells, cools
end

local function panel(frame, p, seat, count)
  local x, y = place(frame, seat, count)
  local s = p.state
  if s.out then
    frame:text("P" .. seat .. " OUT", x + 4, y + 4, RED)
    return
  end
  -- The slots first: what is drawn first lies on top.
  local cells, cools = slots(p)
  local gx, gy = x - 4, y + 6
  for i, c in ipairs(cools) do
    local cx = gx + 6 + (i - 1) * (CELL + 2) + CELL // 2
    hud.ring(frame, cx, gy + 6 + CELL // 2, c[1], c[2])
    frame:text("{" .. c[3] .. "}", cx - 3, gy + CELL + 11, DIM)
  end
  frame:grid({ x = gx, y = gy, columns = 4, cell = CELL, cells = cells })
  -- Health, level, power.
  local hp, most = math.max(0, s.hp), s.max_hp or 100
  local tag = count > 1 and ("P" .. seat .. " ") or ""
  frame:text(tag .. "LV " .. s.level .. (s.points > 0 and ("  +" .. s.points) or ""), x + 2, y, s.points > 0 and GOLD or TEXT)
  frame:bar(x + 52, y + 1, W - 54, 5, hp / most, RED, DARK)
  if s.down_at then frame:text("DOWN!", x + 2, y + 32, RED) end
  -- Arrows, gold and power beside the slots.
  local tx = x + 70
  frame:icon("arrow", tx, y + 12)
  frame:text(tostring(s.worn and gear.arrows(p) or 0), tx + 8, y + 11, TEXT)
  frame:icon("coin", tx, y + 21)
  frame:text(tostring(s.gold), tx + 8, y + 20, GOLD)
  frame:text("POWER " .. math.floor((s.worn and gear.power(p) or 0) + 0.5), tx, y + 29, DIM)
  -- Plates under the words (not under the slots: the grid has its own).
  frame:box(x, y - 2, W, 10, BACK)
  frame:box(tx - 3, y + 9, x + W - tx + 3, H - 9, BACK)
end

function hud.draw(frame)
  local players = {}
  for seat, p in ipairs(world.players) do
    if p then players[#players + 1] = { seat, p } end
  end
  for _, sp in ipairs(players) do panel(frame, sp[2], sp[1], #players) end
end

return hud
