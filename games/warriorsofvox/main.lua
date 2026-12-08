-- Warriors of Vox's rules. The RPG kit (c.kit in conf.lua) walks the heroes,
-- swings their weapons, flies the arrows and moves the foes; this file
-- says what it all means and wires the game's own files together:
--   items.lua    every piece of gear: weapons, armour, artifacts
--   loot.lua     what falls from a foe, a lord or a chest, the merchant's goods
--   enchant.lua  enchantments: three slots of three, raised with points
--   gear.lua     what a hero wears and what it makes of the hero
--   screens.lua  the bag, the character sheet, enchanting, the merchant
--   hud.lua      health, potion, artifacts, arrows, power, gold
-- The camp (levels/camp.toml) has the merchant and a gate to each
-- mission; a mission (levels/crypt.toml, levels/ruin.toml) is laid from
-- its pool of rooms anew at every visit and ends with its lord, whose
-- fall opens the waygate home. Both lords down, the run is won.

local items = require("items")
local loot = require("loot")
local gear = require("gear")
local screens = require("screens")
local hud = require("hud")

local RAISE = 90          -- ticks a friend holds INTERACT beside one down to raise it
local ALL_DOWN = 150      -- ticks every hero lies down before a life is lost
local XP_PER_LEVEL = 50   -- experience for the next level: this times the level
local LAVA_EVERY = 20     -- ticks between the lava's bites
local LAVA_BITE = 9       -- what each bite takes
local AUTOSAVE = 3         -- the slot the game saves itself in (c.saves.slots)
local LORD_GOLD = 150     -- gold to every hero when a mission's lord falls
local MISSIONS = { crypt = "THE CRYPT", ruin = "THE RUIN" }
local LORDS = { warden = { name = "THE WARDEN", drop = "warden_axe", slam = "warden_slam" },
                ember_lord = { name = "THE EMBER LORD", drop = "magma_blade", slam = "lord_ring" } }

-- The levels' song: asked on every level, it plays on. The camp restocks
-- the merchant, his goods the better the more lords have fallen.
function on_level_start(how)
  music:play("night_patrol")
  world.state.cleared = world.state.cleared or {}
  level.state.started = world.tick
  if level.name == "camp" then
    local fallen = 0
    for _ in pairs(world.state.cleared) do fallen = fallen + 1 end
    level.state.shop = loot.stock(2 + 2 * fallen)
    -- Back from a mission, the game saves itself in the last slot (the
    -- first two are the player's own; a run just begun saves nothing, or
    -- beginning anew would take the last run's place).
    if world.state.been_out then
      local best = 1
      for _, p in ipairs(world.players) do
        if p and p.state.level and p.state.level > best then best = p.state.level end
      end
      world:save(AUTOSAVE, { label = ("Camp, level %d, %d of 2 lords down"):format(best, fallen) })
    end
  else
    world.state.been_out = true
  end
end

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

-- A lord falls: its blade and its loot, gold for every hero, the mission
-- cleared and its waygate home open.
local function lord_down(thing)
  local lord = LORDS[thing.kind]
  loot.drop(thing.props.loot, thing.x, thing.y, thing.props.power, loot.LORD_ROLLS)
  local t = level:spawn("loot", thing.x, thing.y, { state = { item = items.new(lord.drop, thing.props.power) } })
  t:launch({ x = 0, y = -1 }, 30, 10)
  for _, p in ipairs(level:players()) do
    p.state.gold = p.state.gold + LORD_GOLD
  end
  world.state.cleared[level.name] = true
  level.state.lord_down = world.tick
  for _, g in ipairs(level:things("waygate")) do g.state.open = true end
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
    if thing.families.lords then lord_down(thing) else loot.drop(thing.props.loot, thing.x, thing.y, thing.props.power) end
  end
end

-- An arrow that hits may come back to its archer (the Plenty enchantment).
function on_hit(thing, by, damage, weapon)
  if by and by.seat and by.state.worn and weapon == items.kind(by.state.worn.ranged).weapon then
    if math.random(100) <= ((by.state.stats or {}).plenty or 0) then gear.add_arrows(by, 1) end
  end
end

-- Pickups: gold, arrows, an item into the bag while there is room; a
-- camp's gate leads to its mission, an open waygate home.
function on_touch(a, b, where)
  if not a.seat or not a.state.worn or a.state.down_at then return end
  if b.kind == "coin" then
    a.state.gold = a.state.gold + b.props.gold
    b:remove()
  elseif b.kind == "quiver" then
    gear.add_arrows(a, b.state.arrows or 6)
    b:remove()
  elseif b.kind == "loot" and gear.add(a, b.state.item) then
    a.state.found = { name = items.kind(b.state.item).name, at = world.tick }
    b:remove()
  elseif b.kind == "gate" then
    world:go_to(b.props.to, { fade = 0.8 })
  elseif b.kind == "waygate" and b.state.open then
    world:go_to("camp", "home", { fade = 0.8 })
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

-- Off the edge of a room: back where the heroes came in, a little hurt.
function on_fall_out(thing)
  if thing.seat then
    thing:place(level.arrived)
    thing.state.hp = math.max(1, thing.state.hp - 20)
  end
end

-- Heroes down and up again: a friend standing close holding INTERACT
-- raises one; with everyone down, each loses a life and stands up where
-- they came in, and with no lives left is out.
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
      if world.tick % LAVA_EVERY == 0 and p:in_block("hazard") then p:hurt(LAVA_BITE) end
    end
  end
  -- A lord's full health, for its bar.
  for kind in pairs(LORDS) do
    for _, t in ipairs(level:things(kind)) do t.state.full = t.state.full or t.state.hp end
  end
  -- Both lords down: back in the camp the run is won.
  if level.name == "camp" and world.state.cleared.crypt and world.state.cleared.ruin then
    level.state.won = level.state.won or world.tick
    if world.tick - level.state.won == 240 then world:win() end
  end
end

function on_world_end(result)
  world.state.over = { result = result, at = world.tick }
end

-- ------------------------------------------------------------ the picture

-- Kinds without a behavior the script draws itself.
local DRAWN = { merchant = "merchant.vvx", stall = "camp/stall.vvx", campfire = "decor/campfire.vvx" }

local TEXT, GOLD, RED = { 236, 230, 214 }, { 240, 196, 72 }, { 226, 58, 48 }
local BAR_BACK = { 52, 26, 28 }
local QUIET = { 190, 184, 170 }

-- The keys, shown for the first ten seconds in the camp.
local function show_keys(frame)
  if world.tick >= 600 or screens.is_open() or level.name ~= "camp" then return end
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

-- A mission's name as it begins, a lord's fall as it happens.
local function banner(frame)
  local text, since
  local started = level.state.started or 0
  if level.state.lord_down and world.tick - level.state.lord_down < 240 then
    text, since = "THE WAY HOME IS OPEN", world.tick - level.state.lord_down
  elseif MISSIONS[level.name] and world.tick - started < 180 then
    text, since = MISSIONS[level.name], world.tick - started
  end
  if not text then return end
  local x = math.floor((frame.width - frame:text_width(text, 2)) / 2)
  -- Over the heroes' heads, under a lord's health.
  frame:drop_in(text, x, 40, since + frame.alpha, GOLD, 2)
end

-- A lord's health along the top, and a ring on the floor round it that
-- fills as its blow all round winds up. True while a lord's health shows.
local function lords(frame)
  local shown = false
  for kind, lord in pairs(LORDS) do
    for _, t in ipairs(level:things(kind)) do
      local seen = false
      for _, p in ipairs(level:players()) do seen = seen or p:near(t, 240) end
      -- (Not over the bag or the merchant: an open screen has the picture.)
      if seen and t.state.full and not screens.is_open() then
        shown = true
        local bw = 180
        local x = (frame.width - bw) // 2
        frame:text(lord.name, x, 16, TEXT)
        frame:bar(x, 26, bw, 6, math.max(0, t.state.hp) / t.state.full, RED, BAR_BACK)
      end
      if t.phase == "windup" and t.attacking == lord.slam then
        local filled = 1 - t.phase_left / 64
        local r = kind == "warden" and 44 or 52
        for i = 0, 79 do
          local a = i / 80 * math.pi * 2
          local lit = i / 80 <= filled
          frame:cube(t.x + math.cos(a) * r, t.y + math.sin(a) * r, t.z + 1, lit and { 255, 80, 40 } or { 120, 40, 30 }, lit and 1 or 0.3)
        end
      end
      frame:light(t, 40, kind == "warden" and { 255, 90, 40 } or { 255, 130, 50 })
    end
  end
  return shown
end

-- Sparks over a fire: a dozen glowing voxels, each rising from the
-- flames on its own wavering way and going out, again and again, each at
-- its own moment. Only drawn: worked out from the tick, nothing kept.
local SPARKS, SPARK_LIFE, SPARK_RISE = 12, 110, 46
local function sparks(frame, fire)
  local now = world.tick + frame.alpha
  for i = 1, SPARKS do
    local age = (now + i * 37) % SPARK_LIFE / SPARK_LIFE        -- 0 new, 1 gone
    local round = math.floor((now + i * 37) / SPARK_LIFE)        -- which of its flights
    local turn = i * 2.4 + round * 1.7
    local out = 2 + (i * 5 + round * 3) % 5                      -- how far from the middle it starts
    local sway = math.sin(now / 11 + i) * (1 + 3 * age)
    local x = fire.x + math.cos(turn) * out + sway
    local y = fire.y + math.sin(turn) * out + math.cos(now / 13 + i * 2) * (1 + 2 * age)
    local z = fire.z + 12 + SPARK_RISE * age * (0.6 + (i % 4) * 0.15)
    -- Bright yellow as it leaves the flames, red and faint as it goes out.
    local fade = 1 - age
    frame:cube(math.floor(x), math.floor(y), math.floor(z), { 255, math.floor(110 + 130 * fade), math.floor(40 + 60 * fade), math.floor(255 * math.min(1, fade * 1.6)) }, fade)
  end
end

function on_draw(frame)
  screens.draw(frame)
  show_keys(frame)
  local lord_shown = lords(frame)
  if not screens.is_open() then
    hud.draw(frame)
    -- (A mission's name never falls across a lord's health.)
    if not lord_shown then banner(frame) end
  end
  for _, p in ipairs(level:players()) do
    news(frame, p)
    -- A shield worn shows on the arm, but not while the bow is drawn.
    local worn = p.state.worn
    local shield = worn and items.kind(worn.armour).shield
    if shield and p.attacking ~= items.kind(worn.ranged).weapon then frame:model(shield, p, { on = "hand_left" }) end
  end
  -- The things the script draws: chests open or shut, the merchant, the
  -- camp, the gates (raised), the waygates (alight once open), the items
  -- lying about (turning, lit in their rarity's color).
  for _, c in ipairs(level:things("chest")) do frame:model("decor/chest.vvx", c, c.state.open and 1 or 0) end
  for kind, model in pairs(DRAWN) do
    for _, t in ipairs(level:things(kind)) do frame:model(model, t) end
  end
  for _, g in ipairs(level:things("gate")) do frame:model("decor/gate.vvx", g, 1) end
  for _, g in ipairs(level:things("waygate")) do
    frame:model("decor/waygate.vvx", g, g.state.open and 1 or 0)
    if g.state.open then frame:light(g, 80, { 110, 180, 255 }) end
  end
  for _, f in ipairs(level:things("campfire")) do
    frame:light(f, 110 + 8 * math.sin((world.tick + frame.alpha) / 7), { 255, 150, 70 })
    sparks(frame, f)
  end
  for _, t in ipairs(level:things("loot")) do
    local item = t.state.item
    frame:model(items.kind(item).model, t, 0, { rotation = ((world.tick + frame.alpha) * 2) % 360 })
    if items.kind(item).rarity ~= "common" then frame:light(t, 28, items.rarity(item).color) end
  end
  local over = world.state.over
  if over then
    local text = over.result == "won" and "THE DEEP IS QUIET" or "THE DEEP KEEPS YOU"
    local x = math.floor((frame.width - frame:text_width(text, 2)) / 2)
    frame:drop_in(text, x, frame.height / 2 - 20, world.tick - over.at + frame.alpha, over.result == "won" and GOLD or RED, 2)
  end
end
