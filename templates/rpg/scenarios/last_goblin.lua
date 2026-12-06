-- A scenario: a run begun later than the start, to try what happens there
-- without playing to it (docs/game-model.md, "Scenarios and the console").
-- PLAY SCENARIO above the file plays the game from here; voxcade shot,
-- inspect and run take --scenario last_goblin.
return {
  about = "One goblin left before the room is won",
  setup = function()
    local left = level:things("enemies")
    for i = 2, #left do left[i]:remove() end
  end,
}
