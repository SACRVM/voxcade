-- At the merchant with gold to spend: his goods open.
local gear = require("gear")
return {
  about = "In front of the merchant with 400 gold, his goods open",
  setup = function()
    gear.start(player)
    player:place(48, 96)
    player.state.gold = 400
    level.state.screen = { seat = 1, page = "shop", side = "bag", at = 1, ench_at = 1, shop_at = 1 }
    level.state.held = true
  end,
}
