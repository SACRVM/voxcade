-- One life left and little health, in the ruin over lava.
local gear = require("gear")
return {
  about = "The ruin, the last life and a quarter of the health left",
  level = "ruin",
  setup = function()
    gear.start(player)
    player.state.lives = 1
    player.state.hp = 25
  end,
}
