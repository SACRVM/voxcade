-- Enchanting: an Ember Blade worn, points to spend, its enchant page open.
local items = require("items")
local gear = require("gear")
return {
  about = "An Ember Blade worn, six enchant points, the enchant page open",
  setup = function()
    gear.start(player)
    gear.add(player, items.new("ember_blade", 3))
    gear.equip(player, 1)
    player.state.points = 6
    level.state.screen = { seat = 1, page = "enchant", side = "worn", at = 1, target_side = "worn",
                           target = "melee", ench_at = 1, shop_at = 1 }
    level.state.held = true
  end,
}
