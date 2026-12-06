-- Voxdeep's rules. The RPG kit (conf.lua) walks the heroes, swings their
-- swords, flies the arrows and sends the goblins; this file says what it
-- all means: gold for a goblin, what it drops, chests, potions, a friend
-- raised, the gate that opens once a room is cleared, the warden, a life
-- lost, the HUD.

local MAX_HP = 100            -- keep it as hp in c.state.player (conf.lua)
local RAISE = 90              -- ticks a friend holds INTERACT beside one down to raise it
local RAISED_HP = 40          -- what a raised hero stands up with
local ALL_DOWN = 150          -- ticks every hero lies down before a life is lost
local POTION = 40             -- what a potion heals
local NEAR = 14               -- how near a friend stands to raise one, voxels

-- The levels' song: asked on every level, it plays on.
function on_level_start(how)
  music:play("night_patrol")
  level.state.cleared = false
end

-- A drop thrown out from where something fell.
local function drop(kind, x, y)
  local t = level:spawn(kind, x, y)
  local a = math.random() * math.pi * 2
  t:launch({ x = math.cos(a), y = math.sin(a) }, 30 + math.random() * 30, 6)
end

-- Something falls: a hero lies down (main.lua raises it or loses a life);
-- an enemy gives its worth as gold and drops what it drops.
function on_death(thing, by, weapon)
  if thing.seat then
    thing.state.down_at = world.tick
    thing.state.raised = 0
    return
  end
  if not thing.families.enemies then return end
  for _ = 1, math.max(1, thing.props.worth // 10) do drop("coin", thing.x, thing.y) end
  if math.random() < 0.15 then drop("potion", thing.x, thing.y) end
  if math.random() < 0.25 then drop("quiver", thing.x, thing.y) end
  if thing.kind == "warden" then
    world.state.warden_down = world.tick
    drop("axe_drop", thing.x, thing.y)
  end
end

-- Loot: gold is the score; a potion and arrows into the bag while there
-- is room; the axe in hand.
function on_touch(a, b, where)
  if not a.seat then return end
  if b.kind == "coin" then
    a.state.score = a.state.score + b.props.gold
    b:remove()
  elseif b.kind == "potion" then
    if a:take("potion") > 0 then b:remove() end
  elseif b.kind == "quiver" then
    if a:take("bow", b.props.arrows) > 0 then b:remove() end
  elseif b.kind == "axe_drop" then
    a.state.attacks = { attack = "axe" }
    b:remove()
  elseif b.kind == "gate" and b.state.open then
    world:go_to(level.next or b.props.to)
  end
end

-- A chest opens once, and out comes what it gives.
function on_interact(thing, by)
  if thing.kind == "chest" and not thing.state.open then
    thing.state.open = true
    level:sound("pickup", thing)
    drop(thing.props.gives, thing.x, thing.y - 10)
    for _ = 1, 3 do drop("coin", thing.x, thing.y - 10) end
  end
end

-- Every hero down: a life each, back at the room's entrance; with none
-- left a hero is out, and with everyone out the run is lost.
local function all_down(heroes)
  for _, p in ipairs(heroes) do
    p.state.down_at, p.state.raised = nil, nil
    p.state.lives = p.state.lives - 1
    if p.state.lives <= 0 then
      p.state.out = true
    else
      p:place(level.arrived)
      p.state.hp = MAX_HP // 2
      p.state.invulnerable = 120
    end
  end
  if #level:players() == 0 then world:lose() end
end

-- A friend standing beside one down and holding INTERACT raises it.
local function raise(heroes)
  local standing, down = {}, {}
  for _, p in ipairs(heroes) do
    if p.state.down_at then down[#down + 1] = p else standing[#standing + 1] = p end
  end
  if #down == 0 then return end
  if #standing == 0 then
    if world.tick - down[1].state.down_at >= ALL_DOWN then all_down(down) end
    return
  end
  for _, d in ipairs(down) do
    local helped = false
    for _, s in ipairs(standing) do
      local dx, dy = s.x - d.x, s.y - d.y
      if dx * dx + dy * dy <= NEAR * NEAR and s.input:held("interact") then helped = true end
    end
    d.state.raised = helped and d.state.raised + 1 or 0
    if d.state.raised >= RAISE then
      d.state.down_at, d.state.raised = nil, nil
      d.state.hp = RAISED_HP
      d.state.invulnerable = 90
    end
  end
end

-- INTERACT with nothing to open drinks a potion.
local function drink(p)
  local inv = p.state.inventory
  if not p.state.down_at and p.input:pressed("interact") and (inv.potion or 0) > 0 and p.state.hp < MAX_HP then
    inv.potion = inv.potion - 1
    p.state.hp = math.min(MAX_HP, p.state.hp + POTION)
    level:sound("pickup", p)
  end
end

function on_tick()
  local heroes = level:players()
  raise(heroes)
  for _, p in ipairs(heroes) do drink(p) end
  -- The room cleared: its gates open.
  if not level.state.cleared and level:count("enemies") == 0 then
    level.state.cleared = true
    for _, g in ipairs(level:things("gate")) do g.state.open = true end
  end
  if world.state.warden_down and world.tick - world.state.warden_down >= 180 then
    world.state.warden_down = nil
    world:win()
  end
end

function on_world_end(result)
  world.state.over = { result = result, at = world.tick }
end

-- The HUD: each hero's corner (health, gold, arrows, potions), the
-- warden's health, a warning under its slam, what the keys do at first.
local TEXT, GOLD, RED, DARK = { 236, 226, 200 }, { 240, 196, 72 }, { 226, 58, 48 }, { 22, 18, 20 }
local TINT = { { 220, 70, 60 }, { 80, 130, 230 }, { 90, 190, 90 }, { 230, 190, 70 } }

local function corner(frame, seat, p)
  local w = 74
  local x = (seat == 1 or seat == 3) and 4 or frame.width - w - 4
  local y = seat <= 2 and 4 or frame.height - 30
  local s = p.state
  if s.out then
    frame:text("OUT", x, y, RED)
    return
  end
  frame:text("P" .. seat, x, y, TINT[seat])
  frame:bar(x + 14, y + 1, w - 14, 5, math.max(0, s.hp) / MAX_HP, RED, DARK)
  frame:icon("coin", x, y + 10)
  frame:text(tostring(s.score), x + 8, y + 10, GOLD)
  local bag = "^" .. (s.inventory.bow or 0) .. "  +" .. (s.inventory.potion or 0)
  frame:text(bag, x + w - frame:text_width(bag), y + 10, TEXT)
  if s.down_at then
    local raised = (s.raised or 0) / RAISE
    frame:text(raised > 0 and "RAISING" or "DOWN!", x, y + 19, RED)
    if raised > 0 then frame:bar(x + 46, y + 20, w - 46, 4, raised, TEXT, DARK) end
  end
end

-- A ring on the floor round the warden that fills as its slam winds up.
local function slam_warning(frame)
  for _, w in ipairs(level:things("warden")) do
    if w.phase == "windup" and w.attacking == "warden_slam" then
      local filled = 1 - w.phase_left / 60
      local r = 26
      for i = 0, 63 do
        local a = i / 64 * math.pi * 2
        local lit = i / 64 <= filled
        frame:cube(w.x + math.cos(a) * r, w.y + math.sin(a) * r, w.z + 1, lit and { 255, 80, 40 } or { 120, 40, 30 }, lit and 1 or 0.3)
      end
    end
  end
end

local function boss_bar(frame)
  for _, w in ipairs(level:things("warden")) do
    local bw = 160
    local x = (frame.width - bw) // 2
    frame:text("THE WARDEN", x, frame.height - 22, TEXT)
    frame:bar(x, frame.height - 12, bw, 6, w.state.hp / 600, RED, DARK)
  end
end

local KEYS = {
  en = { keys = "ARROWS", pad = "STICK", "%s MOVE   {attack} SWORD   {shoot} BOW", "{dodge} DODGE   {interact} OPEN, RAISE, DRINK" },
  de = { keys = "PFEILTASTEN", pad = "STICK", "%s LAUFEN   {attack} SCHWERT   {shoot} BOGEN", "{dodge} AUSWEICHEN   {interact} ÖFFNEN, AUFHELFEN, TRINKEN" },
  fr = { keys = "FLÈCHES", pad = "STICK", "%s BOUGER   {attack} ÉPÉE   {shoot} ARC", "{dodge} ESQUIVE   {interact} OUVRIR, RELEVER, BOIRE" },
}

local function show_keys(frame)
  if world.tick >= 600 then return end
  local t = KEYS[world.language] or KEYS.en
  local move = controls.device == "gamepad" and t.pad or t.keys
  for i, line in ipairs(t) do
    line = line:format(move)
    local w, y = frame:text_width(line), frame.height / 2 + 30 + 11 * i
    local x = math.floor((frame.width - w) / 2 + 0.5)
    frame:text(line, x, y, TEXT)
    frame:box(x - 3, y - 2, w + 6, 11, DARK)
  end
end

function on_draw(frame)
  show_keys(frame)
  for seat, p in ipairs(world.players) do
    if p then
      corner(frame, seat, p)
    elseif world.tick // 30 % 2 == 0 and seat == 2 then
      frame:text("PRESS START", frame.width - 4 - frame:text_width("PRESS START"), 4, TEXT)
    end
  end
  boss_bar(frame)
  slam_warning(frame)
  -- The script's own things: chests and gates, open or shut.
  for _, c in ipairs(level:things("chest")) do frame:model("chest.vvx", c, c.state.open and 1 or 0) end
  for _, g in ipairs(level:things("gate")) do frame:model("gate.vvx", g, g.state.open and 1 or 0) end
  -- The arrows in flight and the stones glow faintly; the warden's eyes burn.
  for _, w in ipairs(level:things("warden")) do frame:light(w, 30, { 255, 90, 40 }) end
  local over = world.state.over
  if over then
    local t = world.tick - over.at + frame.alpha
    local text = over.result == "won" and "THE DEEP IS QUIET" or "THE DEEP KEEPS YOU"
    local x = math.floor((frame.width - frame:text_width(text, 2)) / 2)
    frame:drop_in(text, x, frame.height / 2 - 20, t, over.result == "won" and GOLD or RED, 2)
  end
end
