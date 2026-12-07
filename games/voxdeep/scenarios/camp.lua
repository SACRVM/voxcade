-- The camp at the start, with gold to spend at the merchant.
local gear = require("gear")
return {
  about = "The camp, 300 gold in the purse, the merchant's goods open",
  level = "camp",
  setup = function()
    gear.start(player)
    player:place(88, 112)
    player.state.gold = 300
    level.state.screen = { seat = 1, page = "shop", side = "bag", at = 1, ench_at = 1, shop_at = 1 }
    level.state.held = true
  end,
}
