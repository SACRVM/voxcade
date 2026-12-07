-- A bag with one of every item to try on, sell and enchant.
local items = require("items")
local gear = require("gear")
return {
  about = "A bag with one of every item, gold and enchant points to spend, the bag open",
  level = "camp",
  setup = function()
    gear.start(player)
    local power = 1
    for _, id in ipairs(items.ORDER) do
      gear.add(player, items.new(id, power))
      power = power % 5 + 1
    end
    gear.add(player, items.new("warden_axe", 4))
    gear.add(player, items.new("magma_blade", 5))
    player.state.gold = 600
    player.state.points = 6
    level.state.screen = { seat = 1, page = "bag", side = "bag", at = 1, ench_at = 1, shop_at = 1 }
    level.state.held = true
  end,
}
