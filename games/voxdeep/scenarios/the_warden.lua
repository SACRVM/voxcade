-- At the door of the warden's vault, the crypt's lord awake ahead.
local items = require("items")
local gear = require("gear")
return {
  about = "The crypt's last room: the warden ahead, good gear worn",
  level = "crypt",
  place = "lair",
  setup = function()
    gear.start(player)
    gear.add(player, items.new("ember_blade", 4))
    gear.equip(player, #player.state.bag)
    gear.add(player, items.new("guard_plate", 4))
    gear.equip(player, #player.state.bag)
  end,
}
