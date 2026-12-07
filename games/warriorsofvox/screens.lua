-- screens.lua: the screens a hero opens over the game: its bag with the
-- character sheet (the gear worn, the hero turned with its weapons in its
-- hands, a tooltip that compares with what is worn; equip, enchant,
-- salvage), the enchanting of an item, and the merchant's goods.
--
-- One screen at a time, the hero's who opened it; the game is held while
-- it is open (level.state.held). Everything about it lives in
-- level.state.screen:
--   seat     whose screen it is
--   page     "bag", "enchant" or "shop"
--   side     in the bag: "bag" or "worn" (the cursor's grid)
--   at       the cursor in that grid (from 1)
--   menu     the little menu of what to do with an item, while open, and
--   menu_at  its chosen row
--   ench_at  the enchantment chosen (1 to 9: three a slot)
--   shop_at  the merchant's good chosen
--   note     a line said after an action (bought, too poor ...)
-- The keys: the arrows (or the mouse) move, dodge (or a click) takes,
-- interact, bag (or the right button) goes back. All of a player's own.

local items = require("items")
local enchant = require("enchant")
local gear = require("gear")
local hud = require("hud")

local screens = {}

screens.MODELS = { hero = "hero.vvx", hero2 = "hero2.vvx", hero3 = "hero3.vvx", hero4 = "hero4.vvx" }
local BAG_COLUMNS = 8
local WORN_COLUMNS = 3

local TEXT, DIM, GOLD = { 236, 230, 214 }, { 150, 146, 140 }, { 240, 196, 72 }
local GOOD, BAD = { 120, 220, 120 }, { 230, 96, 84 }
-- Every screen is laid out from these: M from the screen's edge, GAP
-- between two plates. A grid of n columns is 10 + 20 n wide, its rows 20
-- high each under a title 12 high (frame:grid's own measures).
local M, GAP = 6, 3
local WORN_W, WORN_H = 10 + 20 * WORN_COLUMNS, 22 + 20 * 2
local BAG_W, BAG_H = 10 + 20 * BAG_COLUMNS, 22 + 20 * 3
local FIGURE_W = 48
local LEFT_W = FIGURE_W + GAP + WORN_W

function screens.open(p, page)
  if level.state.screen then return end
  level.state.screen = { seat = p.seat, page = page, side = "bag", at = 1, ench_at = 1, shop_at = 1 }
  level.state.held = true
end

function screens.close()
  level.state.screen = nil
  level.state.held = nil
end

function screens.is_open() return level.state.screen ~= nil end

local function owner(sc)
  return world.players[sc.seat] or nil
end

-- The item under the cursor in the bag page, and where it is.
local function chosen(sc, p)
  if sc.side == "worn" then return p.state.worn[gear.SLOTS[sc.at]], "worn", gear.SLOTS[sc.at] end
  return p.state.bag[sc.at], "bag", sc.at
end

-- The item an enchant page works on.
local function enchanting(sc, p)
  if sc.target_side == "worn" then return p.state.worn[sc.target] end
  return p.state.bag[sc.target]
end

local function say(sc, text) sc.note, sc.note_at = text, world.tick end

-- What can be done with an item: the little menu's rows, each a word and
-- what it does.
local function actions(sc, p)
  local item, side, where = chosen(sc, p)
  if not item then return {} end
  local rows = {}
  if side == "bag" then
    rows[#rows + 1] = { "EQUIP", "equip" }
  elseif items.kind(item).slot == "artifact" then
    rows[#rows + 1] = { "TAKE OFF", "take_off" }
  end
  if item.picked then rows[#rows + 1] = { "ENCHANT", "enchant" } end
  if side == "bag" then rows[#rows + 1] = { "SALVAGE  +" .. items.salvage_gold(item) .. "g", "salvage" } end
  return rows
end

local function act(sc, p, what)
  local item, side, where = chosen(sc, p)
  sc.menu = nil
  if what == "equip" then
    local slot = gear.slot_for(p, item)
    gear.equip(p, where, slot)
    if sc.at > #p.state.bag then sc.at = math.max(1, #p.state.bag) end
    say(sc, items.kind(item).name .. " worn")
  elseif what == "take_off" then
    if gear.add(p, item) then
      p.state.worn[where] = nil
      gear.changed(p)
      say(sc, items.kind(item).name .. " into the bag")
    else
      say(sc, "The bag is full")
    end
  elseif what == "enchant" then
    sc.page, sc.target_side, sc.target, sc.ench_at = "enchant", side, where, 1
  elseif what == "salvage" then
    local gold, points = gear.salvage(p, where)
    if sc.at > #p.state.bag then sc.at = math.max(1, #p.state.bag) end
    say(sc, "Salvaged: +" .. gold .. " gold" .. (points > 0 and (", +" .. points .. " points") or ""))
  end
end

-- The cursor moved by the arrows in a grid of columns, count cells long.
local function step(p, at, columns, count)
  local i = p.input
  if i:repeated("left") and (at - 1) % columns > 0 then at = at - 1 end
  if i:repeated("right") and (at - 1) % columns < columns - 1 and at < count then at = at + 1 end
  if i:repeated("up") and at > columns then at = at - columns end
  if i:repeated("down") and at + columns <= count then at = at + columns end
  return at
end

local function taking(p) return p.input:pressed("dodge") end
local function backing(p) return p.input:pressed("interact") or p.input:pressed("bag") or p.input:pressed("back") end

-- The pointer: over a panel of ours, the cursor follows it when it moves;
-- a click takes what is under it.
local function pointed(p, name)
  local pt = p.input.pointer
  if pt and pt.hud == name and pt.index then return pt.index, pt.moved, p.input:pressed("click") end
end

local function tick_bag(sc, p)
  if sc.menu then
    local rows = actions(sc, p)
    if #rows == 0 then sc.menu = nil return end
    local i, moved, clicked = pointed(p, "do")
    if i and (moved or clicked) then sc.menu_at = i end
    if p.input:repeated("up") then sc.menu_at = math.max(1, sc.menu_at - 1) end
    if p.input:repeated("down") then sc.menu_at = math.min(#rows, sc.menu_at + 1) end
    sc.menu_at = math.min(sc.menu_at, #rows)
    if taking(p) or clicked then act(sc, p, rows[sc.menu_at][2])
    elseif backing(p) then sc.menu = nil end
    return
  end
  if backing(p) then screens.close() return end
  -- The arrows: in the bag, and across to what is worn on its left.
  if sc.side == "bag" then
    if p.input:repeated("left") and (sc.at - 1) % BAG_COLUMNS == 0 then
      sc.side, sc.at = "worn", math.min(2, (sc.at - 1) // BAG_COLUMNS + 1) * WORN_COLUMNS
    else
      sc.at = step(p, sc.at, BAG_COLUMNS, gear.BAG_SIZE)
    end
  else
    if p.input:repeated("right") and sc.at % WORN_COLUMNS == 0 then
      sc.side, sc.at = "bag", (sc.at // WORN_COLUMNS - 1) * BAG_COLUMNS + 1
    else
      sc.at = step(p, sc.at, WORN_COLUMNS, #gear.SLOTS)
    end
  end
  local clicked = false
  for _, side in ipairs({ "bag", "worn" }) do
    local i, moved, click = pointed(p, side)
    if i and (moved or click) then sc.side, sc.at = side, i end
    clicked = clicked or click
  end
  if taking(p) or clicked then
    if #actions(sc, p) > 0 then sc.menu, sc.menu_at = true, 1 end
  end
end

local function tick_enchant(sc, p)
  local item = enchanting(sc, p)
  if not item or backing(p) then sc.page = "bag" return end
  sc.ench_at = step(p, sc.ench_at, 3, 9)
  local i, moved, clicked = pointed(p, "ench")
  if i and (moved or clicked) then sc.ench_at = i end
  if taking(p) or clicked then
    local slot, c = (sc.ench_at - 1) // 3 + 1, (sc.ench_at - 1) % 3 + 1
    local ok, cost = enchant.can(item, slot, c, p.state.points)
    if ok then
      p.state.points = p.state.points - cost
      enchant.raise(item, slot, c)
      if sc.target_side == "worn" then gear.changed(p) end
      local name = item.choices[slot][c]
      say(sc, enchant.ALL[name].name .. " " .. string.rep("I", item.tiers[slot]))
    else
      say(sc, cost)
    end
  end
end

local function tick_shop(sc, p)
  local goods = level.state.shop
  if backing(p) then screens.close() return end
  if #goods == 0 then return end
  if p.input:repeated("up") then sc.shop_at = math.max(1, sc.shop_at - 1) end
  if p.input:repeated("down") then sc.shop_at = math.min(#goods, sc.shop_at + 1) end
  local i, moved, clicked = pointed(p, "shop")
  if i and (moved or clicked) then sc.shop_at = i end
  if taking(p) or clicked then
    local item = goods[sc.shop_at]
    local price = items.price(item)
    if p.state.gold < price then
      say(sc, "Not enough gold")
    elseif not gear.add(p, item) then
      say(sc, "The bag is full")
    else
      p.state.gold = p.state.gold - price
      table.remove(goods, sc.shop_at)
      sc.shop_at = math.max(1, math.min(sc.shop_at, #goods))
      say(sc, "Bought: " .. items.kind(item).name)
    end
  end
end

-- Every tick while a screen is open (main.lua's on_tick): its owner's keys.
function screens.tick()
  local sc = level.state.screen
  if not sc then return false end
  local p = owner(sc)
  if not p or p.state.out then screens.close() return false end
  if sc.page == "bag" then tick_bag(sc, p)
  elseif sc.page == "enchant" then tick_enchant(sc, p)
  else tick_shop(sc, p) end
  return true
end

-- ------------------------------------------------------------- drawing

local function cell_of(item)
  if not item then return false end
  return { model = items.kind(item).model, border = items.rarity(item).color }
end

-- A plate with lines of text, its top left at x, y, at least width wide;
-- how tall it was. (A box hides a grid's or a menu's plate wherever they
-- meet, whatever is drawn first: keep plates and grids apart.)
local function plate(frame, x, y, lines, width)
  -- A line wider than the plate goes on in the next, word by word.
  local most = width - 8
  local laid = {}
  for _, line in ipairs(lines) do
    local text = ""
    for word in string.gmatch(line[1], "%S+") do
      local longer = text == "" and word or (text .. " " .. word)
      if text ~= "" and frame:text_width(longer) > most then
        laid[#laid + 1] = { text, line[2] }
        text = word
      else
        text = longer
      end
    end
    laid[#laid + 1] = { text, line[2] }
  end
  local h = #laid * 9 + 6
  for i, line in ipairs(laid) do
    frame:text(line[1], x + 4, y + 4 + (i - 1) * 9, line[2])
  end
  hud.plate(frame, x, y, width, h)
  return h
end

-- How an item compares with what the hero wears in its slot.
local function compare(p, item)
  local slot = gear.slot_for(p, item)
  local worn = p.state.worn[slot]
  if not worn or worn == item then return {} end
  local d = item.power - worn.power
  local text = d == 0 and "the same power as worn" or ((d > 0 and "+" or "") .. d .. " power to what is worn")
  return { { text, d > 0 and GOOD or d < 0 and BAD or DIM } }
end

local function tooltip(frame, p, item, x, y, width, compared)
  local lines = items.lines(item, p)
  if compared then
    for _, l in ipairs(compare(p, item)) do lines[#lines + 1] = l end
  end
  return plate(frame, x, y, lines, width)
end

-- What the keys do, at the bottom left, on a plate of its own.
local function hint(frame, text)
  local h = 4 + 7 + 4
  frame:text(text, M + 4, frame.height - M - h + 4, DIM)
  hud.plate(frame, M, frame.height - M - h, frame:text_width(text) + 8, h)
end

-- What an action just did, at the bottom in the middle, for three seconds.
local function note(frame, sc)
  if sc.note and world.tick - sc.note_at < 180 then
    local w = frame:text_width(sc.note) + 8
    local x, y = (frame.width - w) // 2, frame.height - M - 15
    frame:text(sc.note, x + 4, y + 4, GOLD)
    hud.plate(frame, x, y, w, 15)
  end
end

-- The character sheet: the hero turned, its weapons in its hands, then
-- what it wears and what the gear makes of it.
local function sheet(frame, p, sc, x, y)
  local st, worn = p.state, p.state.worn
  frame:draw(screens.MODELS[p.kind] or "hero.vvx", x + (FIGURE_W - 16) // 2, y + (WORN_H - 32) // 2,
             { rotation = { rotation = 15 }, pose = { arm_right = { pitch = 40 }, arm_left = { pitch = 30 } } })
  frame:draw(items.kind(worn.melee).model, nil, nil, { on = "hand_right" })
  local shield = items.kind(worn.armour).shield
  frame:draw(shield or items.kind(worn.ranged).model, nil, nil, { on = "hand_left" })
  local cells = {}
  for i, slot in ipairs(gear.SLOTS) do cells[i] = cell_of(worn[slot]) end
  frame:grid({ name = "worn", x = x + FIGURE_W + GAP, y = y, columns = WORN_COLUMNS, cells = cells,
               at = sc.side == "worn" and sc.at or nil, title = "WORN" })
  local s = gear.stats(p)
  local lines = {
    { "LEVEL " .. st.level .. "  XP " .. st.xp .. "/" .. (st.level * 50), TEXT },
    { "POWER " .. string.format("%.1f", gear.power(p)) .. "  ARMOR " .. st.armor .. "%", TEXT },
    { "HEALTH " .. math.max(0, st.hp) .. "/" .. st.max_hp, TEXT },
    { "DAMAGE +" .. s.melee_damage .. "/+" .. s.ranged_damage .. "%", TEXT },
    { "POINTS " .. st.points .. "  GOLD " .. st.gold, GOLD },
  }
  hud.plate(frame, x, y, FIGURE_W, WORN_H)
  plate(frame, x, y + WORN_H + GAP, lines, LEFT_W)
end

local function draw_bag(frame, sc, p)
  local right = frame.width - M - BAG_W    -- the bag's column, the tooltip under it
  local item = chosen(sc, p)
  if sc.menu then
    local rows = {}
    for i, r in ipairs(actions(sc, p)) do rows[i] = r[1] end
    frame:menu({ name = "do", x = right, y = M + BAG_H + GAP, rows = rows, at = sc.menu_at })
  end
  sheet(frame, p, sc, M, M)
  local cells = {}
  for i = 1, gear.BAG_SIZE do cells[i] = cell_of(p.state.bag[i]) end
  frame:grid({ name = "bag", x = right, y = M, columns = BAG_COLUMNS, cells = cells,
               at = sc.side == "bag" and sc.at or nil, title = "BAG " .. #p.state.bag .. "/" .. gear.BAG_SIZE })
  if item and not sc.menu then tooltip(frame, p, item, right, M + BAG_H + GAP, BAG_W, sc.side == "bag") end
  note(frame, sc)
  hint(frame, "{dodge} CHOOSE  {interact} BACK  {bag} CLOSE")
end

local function draw_enchant(frame, sc, p)
  local item = enchanting(sc, p)
  if not item then return end
  local cells = {}
  for slot = 1, 3 do
    for c = 1, 3 do
      local name, picked = item.choices[slot][c], item.picked[slot]
      cells[#cells + 1] = { icon = enchant.ALL[name].icon, count = (picked == c and item.tiers[slot] > 0) and item.tiers[slot] or nil,
                            dim = picked ~= 0 and picked ~= c, border = picked == c and GOLD or nil }
    end
  end
  tooltip(frame, p, item, M, M, 140, false)
  frame:grid({ name = "ench", x = frame.width - M - WORN_W, y = M, columns = 3, cells = cells, at = sc.ench_at,
               title = "POINTS " .. p.state.points })
  local slot, c = (sc.ench_at - 1) // 3 + 1, (sc.ench_at - 1) % 3 + 1
  local name = item.choices[slot][c]
  local e = enchant.ALL[name]
  local tier = item.picked[slot] == c and item.tiers[slot] or 0
  local lines = { { "SLOT " .. slot .. ": " .. e.name .. " " .. string.rep("I", tier), GOLD } }
  for t = 1, 3 do
    lines[#lines + 1] = { string.rep("I", t) .. "  " .. enchant.says(name, t) .. "  (" .. enchant.COST[t] .. ")",
                          t <= tier and GOOD or TEXT }
  end
  local ok, why = enchant.can(item, slot, c, p.state.points)
  lines[#lines + 1] = { ok and ("{dodge} raise for " .. why) or why, ok and TEXT or DIM }
  plate(frame, frame.width - M - 164, M + BAG_H + GAP, lines, 164)
  note(frame, sc)
  hint(frame, "{dodge} ENCHANT  {interact} BACK")
end

local function draw_shop(frame, sc, p)
  local goods = level.state.shop
  local rows = {}
  for i, item in ipairs(goods) do
    rows[i] = { text = items.kind(item).name, value = items.price(item) .. "g", dim = items.price(item) > p.state.gold }
  end
  if #rows == 0 then rows[1] = { text = "Sold out", dim = true } end
  frame:menu({ name = "shop", x = M, y = M, width = 150, title = "THE MERCHANT", rows = rows, at = sc.shop_at })
  local item = goods[sc.shop_at]
  if item then tooltip(frame, p, item, frame.width - M - 144, M, 144, true) end
  -- The purse and the bag's room, on a plate over the keys' own.
  local purse = tostring(p.state.gold) .. " gold   bag " .. #p.state.bag .. "/" .. gear.BAG_SIZE
  local py = frame.height - M - 15 - GAP - 15
  frame:icon("coin", M + 4, py + 5)
  frame:text(purse, M + 12, py + 4, GOLD)
  hud.plate(frame, M, py, 12 + frame:text_width(purse) + 4, 15)
  note(frame, sc)
  hint(frame, "{dodge} BUY  {interact} LEAVE")
end

-- Draws the open screen (main.lua's on_draw, before the HUD).
function screens.draw(frame)
  local sc = level.state.screen
  if not sc then return end
  local p = owner(sc)
  if not p then return end
  if sc.page == "bag" then draw_bag(frame, sc, p)
  elseif sc.page == "enchant" then draw_enchant(frame, sc, p)
  else draw_shop(frame, sc, p) end
end

return screens
