-- A scenario: a run begun later than the start, to try what happens there
-- without playing to it. PLAY SCENARIO above the file plays the game from
-- here. setup runs once, before the first tick.
return {
  about = "Every gem taken: the door open",
  setup = function()
    for _, gem in ipairs(level:things("gem")) do
      level.state.gems = level.state.gems + 1
      gem:remove()
    end
  end,
}
