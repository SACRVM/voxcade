-- At the edge of the ember lord's forge, over the lava.
local items = require("items")
local gear = require("gear")
return {
  about = "The ruin's last room: the ember lord ahead, good gear worn",
  level = "ruin",
  place = "lair",
  setup = function()
    gear.start(player)
    gear.add(player, items.new("moon_glaive", 4))
    gear.equip(player, #player.state.bag)
    gear.add(player, items.new("thornmail", 4))
    gear.equip(player, #player.state.bag)
  end,
}
