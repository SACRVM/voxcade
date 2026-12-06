-- The room: stone walls, goblins, a slinger, a chest. The kit (c.kit in
-- conf.lua) walks the heroes, swings their swords and moves the enemies.
-- This file builds the room and says what things mean: gold for an
-- enemy, what it drops, the chest, a potion, raising a friend, a life
-- lost, the HUD. Change anything you like.
-- level:players() lists everyone playing. thing.seat is set only on a
-- player, so it tells players from other things.

local MAX_HP = 100        -- keep it as hp in c.state.player (conf.lua)
local RAISE = 90          -- ticks a friend holds INTERACT beside one down to raise it
local ALL_DOWN = 150      -- ticks every hero lies down before a life is lost
local POTION = 40         -- what a potion heals

-- A drop thrown out from where something fell.
local function drop(kind, x, y)
  local t = level:spawn(kind, x, y)
  local a = math.random() * math.pi * 2
  t:launch({ x = math.cos(a), y = math.sin(a) }, 30 + math.random() * 30, 6)
end

-- Something falls: a hero lies down; an enemy drops gold (and now and
-- then a potion).
function on_death(thing, by, weapon)
  if thing.seat then
    thing.state.down_at = world.tick
    thing.state.raised = 0
  elseif thing.families.enemies then
    for _ = 1, thing.props.worth // 10 do drop("coin", thing.x, thing.y) end
    if math.random() < 0.2 then drop("potion", thing.x, thing.y) end
  end
end

-- Loot: gold is the score; a potion into the bag while there is room.
function on_touch(a, b, where)
  if not a.seat then return end
  if b.kind == "coin" then
    a.state.score = a.state.score + b.props.gold
    b:remove()
  elseif b.kind == "potion" and a:take("potion") > 0 then
    b:remove()
  end
end

-- The chest opens once: a potion and gold.
function on_interact(thing, by)
  if thing.kind == "chest" and not thing.state.open then
    thing.state.open = true
    drop("potion", thing.x, thing.y - 10)
    for _ = 1, 3 do drop("coin", thing.x, thing.y - 10) end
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
        p.state.hp = MAX_HP // 2
      end
    end
    if #level:players() == 0 then world:lose() end
    return
  end
  for _, d in ipairs(down) do
    local helped = false
    for _, s in ipairs(standing) do
      local dx, dy = s.x - d.x, s.y - d.y
      if dx * dx + dy * dy <= 14 * 14 and s.input:held("interact") then helped = true end
    end
    d.state.raised = helped and d.state.raised + 1 or 0
    if d.state.raised >= RAISE then
      d.state.down_at, d.state.raised = nil, nil
      d.state.hp = MAX_HP // 2
    end
  end
end

function on_tick()
  heroes_down()
  for _, p in ipairs(level:players()) do
    -- INTERACT with nothing to open drinks a potion.
    local inv = p.state.inventory
    if not p.state.down_at and p.input:pressed("interact") and (inv.potion or 0) > 0 and p.state.hp < MAX_HP then
      inv.potion = inv.potion - 1
      p.state.hp = math.min(MAX_HP, p.state.hp + POTION)
    end
  end
  -- Every enemy gone: the room is won.
  if level:count("enemies") == 0 and not world.state.over then world:win() end
end

function on_world_end(result)
  world.state.over = { result = result, at = world.tick }
end

-- The HUD: each hero's health, gold and bag in a corner of its own.
local TEXT, GOLD, RED, DARK = { 236, 226, 200 }, { 240, 196, 72 }, { 226, 58, 48 }, { 22, 18, 20 }

local function corner(frame, seat, p)
  local w = 74
  local x = (seat == 1 or seat == 3) and 4 or frame.width - w - 4
  local y = seat <= 2 and 4 or frame.height - 30
  local s = p.state
  if s.out then
    frame:text("OUT", x, y, RED)
    return
  end
  frame:text("P" .. seat, x, y, TEXT)
  frame:bar(x + 14, y + 1, w - 14, 5, math.max(0, s.hp) / MAX_HP, RED, DARK)
  frame:icon("coin", x, y + 10)
  frame:text(tostring(s.score), x + 8, y + 10, GOLD)
  local bag = "^" .. (s.inventory.bow or 0) .. "  +" .. (s.inventory.potion or 0)
  frame:text(bag, x + w - frame:text_width(bag), y + 10, TEXT)
  if s.down_at then frame:text("DOWN!", x, y + 19, RED) end
end

-- The keys, shown for the first ten seconds.
local function show_keys(frame)
  if world.tick >= 600 then return end
  local lines = { "ARROWS MOVE   {attack} SWORD   {shoot} BOW", "{dodge} DODGE   {interact} OPEN, RAISE, DRINK" }
  for i, line in ipairs(lines) do
    local w, y = frame:text_width(line), frame.height - 40 + 11 * i
    local x = math.floor((frame.width - w) / 2 + 0.5)
    frame:text(line, x, y, TEXT)
    frame:box(x - 3, y - 2, w + 6, 11, DARK)
  end
end

function on_draw(frame)
  show_keys(frame)
  for seat, p in ipairs(world.players) do
    if p then corner(frame, seat, p) end
  end
  -- The chest is the script's: it draws it, open or shut.
  for _, c in ipairs(level:things("chest")) do frame:model("chest.vvx", c, c.state.open and 1 or 0) end
  local over = world.state.over
  if over then
    local text = over.result == "won" and "ROOM CLEARED" or "GAME OVER"
    local x = math.floor((frame.width - frame:text_width(text, 2)) / 2)
    frame:drop_in(text, x, frame.height / 2 - 20, world.tick - over.at + frame.alpha, over.result == "won" and GOLD or RED, 2)
  end
end

-- The room: a stone floor, walls round it and a wall across with a gap,
-- the enemies behind it, the chest in a corner.
function on_level_start(how)
  music:play("night_patrol")
  local w, d = level.size.x, level.size.y
  level:fill(0, 0, 0, w - 1, d - 1, 2, "#4a4652")
  level:fill(0, 0, 3, w - 1, 5, 16, "#6b6470")
  level:fill(0, d - 6, 3, w - 1, d - 1, 16, "#6b6470")
  level:fill(0, 0, 3, 5, d - 1, 16, "#6b6470")
  level:fill(w - 6, 0, 3, w - 1, d - 1, 16, "#6b6470")
  level:fill(6, 100, 3, 150, 105, 16, "#6b6470")
  level:spawn("goblin", 60, 150)
  level:spawn("goblin", 100, 160)
  level:spawn("goblin", 190, 130)
  level:spawn("slinger", 120, 180)
  level:spawn("chest", 215, 30)
end
