-- A scenario: a run begun later than the start, to try what happens there
-- without playing to it. PLAY SCENARIO above the file plays the game from
-- here; voxcade shot, inspect and run take --scenario full_bag. setup runs
-- once, before the first tick: set the states and things as late in the
-- game.
local items = require("items")
local gear = require("gear")
return {
  about = "A bag with one of every item, gold and enchant points to spend",
  setup = function()
    gear.start(player)
    local power = 1
    for _, id in ipairs(items.ORDER) do
      gear.add(player, items.new(id, power))
      power = power % 5 + 1
    end
    player.state.gold = 600
    player.state.points = 6
  end,
}
