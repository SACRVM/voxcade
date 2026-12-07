-- gear.lua: what a hero wears and carries, and what it does to the hero.
-- p.state.worn holds the gear worn (melee, ranged, armour and three
-- artifacts), p.state.bag the rest (a list of items, BAG_SIZE at most).
-- gear.apply writes what the gear makes of the hero into the state the
-- RPG kit reads: its weapons (p.state.attacks), max_hp, armor and the
-- scales of its damage, attack speed and walking speed.
--
-- Power, as the genre has it, is the average of the gear's powers.

local items = require("items")
local enchant = require("enchant")

local gear = {}

gear.SLOTS = { "melee", "ranged", "armour", "artifact1", "artifact2", "artifact3" }
gear.ARTIFACTS = { "artifact1", "artifact2", "artifact3" }
gear.BAG_SIZE = 24
gear.START = { melee = "short_sword", ranged = "hunting_bow", armour = "travel_coat", artifact1 = "healing_charm" }
gear.START_ARROWS = 40
gear.MAX_ARROWS = 99          -- as c.items' stack for each bow's arrows
gear.BASE_HP = 100            -- a hero's health before its armour

-- A new hero's gear, once (a scenario may give it before the first tick).
function gear.start(p)
  if p.state.worn then return end
  local worn = {}
  for slot, id in pairs(gear.START) do worn[slot] = items.new(id, 1) end
  p.state.worn = worn
  p.state.bag = {}
  p.state.arrows = gear.START_ARROWS
  p.state.restock = true
end

-- Says the gear changed: gear.tick applies it (gear.apply) in the next
-- tick, when the hero stands in the level.
function gear.changed(p)
  p.state.stats = nil
end

-- Arrows: the kit's bows spend the item named as their weapon (c.items),
-- so the arrows lie in the inventory under the bow worn. p.state.arrows
-- is the count the game keeps: gear.tick puts it under the bow after a
-- change (restock) and reads back what the bow spent. (An inventory
-- written while the level is held does not keep it, so a new bow put on
-- in the bag gets its arrows when the game goes on.)
local function ammo(p)
  return items.kind(p.state.worn.ranged).weapon
end
function gear.arrows(p)
  return p.state.arrows or 0
end
function gear.add_arrows(p, n)
  p.state.arrows = math.min(gear.MAX_ARROWS, gear.arrows(p) + n)
  p.state.restock = true
end
local function keep_arrows(p)
  local st = p.state
  if level.state.held then return end
  if st.restock then
    st.inventory[ammo(p)] = st.arrows
    st.restock = nil
  else
    st.arrows = st.inventory[ammo(p)] or 0
  end
end

-- Power: the average of what is worn.
function gear.power(p)
  local sum, n = 0, 0
  for _, slot in ipairs(gear.SLOTS) do
    local item = p.state.worn[slot]
    if item then sum, n = sum + item.power, n + 1 end
  end
  return n > 0 and sum / n or 0
end

-- Everything the gear gives, worked out from the items: percent bonuses,
-- health, armor, and the enchantments' own numbers.
function gear.stats(p)
  local worn = p.state.worn
  local s = { melee_damage = 0, ranged_damage = 0, attack_speed = 0, move_speed = 0, armor = 0, max_hp = 0,
              leech = 0, frenzy = 0, plenty = 0, regen = 0 }
  for _, slot in ipairs(gear.SLOTS) do
    if worn[slot] then enchant.add(worn[slot], s) end
  end
  s.melee_damage = s.melee_damage + (worn.melee.power - 1) * items.POWER_DAMAGE
  s.ranged_damage = s.ranged_damage + (worn.ranged.power - 1) * items.POWER_DAMAGE
  local coat = items.kind(worn.armour)
  s.armor = s.armor + coat.armor
  s.max_hp = s.max_hp + coat.hp + (worn.armour.power - 1) * items.POWER_HEALTH
  s.move_speed = s.move_speed + coat.speed
  return s
end

-- Writes what the gear makes of the hero into its state (gear.tick does,
-- after gear.changed).
function gear.apply(p)
  local s = gear.stats(p)
  local st = p.state
  st.attacks = { attack = items.kind(st.worn.melee).weapon, shoot = items.kind(st.worn.ranged).weapon }
  st.max_hp = gear.BASE_HP + s.max_hp
  st.hp = math.min(st.hp, st.max_hp)
  st.armor = math.min(90, s.armor)
  st.attack_speed_scale = math.min(400, 100 + s.attack_speed)
  st.stats = s                 -- kept for gear.tick and the character sheet
end

-- Every tick: what changes with what the hero does. Its damage is its
-- melee weapon's while it swings it, its bow's while it shoots (an arrow
-- already flying hits at the hero's damage when it lands); frenzy below
-- half health; the feather's haste.
function gear.tick(p)
  if not p.state.stats then gear.apply(p) end
  keep_arrows(p)
  local st, s = p.state, p.state.stats
  local ranged = items.kind(st.worn.ranged).weapon
  local damage = 100 + ((p.attacking == ranged) and s.ranged_damage or s.melee_damage)
  if st.hp * 2 < st.max_hp then damage = damage + s.frenzy end
  damage = math.min(1000, damage)
  if st.damage_scale ~= damage then st.damage_scale = damage end
  local move = 100 + s.move_speed
  if st.haste_until and world.tick < st.haste_until then move = move + st.haste end
  move = math.min(400, move)
  if st.move_speed_scale ~= move then st.move_speed_scale = move end
  if s.regen > 0 and world.tick % 120 == 0 and st.hp > 0 and not st.down_at then
    st.hp = math.min(st.max_hp, st.hp + s.regen)
  end
end

-- The slot an item goes in when worn: its own, or for an artifact the
-- first free one (else the first).
function gear.slot_for(p, item)
  local slot = items.kind(item).slot
  if slot ~= "artifact" then return slot end
  for _, a in ipairs(gear.ARTIFACTS) do
    if not p.state.worn[a] then return a end
  end
  return "artifact1"
end

-- Puts on the item at bag index i; what was worn there takes its place
-- in the bag. The arrows move to the new bow.
function gear.equip(p, i, slot)
  local st = p.state
  local item = st.bag[i]
  slot = slot or gear.slot_for(p, item)
  local old = st.worn[slot]
  st.worn[slot] = item
  if old then st.bag[i] = old else table.remove(st.bag, i) end
  st.restock = true
  gear.changed(p)
end

-- Into the bag, if there is room.
function gear.add(p, item)
  if #p.state.bag >= gear.BAG_SIZE then return false end
  table.insert(p.state.bag, items.copy(item))
  return true
end

-- Salvages the item at bag index i: gold, and the points spent on it back.
function gear.salvage(p, i)
  local item = table.remove(p.state.bag, i)
  local gold, points = items.salvage_gold(item), enchant.spent(item)
  p.state.gold = p.state.gold + gold
  p.state.points = p.state.points + points
  return gold, points
end

-- An artifact's cooldown for the HUD: ticks left and the whole of it.
function gear.cooldown(p, slot)
  local item = p.state.worn[slot]
  if not item then return 0, 0 end
  local kind = items.kind(item)
  if kind.weapon then return p:cooldown(kind.weapon) end
  local ready = (p.state.ready or {})[slot] or 0
  return math.max(0, ready - world.tick), kind.cooldown * 60
end

-- Uses the artifact in a slot, if it is not cooling down.
function gear.use(p, slot)
  local item = p.state.worn[slot]
  if not item or gear.cooldown(p, slot) > 0 then return end
  local kind = items.kind(item)
  if kind.weapon then
    p:attack(kind.weapon)          -- the kit's blow, its own cooldown after
    return
  end
  local st = p.state
  if kind.use == "heal" then
    if st.hp >= st.max_hp then return end
    st.hp = math.min(st.max_hp, st.hp + st.max_hp * kind.heal // 100)
  elseif kind.use == "haste" then
    st.haste_until, st.haste = world.tick + kind.lasts * 60, kind.haste
  end
  st.ready = st.ready or {}
  st.ready[slot] = world.tick + kind.cooldown * 60
end

return gear
