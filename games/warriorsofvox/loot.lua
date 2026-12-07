-- loot.lua: what falls when a foe dies or a chest opens, and what the
-- merchant sells. A table is a list of entries, each with a weight: the
-- bigger the weight, the likelier. A roll picks one entry by weight.
--   gold = { 3, 8 }    that many coins, from 3 to 8
--   arrows = 6         a quiver of 6 arrows
--   item = "any"       an item of any kind (by rarity: items.RARITIES' weights)
--   item = "melee"     an item for that slot (melee, ranged, armour, artifact)
--   item = "ember_orb" that very item
--   nothing = true     nothing at all
-- A foe names its table in conf.lua (props = { loot = "goblin" }).

local items = require("items")

local loot = {}

loot.TABLES = {
  goblin = {
    { weight = 50, gold = { 2, 4 } },
    { weight = 20, arrows = 8 },
    { weight = 10, item = "any" },
    { weight = 20, nothing = true },
  },
  slinger = {
    { weight = 40, gold = { 2, 5 } },
    { weight = 30, arrows = 10 },
    { weight = 10, item = "any" },
    { weight = 17, nothing = true },
  },
  ghoul = {
    { weight = 45, gold = { 3, 7 } },
    { weight = 18, arrows = 8 },
    { weight = 20, item = "any" },
    { weight = 17, nothing = true },
  },
  imp = {
    { weight = 45, gold = { 3, 7 } },
    { weight = 18, arrows = 8 },
    { weight = 20, item = "any" },
    { weight = 17, nothing = true },
  },
  warden = {                     -- a lord rolls this table four times, and drops its own blade too
    { weight = 50, gold = { 10, 20 } },
    { weight = 50, item = "any" },
  },
  ember_lord = {
    { weight = 50, gold = { 12, 24 } },
    { weight = 50, item = "any" },
  },
  chest = {                      -- a chest rolls this table three times
    { weight = 40, gold = { 5, 10 } },
    { weight = 25, arrows = 15 },
    { weight = 40, item = "any" },
  },
}
loot.CHEST_ROLLS = 3
loot.LORD_ROLLS = 4

-- One entry of a table, by weight.
function loot.pick(entries)
  local total = 0
  for _, e in ipairs(entries) do total = total + e.weight end
  local roll = math.random(total)
  for _, e in ipairs(entries) do
    roll = roll - e.weight
    if roll <= 0 then return e end
  end
end

-- A new item: a kind of the slot (or any), its rarity by weight, its
-- power about the power given.
function loot.item(what, power)
  if items.KINDS[what] then return items.new(what, power) end
  local rarities = {}
  for _, name in ipairs(items.RARITY_ORDER) do
    rarities[#rarities + 1] = { weight = items.RARITIES[name].weight, rarity = name }
  end
  local rarity = loot.pick(rarities).rarity
  local kinds = {}
  for _, id in ipairs(items.ORDER) do
    local kind = items.KINDS[id]
    if kind.rarity == rarity and (what == "any" or kind.slot == what) then kinds[#kinds + 1] = id end
  end
  if #kinds == 0 then return nil end
  return items.new(kinds[math.random(#kinds)], power + math.random(-1, 1))
end

-- Something thrown out of where it lay.
local function throw(kind, x, y, state)
  local t = level:spawn(kind, x, y, { state = state })
  local a = math.random() * math.pi * 2
  t:launch({ x = math.cos(a), y = math.sin(a) }, 40 + math.random() * 40, 8)
  return t
end

-- Drops what an entry gives where something fell.
function loot.give(entry, x, y, power)
  if entry.gold then
    for _ = 1, math.random(entry.gold[1], entry.gold[2]) do throw("coin", x, y) end
  elseif entry.arrows then
    throw("quiver", x, y, { arrows = entry.arrows })
  elseif entry.item then
    local item = loot.item(entry.item, power)
    if item then throw("loot", x, y, { item = item }) end
  end
end

-- Rolls a table (by its name) and drops what it gives.
function loot.drop(name, x, y, power, rolls)
  for _ = 1, rolls or 1 do
    loot.give(loot.pick(loot.TABLES[name]), x, y, power)
  end
end

-- The merchant's goods: one item of each slot and two of any, at about
-- this power.
function loot.stock(power)
  local goods = {}
  for _, slot in ipairs({ "melee", "ranged", "armour", "artifact", "any", "any" }) do
    goods[#goods + 1] = loot.item(slot, power) or loot.item("any", power)
  end
  return goods
end

return loot
