-- The ruins: a camp with a merchant, rooms of foes, chests. The kit
-- (c.kit in conf.lua) walks the heroes, swings their weapons and moves
-- the foes. This file builds the ruins and wires the game's own files
-- together:
--   items.lua    every piece of gear: weapons, armour, artifacts
--   loot.lua     what falls from a foe or a chest, the merchant's goods
--   enchant.lua  enchantments: three slots of three, raised with points
--   gear.lua     what a hero wears and what it makes of the hero
--   screens.lua  the bag, the character sheet, enchanting, the merchant
--   hud.lua      health, potion, artifacts, arrows, power, gold
-- Change anything you like. level:players() lists everyone playing;
-- thing.seat is set only on a player, so it tells players from things.

local items = require("items")
local loot = require("loot")
local gear = require("gear")
local screens = require("screens")
local hud = require("hud")

local RAISE = 90          -- ticks a friend holds INTERACT beside one down to raise it
local ALL_DOWN = 150      -- ticks every hero lies down before a life is lost
local XP_PER_LEVEL = 50   -- experience for the next level: this times the level

-- Experience: a level up gives an enchant point and heals a little.
local function gain(p, xp)
  local st = p.state
  st.xp = st.xp + xp
  while st.xp >= st.level * XP_PER_LEVEL do
    st.xp = st.xp - st.level * XP_PER_LEVEL
    st.level = st.level + 1
    st.points = st.points + 1
    st.leveled_at = world.tick
  end
end

-- Something falls: a hero lies down; a foe gives its killer experience
-- (and leech its health), and drops what its loot table rolls.
function on_death(thing, by, weapon)
  if thing.seat then
    thing.state.down_at = world.tick
    thing.state.raised = 0
  elseif thing.families.foes then
    if by and by.seat then
      gain(by, thing.props.xp)
      local leech = by.state.stats and by.state.stats.leech or 0
      if leech > 0 then by.state.hp = math.min(by.state.max_hp, by.state.hp + leech) end
    end
    loot.drop(thing.props.loot, thing.x, thing.y, thing.props.power)
  end
end

-- An arrow that hits may come back to its archer (the Plenty enchantment).
function on_hit(thing, by, damage, weapon)
  if by and by.seat and by.state.worn and weapon == items.kind(by.state.worn.ranged).weapon then
    if math.random(100) <= ((by.state.stats or {}).plenty or 0) then gear.add_arrows(by, 1) end
  end
end

-- Pickups: gold, arrows, an item into the bag while there is room.
function on_touch(a, b, where)
  if not a.seat or not a.state.worn then return end
  if b.kind == "coin" then
    a.state.gold = a.state.gold + b.props.gold
    a.state.score = a.state.score + b.props.gold
    b:remove()
  elseif b.kind == "quiver" then
    gear.add_arrows(a, b.state.arrows or 6)
    b:remove()
  elseif b.kind == "loot" and gear.add(a, b.state.item) then
    a.state.found = { name = items.kind(b.state.item).name, at = world.tick }
    b:remove()
  end
end

-- INTERACT: a chest opens once, the merchant shows his goods.
function on_interact(thing, by)
  if thing.kind == "chest" and not thing.state.open then
    thing.state.open = true
    loot.drop("chest", thing.x, thing.y - 18, thing.props.power or 2, loot.CHEST_ROLLS)
  elseif thing.kind == "merchant" then
    screens.open(by, "shop")
  end
end

-- Heroes down and up again: a friend standing close holding INTERACT
-- raises one; with everyone down, each loses a life and stands up at the
-- start, and with no lives left is out.
local function heroes_down()
  local standing, down = {}, {}
  for _, p in ipairs(level:players()) do
    if p.state.down_at then down[#down + 1] = p else standing[#standing + 1] = p end
  end
  if #down > 0 and #standing == 0 and world.tick - down[1].state.down_at >= ALL_DOWN then
    for _, p in ipairs(down) do
      p.state.down_at, p.state.raised = nil, nil
      p.state.lives = p.state.lives - 1
      if p.state.lives <= 0 then
        p.state.out = true
      else
        p:place(level.arrived)
        p.state.hp = p.state.max_hp // 2
      end
    end
    if #level:players() == 0 then world:lose() end
    return
  end
  for _, d in ipairs(down) do
    local helped = false
    for _, s in ipairs(standing) do
      if s:near(d, 24) and s.input:held("interact") then helped = true end
    end
    d.state.raised = helped and d.state.raised + 1 or 0
    if d.state.raised >= RAISE then
      d.state.down_at, d.state.raised = nil, nil
      d.state.hp = d.state.max_hp // 2
    end
  end
end

-- A potion: half the most health back, then it waits (hud.lua's numbers).
local function drink(p)
  local st = p.state
  if st.hp >= st.max_hp or world.tick - (st.potion_at or -hud.POTION_COOLDOWN) < hud.POTION_COOLDOWN then return end
  st.hp = math.min(st.max_hp, st.hp + st.max_hp * hud.POTION_HEAL // 100)
  st.potion_at = world.tick
end

function on_tick()
  for _, p in ipairs(level:players()) do
    gear.start(p)
    gear.tick(p)
  end
  if screens.tick() then return end       -- a screen open holds the game
  heroes_down()
  for _, p in ipairs(level:players()) do
    if not p.state.down_at then
      if p.input:pressed("potion") then drink(p) end
      for _, slot in ipairs(gear.ARTIFACTS) do
        if p.input:pressed(slot) then gear.use(p, slot) end
      end
      if p.input:pressed("bag") then screens.open(p, "bag") end
    end
  end
  -- Every foe gone: the ruins are cleared, the run won a little later.
  if level:count("foes") == 0 then
    level.state.cleared = level.state.cleared or world.tick
    if world.tick - level.state.cleared == 240 then world:win() end
  end
end

function on_world_end(result)
  world.state.over = { result = result, at = world.tick }
end

-- ------------------------------------------------------------ the picture

-- Kinds without a behavior the script draws itself (as the chests).
local DRAWN = { merchant = "merchant.vvx", stall = "camp/stall.vvx", campfire = "camp/campfire.vvx" }

local TEXT, GOLD, RED = { 236, 230, 214 }, { 240, 196, 72 }, { 226, 58, 48 }
local QUIET = { 190, 184, 170 }

-- The keys, shown for the first ten seconds.
local function show_keys(frame)
  if world.tick >= 600 or screens.is_open() then return end
  -- The mouse walks and fights (the keys attack and shoot do too, unsaid).
  local lines = { "{click} WALK, STRIKE  {back} SHOOT  {dodge} DODGE",
                  "{potion} POTION  {artifact1} {artifact2} {artifact3} ARTIFACTS  {bag} BAG  {interact} OPEN, TALK" }
  -- One plate under both lines, each in its middle, 3 clear all round.
  local wide = math.max(frame:text_width(lines[1]), frame:text_width(lines[2]))
  local w, h = wide + 8, 4 + 7 + 3 + 7 + 4
  -- Over the slots at the bottom, clear of level, health and gold at the top.
  local x, y = (frame.width - w) // 2, frame.height - 4 - hud.HOTBAR - 5 - h
  for i, line in ipairs(lines) do
    frame:text(line, x + (w - frame:text_width(line)) // 2, y + 4 + 10 * (i - 1), QUIET)
  end
  hud.plate(frame, x, y, w, h)
end

-- What a hero just found or learned, over its head.
local function news(frame, p)
  local st = p.state
  local text, at
  if st.leveled_at and world.tick - st.leveled_at < 120 then text, at = "LEVEL UP!", st.leveled_at end
  if st.found and world.tick - st.found.at < 120 then text, at = st.found.name, st.found.at end
  if not text then return end
  local x, y = frame:to_screen(p, 40 + (world.tick - at + frame.alpha) / 8)
  if x then frame:text(text, x - frame:text_width(text) // 2, y, GOLD) end
end

function on_draw(frame)
  screens.draw(frame)
  show_keys(frame)
  if not screens.is_open() then hud.draw(frame) end
  for _, p in ipairs(level:players()) do
    news(frame, p)
    -- A shield worn shows on the arm, but not while the bow is drawn.
    local worn = p.state.worn
    local shield = worn and items.kind(worn.armour).shield
    if shield and p.attacking ~= items.kind(worn.ranged).weapon then frame:model(shield, p, { on = "hand_left" }) end
  end
  -- The things the script draws: the chests open or shut, the merchant,
  -- the camp, the items lying about (turning, lit in their rarity's color).
  for _, c in ipairs(level:things("chest")) do frame:model("chest.vvx", c, c.state.open and 1 or 0) end
  for kind, model in pairs(DRAWN) do
    for _, t in ipairs(level:things(kind)) do frame:model(model, t) end
  end
  for _, f in ipairs(level:things("campfire")) do
    frame:light(f, 90 + 6 * math.sin((world.tick + frame.alpha) / 7), { 255, 150, 70 })
  end
  for _, t in ipairs(level:things("loot")) do
    local item = t.state.item
    frame:model(items.kind(item).model, t, 0, { rotation = ((world.tick + frame.alpha) * 2) % 360 })
    if items.kind(item).rarity ~= "common" then frame:light(t, 28, items.rarity(item).color) end
  end
  local over = world.state.over
  if over then
    local text = over.result == "won" and "THE RUINS ARE CLEAR" or "GAME OVER"
    local x = math.floor((frame.width - frame:text_width(text, 2)) / 2)
    frame:drop_in(text, x, frame.height / 2 - 20, world.tick - over.at + frame.alpha, over.result == "won" and GOLD or RED, 2)
  end
end

-- ------------------------------------------------------------- the ruins

local FLOOR, CAMP, WALL, RUBBLE = "#55505c", "#4f5f3e", "#7a7480", "#6a6470"

-- A wall from x0, y0 to x1, y1 (one of them the same), with gaps: each
-- gap from, to along it.
local function wall(x0, y0, x1, y1, gaps)
  local function solid(a, b)
    if x0 == x1 then level:fill(x0, a, 3, x0 + 5, b, 16, WALL) else level:fill(a, y0, 3, b, y0 + 5, 16, WALL) end
  end
  local from = x0 == x1 and y0 or x0
  local to = x0 == x1 and y1 or x1
  for _, g in ipairs(gaps or {}) do
    if g[1] > from then solid(from, g[1] - 1) end
    from = g[2] + 1
  end
  if from <= to then solid(from, to) end
end

-- A broken pillar, its top fallen beside it.
local function pillar(x, y, height)
  level:fill(x, y, 3, x + 7, y + 7, 2 + height, WALL)
  level:fill(x + 9, y + 2, 3, x + 14, y + 5, 5, RUBBLE)
end

-- The ruins: the camp in the south-west corner, a hall east of it, a
-- court north of it and the keep in the north-east, walls with gaps
-- between them.
function on_level_start(how)
  music:play("night_patrol")
  local w, d = level.size.x, level.size.y
  level:fill(0, 0, 0, w - 1, d - 1, 2, FLOOR)
  level:fill(0, 0, 2, 159, 169, 2, CAMP)                      -- the camp's grass
  wall(0, 0, w - 1, 0)                                         -- the outer walls
  wall(0, d - 6, w - 1, d - 6)
  wall(0, 0, 0, d - 1)
  wall(w - 6, 0, w - 6, d - 1)
  wall(160, 0, 160, d - 1, { { 70, 115 }, { 260, 300 } })      -- the camp and court | the hall and keep
  wall(0, 170, 160, 170, { { 60, 105 } })                      -- the camp | the court
  wall(166, 200, w - 1, 200, { { 270, 315 } })                 -- the hall | the keep
  pillar(220, 60, 20)
  pillar(330, 130, 8)
  pillar(60, 250, 14)
  pillar(260, 300, 20)
  -- The camp.
  level:spawn("stall", 48, 130)
  level:spawn("merchant", 48, 112)                            -- in front of his stall
  level:spawn("campfire", 92, 80)
  level:spawn("chest", 130, 30)
  -- The foes, room by room, and a chest in the keep.
  level:spawn("mossback", 240, 110)
  level:spawn("mossback", 300, 60)
  level:spawn("hexer", 360, 150)
  level:spawn("mossback", 70, 300)
  level:spawn("hexer", 120, 320)
  level:spawn("mossback", 260, 260)
  level:spawn("mossback", 330, 300)
  level:spawn("hexer", 380, 330)
  level:spawn("chest", 390, 250)
  level.state.shop = loot.stock(2)
end
