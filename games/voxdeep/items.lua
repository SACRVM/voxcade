-- items.lua: every piece of gear the game knows, a database like RPG
-- Maker's. Each entry is an item's kind: its name, its slot, its rarity,
-- its model and its numbers. What a hero carries is an item made from a
-- kind (items.new): the kind's name, its power and its enchantments, as
-- plain data in the player's state (p.state.bag, p.state.worn).
--
-- Add an item: copy a line below, give it a new key and change what
-- differs from its template. A weapon names its blows in conf.lua
-- (c.weapons), where its reach, speed and damage are.

local enchant = require("enchant")

local items = {}

-- How rare an item is: its name, the color of its frame in the bag, how
-- often it drops (weight) and what it is worth.
items.RARITIES = {
  common = { name = "Common", color = { 196, 196, 190 }, weight = 70, worth = 1 },
  rare = { name = "Rare", color = { 80, 168, 255 }, weight = 25, worth = 3 },
  unique = { name = "Unique", color = { 255, 152, 40 }, weight = 5, worth = 8 },
}
items.RARITY_ORDER = { "common", "rare", "unique" }

-- The slots a hero wears its gear in. An artifact goes in any of three.
items.SLOT_NAMES = { melee = "Melee", ranged = "Ranged", armour = "Armour", artifact = "Artifact" }

-- A template: what the items made from it share. An item lists only what
-- differs (like = the template).
local function like(template, own)
  local made = {}
  for k, v in pairs(template) do made[k] = v end
  for k, v in pairs(own) do made[k] = v end
  return made
end

local BLADE = { slot = "melee", rarity = "common", enchants = "melee" }
local BOW = { slot = "ranged", rarity = "common", enchants = "ranged" }
local ARMOUR = { slot = "armour", rarity = "common", enchants = "armour", armor = 0, hp = 0, speed = 0 }
local ARTIFACT = { slot = "artifact", rarity = "common" }

-- The kinds of item. weapon: the blow in conf.lua's c.weapons. armor:
-- percent of each hit taken off; hp: more hit points; speed: percent
-- faster walking. An artifact either uses a weapon of c.weapons on its
-- key (a blast, a ring of thunder) or does what main.lua's gear says
-- (use = "heal", "haste"), then waits its cooldown (seconds).
items.KINDS = {
  short_sword = like(BLADE, { name = "Short Sword", weapon = "sword", model = "weapons/short_sword.vvx",
                              about = "Quick cuts, a third blow overhead." }),
  ember_blade = like(BLADE, { name = "Ember Blade", rarity = "rare", weapon = "ember_blade",
                              model = "weapons/ember_blade.vvx", about = "Heavy, slow, it hits hard." }),
  moon_glaive = like(BLADE, { name = "Moon Glaive", rarity = "unique", weapon = "glaive",
                              model = "weapons/moon_glaive.vvx", about = "Sweeps wide, then thrusts." }),

  hunting_bow = like(BOW, { name = "Hunting Bow", weapon = "bow", model = "weapons/hunting_bow.vvx",
                            about = "A plain bow." }),
  recurve_bow = like(BOW, { name = "Recurve Bow", rarity = "rare", weapon = "recurve",
                            model = "weapons/recurve_bow.vvx", about = "Shoots faster and further." }),
  star_bow = like(BOW, { name = "Starfall Bow", rarity = "unique", weapon = "star_bow",
                         model = "weapons/star_bow.vvx", about = "Its arrows fly through foes." }),

  travel_coat = like(ARMOUR, { name = "Travel Coat", model = "items/coat.vvx", armor = 5, hp = 0, speed = 5,
                               about = "Light: you walk a little faster." }),
  guard_plate = like(ARMOUR, { name = "Guard Plate", rarity = "rare", model = "items/plate.vvx", armor = 20,
                               hp = 10, shield = "weapons/shield.vvx", about = "Plate and an oak shield." }),
  thornmail = like(ARMOUR, { name = "Thornmail", rarity = "unique", model = "items/thornmail.vvx", armor = 15,
                             hp = 30, about = "Living thorns: much more health." }),

  healing_charm = like(ARTIFACT, { name = "Healing Charm", model = "items/charm.vvx", use = "heal", heal = 40,
                                   cooldown = 18, about = "Heals 40% of your health." }),
  gale_feather = like(ARTIFACT, { name = "Gale Feather", rarity = "rare", model = "items/feather.vvx",
                                  use = "haste", haste = 60, lasts = 5, cooldown = 14,
                                  about = "Walk 60% faster for 5 seconds." }),
  ember_orb = like(ARTIFACT, { name = "Ember Orb", rarity = "rare", model = "items/orb.vvx", weapon = "ember_burst",
                               about = "Throws a burning blast." }),
  storm_bell = like(ARTIFACT, { name = "Storm Bell", rarity = "unique", model = "items/bell.vvx",
                                weapon = "storm_ring", about = "Thunder all round you throws foes back." }),
}

-- What the lords of the missions drop, never found elsewhere nor sold.
items.KINDS.warden_axe = like(BLADE, { name = "Warden's Axe", rarity = "unique", weapon = "warden_axe",
                                       model = "weapons/axe.vvx", about = "The crypt's warden fell. Two great blows." })
items.KINDS.magma_blade = like(BLADE, { name = "Magma Blade", rarity = "unique", weapon = "magma_blade",
                                        model = "weapons/magma_blade.vvx", about = "Still hot. Three blows, the last all round." })

-- The kinds in the order lists show them (the loot tables, the merchant).
items.ORDER = { "short_sword", "ember_blade", "moon_glaive", "hunting_bow", "recurve_bow", "star_bow",
                "travel_coat", "guard_plate", "thornmail", "healing_charm", "gale_feather", "ember_orb",
                "storm_bell" }

function items.kind(item) return items.KINDS[item.id] end
function items.rarity(item) return items.RARITIES[items.kind(item).rarity] end

-- Power: how strong an item is, 1 and up. Each power above 1 adds this
-- much damage (weapons) or health (armour), in percent.
items.POWER_DAMAGE = 12
items.POWER_HEALTH = 8

-- A new item of a kind at a power: its enchantments rolled (three slots,
-- three choices each: enchant.lua), none chosen yet.
function items.new(id, power)
  local kind = items.KINDS[id]
  assert(kind, "no item called " .. tostring(id))
  local item = { id = id, power = math.max(1, power or 1) }
  if kind.enchants then
    item.choices = enchant.roll(kind.enchants)
    item.picked = { 0, 0, 0 }   -- which choice of each slot is chosen (0: none yet)
    item.tiers = { 0, 0, 0 }    -- and how far it is raised (1 to 3)
  end
  return item
end

-- A copy of an item: the states are trees of plain data, so an item
-- moving from a pickup or a shop into a bag goes as a copy.
function items.copy(item)
  local copy = {}
  for k, v in pairs(item) do copy[k] = type(v) == "table" and items.copy(v) or v end
  return copy
end

-- What it is worth to the merchant, in gold, and what salvaging gives.
function items.price(item)
  return 25 * items.rarity(item).worth * (item.power + 1)
end
function items.salvage_gold(item)
  return items.price(item) // 5
end

-- The lines a tooltip shows: { text, color } each. p (optional): the
-- player, whose weapons say an artifact's cooldown.
local WHITE, GREY, GREEN = { 236, 230, 214 }, { 150, 146, 140 }, { 120, 220, 120 }
function items.lines(item, p)
  local kind, rarity = items.kind(item), items.rarity(item)
  local lines = {
    { kind.name, rarity.color },
    { rarity.name .. " " .. items.SLOT_NAMES[kind.slot] .. ", power " .. item.power, GREY },
  }
  if kind.slot == "melee" or kind.slot == "ranged" then
    lines[#lines + 1] = { "Damage +" .. (item.power - 1) * items.POWER_DAMAGE .. "%", WHITE }
  elseif kind.slot == "armour" then
    local hp = kind.hp + (item.power - 1) * items.POWER_HEALTH
    lines[#lines + 1] = { "Armor " .. kind.armor .. "%   Health +" .. hp, WHITE }
    if kind.speed ~= 0 then lines[#lines + 1] = { "Walks " .. kind.speed .. "% faster", WHITE } end
  elseif kind.cooldown then
    lines[#lines + 1] = { "Cooldown " .. kind.cooldown .. " s", WHITE }
  elseif kind.weapon and p then
    local _, whole = p:cooldown(kind.weapon)
    lines[#lines + 1] = { "Cooldown " .. whole // 60 .. " s", WHITE }
  end
  lines[#lines + 1] = { kind.about, GREY }
  if item.picked then
    for slot = 1, 3 do
      local pick = item.picked[slot]
      if pick > 0 then
        local name = item.choices[slot][pick]
        lines[#lines + 1] = { enchant.ALL[name].name .. " " .. string.rep("I", item.tiers[slot]) .. ": " ..
                              enchant.says(name, item.tiers[slot]), GREEN }
      end
    end
  end
  return lines
end

return items
