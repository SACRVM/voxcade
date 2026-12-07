-- enchant.lua: enchantments. A weapon or an armour has three slots, each
-- with three enchantments to choose from (rolled when the item is made).
-- In each slot the hero chooses one and raises it to tier 1, 2 and 3 with
-- enchant points: a point for each level gained (main.lua). Salvaging an
-- item gives back every point spent on it.
--
-- Each enchantment says what it adds at tiers 1, 2 and 3; gear.lua adds
-- them up (gear.stats) and main.lua does the ones that happen on an event
-- (leech on a kill, plenty on a hit).

local enchant = {}

-- What each enchantment does: a stat of gear.stats and its three tiers,
-- an icon of conf.lua's c.icons.
enchant.ALL = {
  sharp = { name = "Sharp", icon = "sharp", stat = "melee_damage", tiers = { 15, 30, 45 },
            about = "+%d%% melee damage" },
  swift = { name = "Swift", icon = "swift", stat = "attack_speed", tiers = { 10, 20, 30 },
            about = "+%d%% attack speed" },
  leech = { name = "Leech", icon = "leech", stat = "leech", tiers = { 3, 6, 9 },
            about = "heals %d on a kill" },
  frenzy = { name = "Frenzy", icon = "frenzy", stat = "frenzy", tiers = { 25, 50, 75 },
             about = "+%d%% damage below half health" },
  keen = { name = "Keen", icon = "keen", stat = "ranged_damage", tiers = { 15, 30, 45 },
           about = "+%d%% ranged damage" },
  plenty = { name = "Plenty", icon = "plenty", stat = "plenty", tiers = { 20, 35, 50 },
             about = "%d%% chance an arrow comes back" },
  tough = { name = "Tough", icon = "tough", stat = "armor", tiers = { 4, 8, 12 },
            about = "+%d%% armor" },
  vital = { name = "Vital", icon = "vital", stat = "max_hp", tiers = { 15, 30, 45 },
            about = "+%d health" },
  fleet = { name = "Fleet", icon = "fleet", stat = "move_speed", tiers = { 8, 16, 24 },
            about = "walks %d%% faster" },
  mend = { name = "Mend", icon = "mend", stat = "regen", tiers = { 1, 2, 3 },
           about = "heals %d every 2 seconds" },
}

-- Which enchantments each sort of item may roll (items.lua's enchants).
enchant.POOLS = {
  melee = { "sharp", "swift", "leech", "frenzy" },
  ranged = { "keen", "swift", "plenty", "frenzy" },
  armour = { "tough", "vital", "fleet", "mend" },
}

-- What raising to a tier costs, in points.
enchant.COST = { 1, 2, 3 }

-- Three slots of three different choices from a pool.
function enchant.roll(pool_name)
  local pool = enchant.POOLS[pool_name]
  local slots = {}
  for slot = 1, 3 do
    local left = {}
    for i, name in ipairs(pool) do left[i] = name end
    local choices = {}
    for c = 1, 3 do
      choices[c] = table.remove(left, math.random(#left))
    end
    slots[slot] = choices
  end
  return slots
end

-- The sentence for an enchantment at a tier (1 to 3).
function enchant.says(name, tier)
  local e = enchant.ALL[name]
  return string.format(e.about, e.tiers[math.max(1, tier)])
end

-- The points spent on an item.
function enchant.spent(item)
  local points = 0
  if not item.tiers then return 0 end
  for slot = 1, 3 do
    for tier = 1, item.tiers[slot] do points = points + enchant.COST[tier] end
  end
  return points
end

-- Whether choice c of a slot can be raised with the points a hero has:
-- true and its cost, or false and why not.
function enchant.can(item, slot, c, points)
  if not item.picked then return false, "Cannot be enchanted" end
  local picked, tier = item.picked[slot], item.tiers[slot]
  if picked ~= 0 and picked ~= c then return false, "Another is chosen here" end
  if tier >= 3 then return false, "At its highest tier" end
  local cost = enchant.COST[tier + 1]
  if points < cost then return false, "Needs " .. cost .. (cost == 1 and " point" or " points") end
  return true, cost
end

-- Raises choice c of a slot one tier (its points paid by the caller).
function enchant.raise(item, slot, c)
  item.picked[slot] = c
  item.tiers[slot] = item.tiers[slot] + 1
end

-- Adds what an item's enchantments give to a table of stats.
function enchant.add(item, stats)
  if not item.picked then return end
  for slot = 1, 3 do
    local pick = item.picked[slot]
    if pick > 0 then
      local e = enchant.ALL[item.choices[slot][pick]]
      stats[e.stat] = (stats[e.stat] or 0) + e.tiers[item.tiers[slot]]
    end
  end
end

return enchant
